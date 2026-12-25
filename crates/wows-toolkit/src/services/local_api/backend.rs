//! The app's answers to the local API: ship details and pictures from the loaded build, game
//! translations from the install or the game-data cache, and replays from the index.

use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;

use bytes::Bytes;
use sqlx::SqlitePool;
use tokio::sync::Semaphore;
use tokio::sync::watch;
use wows_core::game_types::ArenaId;
use wows_core::game_types::TeamId;
use wows_local_api::ApiError;
use wows_local_api::ApiFuture;
use wows_local_api::Backend;
use wows_local_api::ErrorCode;
use wows_local_api::current_match::Build;
use wows_local_api::current_match::Relation;
use wows_local_api::current_match::SelfPlayer;
use wows_local_api::current_match::SelfShip;
use wows_local_api::replay::AwardKey;
use wows_local_api::replay::Outcome;
use wows_local_api::replay::ReplayDetail;
use wows_local_api::replay::ReplayEconomics;
use wows_local_api::replay::ReplayHeader;
use wows_local_api::replay::ReplayPage;
use wows_local_api::replay::ReplayPlayer;
use wows_local_api::replay::ReplayPlayerShip;
use wows_local_api::replay::ReplayQuery;
use wows_local_api::replay::ReplayResults;
use wows_local_api::replay::ReplayShip;
use wows_local_api::replay::ReplaySort;
use wows_local_api::replay::ReplaySummary;
use wows_local_api::replay::ResultKeys;
use wows_local_api::replay::SortOrder;
use wows_local_api::replay::VehicleKeys;
use wows_local_api::ship::Png;
use wows_local_api::ship::PreviewSize;
use wows_local_api::ship::Ship;
use wows_local_api::ship::ShipImageKind;
use wows_local_api::ship::ShipImages;
use wows_local_api::ship::ShipIndex;
use wows_local_api::translation::Languages;
use wows_local_api::translation::TranslateRequest;
use wows_local_api::translation::Translation;
use wows_local_api::translation::Translations;
use wows_replay_insights::battle_report::NormalizedPlayer;
use wows_replays::ReplayFile;
use wows_replays::ReplayMeta;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query::SortColumn;
use wows_toolkit_config::index::query::SortDirection;
use wows_toolkit_config::index::query::SortSpec;
use wows_toolkit_config::index::query_sql::CompileCtx;
use wows_toolkit_config::index::query_text::parse_query;
use wows_toolkit_config::index::rows::IndexError;
use wows_toolkit_config::index::rows::IndexedVehicleRow;
use wows_toolkit_config::index::rows::MatchHit;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::RecordCredits;
use wows_toolkit_config::index::rows::RecordExperience;
use wows_toolkit_config::index::rows::VehicleRelation;
use wows_toolkit_replay_data::load::GameTranslations;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::load::build_translation_languages;
use wows_toolkit_replay_data::load::build_translations;
use wows_toolkit_replay_data::load::parse_replay;
use wowsunpack::Rc;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::game_assets::GuiAsset;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::Param;

use crate::services::local_api::snapshot::map_key;
use crate::services::local_api::snapshot::scenario_key;
use crate::services::mcp::tools::ToolContext;
use crate::services::mcp::tools::index::check_query_bounds;

/// Replays are tens of MB; the bound keeps a device or a mislabeled file from being read whole.
const REPLAY_LIMIT: u64 = 256 * 1024 * 1024;

/// The app's answers, over the context and build the app publishes.
pub struct AppBackend {
    context: watch::Receiver<ToolContext>,
    build: watch::Receiver<Option<Arc<LoadedGameData>>>,
    /// Bounds the replays parsed at once; each holds a build's game data and the parse.
    parses: Arc<Semaphore>,
    /// Catalogs read for translation requests, least recently used first.
    catalogs: Mutex<Vec<(Build, Arc<GameTranslations>)>>,
}

impl AppBackend {
    pub fn new(context: watch::Receiver<ToolContext>, build: watch::Receiver<Option<Arc<LoadedGameData>>>) -> Self {
        const PARALLEL_PARSES: usize = 2;

        Self { context, build, parses: Arc::new(Semaphore::new(PARALLEL_PARSES)), catalogs: Mutex::new(Vec::new()) }
    }

    fn loaded(&self) -> Result<Arc<LoadedGameData>, ApiError> {
        self.build
            .borrow()
            .clone()
            .ok_or_else(|| ApiError::new(ErrorCode::NoGameData, "no game data is loaded; set the game directory"))
    }

    fn index(&self) -> Result<SqlitePool, ApiError> {
        self.context
            .borrow()
            .index
            .clone()
            .ok_or_else(|| ApiError::new(ErrorCode::IndexUnavailable, "the replay index is not open yet"))
    }

    /// The build a translation request names, or the loaded one.
    fn translation_build(&self, build: Option<Build>) -> Result<Build, ApiError> {
        match build {
            Some(build) => Ok(build),
            None => Ok(Build::new(self.loaded()?.build())),
        }
    }

    /// `build`'s catalog in `language`, read once and kept while it is among the most recent.
    async fn catalog(&self, build: Build, language: String) -> Result<Arc<GameTranslations>, ApiError> {
        // Each catalog is several megabytes; a client switching languages keeps a few.
        const KEPT_CATALOGS: usize = 4;

        let cached = {
            let mut catalogs = self.catalogs.lock().unwrap_or_else(PoisonError::into_inner);
            let found = catalogs.iter().position(|(held, catalog)| *held == build && catalog.language() == language);
            found.map(|at| {
                let entry = catalogs.remove(at);
                let catalog = Arc::clone(&entry.1);
                catalogs.push(entry);
                catalog
            })
        };
        if let Some(catalog) = cached {
            return Ok(catalog);
        }

        let (wows_dir, dump_base) = {
            let context = self.context.borrow();
            (context.wows_dir.clone(), context.dump_base.clone())
        };
        let asked = language.clone();
        let read =
            blocking(move || build_translations(wows_dir.as_deref(), dump_base.as_deref(), build.number(), &asked))
                .await?;
        let catalog = read.map(Arc::new).ok_or_else(|| {
            ApiError::new(
                ErrorCode::UnknownLanguage,
                format!("build {} has no translations in {language:?}; see /api/v1/languages", build.number()),
            )
        })?;

        let mut catalogs = self.catalogs.lock().unwrap_or_else(PoisonError::into_inner);
        catalogs.push((build, Arc::clone(&catalog)));
        let excess = catalogs.len().saturating_sub(KEPT_CATALOGS);
        catalogs.drain(..excess);

        Ok(catalog)
    }

    async fn ship_details(&self, key: ShipIndex) -> Result<Ship, ApiError> {
        let loaded = self.loaded()?;

        blocking(move || {
            let provider = loaded.provider().as_ref();
            let param = resolve_ship(provider, &key)?;
            let vehicle = param.vehicle().expect("resolve_ship gives only ships");
            let index = ShipIndex::new(param.index());
            let species = param.species().and_then(|species| species.known().copied());
            let translate = |key: &str| provider.localized_name_from_id(&TranslationKey::new(key));
            let name_key = format!("IDS_{index}");
            let full_name_key = format!("IDS_{index}_FULL");
            let class_name_key = species.map(|species| species.translation_id());

            Ok(Ship {
                id: param.id(),
                param_name: param.name().to_owned(),
                build: Build::new(loaded.build()),
                language: loaded.catalog_language().map(|catalog| catalog.language),
                name: translate(&name_key),
                name_key,
                full_name: translate(&full_name_key),
                full_name_key,
                tier: vehicle.level(),
                class: species.map(|species| species.name().to_owned()),
                class_name: class_name_key.as_deref().and_then(translate),
                class_name_key,
                nation: param.nation().to_owned(),
                group: vehicle.group().to_owned(),
                is_test_ship: vehicle.is_test_ship(),
                series: vehicle.peculiarity().map(str::to_owned),
                replica_of: vehicle.origin_ship().map(ShipIndex::new),
                images: ShipImages::for_ship(&index),
                index,
            })
        })
        .await?
    }

    async fn image(&self, key: ShipIndex, kind: ShipImageKind) -> Result<Png, ApiError> {
        let loaded = self.loaded()?;

        blocking(move || {
            let param = resolve_ship(loaded.provider().as_ref(), &key)?;
            let index = param.index();
            let asset = match kind {
                ShipImageKind::Preview(PreviewSize::Small) => GuiAsset::ShipPreview(index),
                ShipImageKind::Preview(PreviewSize::Large) => GuiAsset::ShipPreviewLarge(index),
                ShipImageKind::Silhouette => GuiAsset::ShipSilhouette(index),
            };
            let version = loaded.version();
            asset.read(loaded.vfs(), version.as_ref()).map(|bytes| Png(Bytes::from(bytes))).ok_or_else(|| {
                ApiError::new(
                    ErrorCode::ImageNotFound,
                    format!("build {} has no such picture of {index}", loaded.build()),
                )
            })
        })
        .await?
    }

    async fn translations(&self, request: TranslateRequest) -> Result<Translations, ApiError> {
        let build = self.translation_build(request.build)?;
        let catalog = self.catalog(build, request.language).await?;
        let translations = request
            .keys
            .into_iter()
            .map(|key| {
                let text = catalog.translate(&key).map(str::to_owned);
                Translation { key, text }
            })
            .collect();

        Ok(Translations { language: catalog.language().to_owned(), build, translations })
    }

    async fn language_list(&self, build: Option<Build>) -> Result<Languages, ApiError> {
        let loaded = self.build.borrow().clone();
        let build = match build {
            Some(build) => build,
            None => Build::new(loaded.as_ref().map(|loaded| loaded.build()).ok_or_else(|| {
                ApiError::new(ErrorCode::NoGameData, "no game data is loaded; set the game directory")
            })?),
        };
        let current = loaded
            .filter(|loaded| loaded.build() == build.number())
            .and_then(|loaded| loaded.catalog_language())
            .map(|catalog| catalog.language);
        let (wows_dir, dump_base) = {
            let context = self.context.borrow();
            (context.wows_dir.clone(), context.dump_base.clone())
        };
        let available =
            blocking(move || build_translation_languages(wows_dir.as_deref(), dump_base.as_deref(), build.number()))
                .await?;
        if available.is_empty() {
            return Err(ApiError::new(
                ErrorCode::NoGameData,
                format!("neither the install nor the game data cache has build {}", build.number()),
            ));
        }

        Ok(Languages { build, current, available })
    }

    async fn replay_page(&self, query: ReplayQuery) -> Result<ReplayPage, ApiError> {
        const DEFAULT_LIMIT: u32 = 25;
        const MAX_LIMIT: u32 = 100;
        // Deep pages read every row before them; this keeps one request's read bounded.
        const MAX_OFFSET: u32 = 10_000;

        let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(bad_request(format!("limit must be from 1 to {MAX_LIMIT}")));
        }
        // No offset is the first page.
        let offset = query.offset.unwrap_or(0);
        if offset > MAX_OFFSET {
            return Err(bad_request(format!("offset must be at most {MAX_OFFSET}")));
        }
        let text = query.query.as_deref().unwrap_or("");
        check_query_bounds(text).map_err(|error| bad_request(error.to_string()))?;
        let expression = parse_query(text).map_err(|error| {
            bad_request(format!(
                "the query does not parse at characters {}..{}: {}",
                error.span.start, error.span.end, error.kind
            ))
        })?;
        let sort = sort_spec(query.sort, query.order);

        let pool = self.index()?;
        // One row past the page says whether another follows.
        let wanted = i64::from(offset + limit + 1);
        let hits = query::search_by_ast(&pool, &expression, &CompileCtx::default(), wanted, sort)
            .await
            .map_err(index_failure)?;
        let more = hits.len() > (offset + limit) as usize;
        let hits: Vec<MatchHit> = hits.into_iter().skip(offset as usize).take(limit as usize).collect();

        let paths: Vec<PathBuf> = hits.iter().map(|hit| hit.replay_path.clone()).collect();
        let headers = blocking(move || paths.iter().map(|path| read_header(path)).collect::<Vec<_>>()).await?;
        let replays = hits.into_iter().zip(headers).map(|(hit, header)| summary(hit, header.as_ref())).collect();

        // A continuation past the deepest page allowed would only be refused.
        let next_offset = more.then_some(offset + limit).filter(|next| *next <= MAX_OFFSET);

        Ok(ReplayPage { replays, next_offset })
    }

    async fn replay_detail(&self, arena_id: ArenaId) -> Result<ReplayDetail, ApiError> {
        let pool = self.index()?;
        let hit =
            query::match_hit(&pool, arena_id).await.map_err(index_failure)?.ok_or_else(|| unknown_replay(arena_id))?;
        let roster = query::roster(&pool, arena_id).await.map_err(index_failure)?;

        let path = hit.replay_path.clone();
        let meta = blocking(move || read_header(&path)).await?;
        let header = meta.as_ref().map(|meta| ReplayHeader {
            player_name: meta.playerName.clone(),
            client_version: meta.clientVersionFromExe.clone(),
            date_time: meta.dateTime.clone(),
            duration_limit: meta.duration,
            players_per_team: meta.playersPerTeam,
        });

        let players: Vec<ReplayPlayer> = roster.into_iter().map(player).collect();
        let mut summary = summary(hit, meta.as_ref());
        // The roster names the recording player even where the header can no longer be read.
        if let Some(recorder) = players.iter().find(|player| player.is_self) {
            summary.self_player = SelfPlayer {
                name: Some(recorder.name.clone()),
                account_id: Some(recorder.account_id),
                entity_id: None,
                team_id: None,
                ship: Some(SelfShip {
                    id: recorder.ship.id,
                    index: Some(recorder.ship.index.clone()),
                    images: Some(recorder.ship.images.clone()),
                }),
            };
        }

        Ok(ReplayDetail { summary, header, players })
    }

    async fn results(&self, arena_id: ArenaId) -> Result<ReplayResults, ApiError> {
        let pool = self.index()?;
        let path = query::replay_path_for_arena(&pool, arena_id)
            .await
            .map_err(index_failure)?
            .ok_or_else(|| unknown_replay(arena_id))?;
        let unreadable = |reason: String| {
            ApiError::new(ErrorCode::ReplayUnreadable, format!("cannot read the replay {}: {reason}", path.display()))
        };
        let metadata = std::fs::metadata(&path).map_err(|error| unreadable(error.to_string()))?;
        // A FIFO would block the parse that opens it, holding a parse permit, until a writer came.
        if !metadata.is_file() {
            return Err(unreadable("it is not a file".to_owned()));
        }
        if metadata.len() > REPLAY_LIMIT {
            return Err(unreadable(format!("it is {} bytes, larger than any replay", metadata.len())));
        }
        let Some(game_data) = self.context.borrow().game_data.clone() else {
            return Err(ApiError::new(ErrorCode::NoGameData, "no game data is available; set the game directory"));
        };

        // Moved into the blocking parse, which runs on after a cancelled request.
        let permit = Arc::clone(&self.parses).acquire_owned().await.map_err(|error| internal(error.to_string()))?;
        let read = path.clone();
        let (parsed, meta) = blocking(move || {
            let _permit = permit;
            (parse_replay(&read, &game_data, None), read_header(&read))
        })
        .await?;
        let parsed = parsed.map_err(|error| unreadable(error.to_string()))?;

        let keys = ResultKeys {
            map_id: meta.as_ref().map(|meta| meta.mapName.clone()),
            map_key: meta.as_ref().map(|meta| map_key(&meta.mapName)),
            scenario_id: meta.as_ref().map(|meta| meta.scenario.clone()),
            game_mode_key: meta.as_ref().map(|meta| scenario_key(&meta.scenario)),
            vehicles: parsed.indexable.normalized.players.iter().map(vehicle_keys).collect(),
        };
        let export = serde_json::to_value(parsed.export.stripped())
            .map_err(|error| internal(format!("the export could not be encoded: {error}")))?;

        Ok(ReplayResults {
            arena_id: parsed.indexable.arena_id,
            build: parsed.indexable.version_build.map(Build::new),
            results_pending: parsed.indexable.results_pending,
            replay_path: path.to_string_lossy().into_owned(),
            export,
            keys,
        })
    }
}

impl Backend for AppBackend {
    fn ship(&self, ship: ShipIndex) -> ApiFuture<'_, Ship> {
        Box::pin(self.ship_details(ship))
    }

    fn ship_image(&self, ship: ShipIndex, kind: ShipImageKind) -> ApiFuture<'_, Png> {
        Box::pin(self.image(ship, kind))
    }

    fn translate(&self, request: TranslateRequest) -> ApiFuture<'_, Translations> {
        Box::pin(self.translations(request))
    }

    fn languages(&self, build: Option<Build>) -> ApiFuture<'_, Languages> {
        Box::pin(self.language_list(build))
    }

    fn replays(&self, query: ReplayQuery) -> ApiFuture<'_, ReplayPage> {
        Box::pin(self.replay_page(query))
    }

    fn replay(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayDetail> {
        Box::pin(self.replay_detail(arena_id))
    }

    fn replay_results(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayResults> {
        Box::pin(self.results(arena_id))
    }
}

/// The ship `index` names. Params that are not ships are not found either.
fn resolve_ship(provider: &GameMetadataProvider, index: &ShipIndex) -> Result<Rc<Param>, ApiError> {
    GameParamProvider::game_param_by_index(provider, index.as_str())
        .filter(|param| param.vehicle().is_some())
        .ok_or_else(|| ApiError::new(ErrorCode::UnknownShip, format!("the loaded build has no ship {index}")))
}

fn sort_spec(sort: Option<ReplaySort>, order: Option<SortOrder>) -> SortSpec {
    let column = match sort {
        Some(ReplaySort::Date) | None => SortColumn::Date,
        Some(ReplaySort::Map) => SortColumn::Map,
        Some(ReplaySort::Mode) => SortColumn::Mode,
        Some(ReplaySort::Outcome) => SortColumn::Outcome,
        Some(ReplaySort::Damage) => SortColumn::Damage,
        Some(ReplaySort::Kills) => SortColumn::Kills,
        Some(ReplaySort::Pr) => SortColumn::Pr,
        Some(ReplaySort::Mc) => SortColumn::Mc,
    };
    let direction = match order {
        Some(SortOrder::Ascending) => SortDirection::Ascending,
        // Largest and newest first, as the Search tab opens.
        Some(SortOrder::Descending) | None => SortDirection::Descending,
    };

    SortSpec { column, direction }
}

/// The header of the replay at `path`. `None` when the file is gone or unreadable, which leaves
/// only what the index recorded.
fn read_header(path: &Path) -> Option<ReplayMeta> {
    // The path is the index's, never a client's; a FIFO or device there would block the read.
    if !std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file()) {
        return None;
    }

    ReplayFile::meta_from_file(path)
        .inspect_err(|report| tracing::debug!(path = %path.display(), "local API: no replay header: {report}"))
        .ok()
}

fn summary(hit: MatchHit, meta: Option<&ReplayMeta>) -> ReplaySummary {
    // The header names the recording player's ship as `PASB110-Vermont`.
    let index = meta.and_then(|meta| meta.playerVehicle.split_once('-').map(|(index, _)| ShipIndex::new(index)));
    let ship = hit.self_ship_id.map(|id| ReplayShip {
        id,
        name: hit.self_ship_name.clone(),
        name_key: index.as_ref().map(|index| format!("IDS_{index}")),
        images: ShipImages::of(index.as_ref()),
        index,
    });

    let self_player = SelfPlayer {
        name: meta.map(|meta| meta.playerName.clone()),
        account_id: hit.self_account_id,
        entity_id: None,
        team_id: None,
        ship: ship.as_ref().map(|ship| SelfShip {
            id: ship.id,
            index: ship.index.clone(),
            images: ship.images.clone(),
        }),
    };

    ReplaySummary {
        arena_id: hit.arena_id,
        played_at: hit.timestamp,
        build: hit.version_build.map(Build::new),
        map: hit.map,
        map_id: meta.map(|meta| meta.mapName.clone()),
        map_key: meta.map(|meta| map_key(&meta.mapName)),
        game_mode: hit.game_mode,
        game_mode_id: hit.game_mode_id,
        scenario_id: meta.map(|meta| meta.scenario.clone()),
        game_mode_key: meta.map(|meta| scenario_key(&meta.scenario)),
        battle_type: hit.game_type,
        match_group: hit.match_group,
        outcome: match hit.outcome {
            MatchOutcome::Win => Outcome::Win,
            MatchOutcome::Loss => Outcome::Loss,
            MatchOutcome::Draw => Outcome::Draw,
            MatchOutcome::Unknown => Outcome::Unknown,
        },
        player_account_id: hit.self_account_id,
        self_player,
        ship,
        survived: hit.self_survived,
        damage: hit.self_damage,
        kills: hit.self_kills,
        personal_rating: hit.self_pr,
        match_contribution: hit.self_mc,
        economics: economics(hit.self_credits, hit.self_experience),
        results_available: hit.results_available,
        replay_path: hit.replay_path.to_string_lossy().into_owned(),
    }
}

fn economics(credits: Option<RecordCredits>, experience: Option<RecordExperience>) -> Option<ReplayEconomics> {
    if credits.is_none() && experience.is_none() {
        return None;
    }

    Some(ReplayEconomics {
        base_credits: credits.map(|credits| credits.base.value()),
        gross_credits: credits.map(|credits| credits.gross.value()),
        battle_cost: credits.map(|credits| credits.battle_cost.value()),
        net_credits: credits.map(|credits| credits.net.value()),
        ship_xp: experience.map(|experience| experience.ship.value()),
        free_xp: experience.and_then(|experience| experience.free).map(|free| free.value()),
    })
}

fn player(row: IndexedVehicleRow) -> ReplayPlayer {
    let index = ShipIndex::new(row.ship_index);

    ReplayPlayer {
        account_id: row.account_id,
        name: row.player_name,
        // The index stores a clanless player's tag as empty text.
        clan: (!row.clan.is_empty()).then_some(row.clan),
        realm: row.realm,
        relation: match row.relation {
            VehicleRelation::SelfPlayer => Relation::SelfPlayer,
            VehicleRelation::Ally => Relation::Ally,
            VehicleRelation::Enemy => Relation::Enemy,
        },
        is_self: row.relation == VehicleRelation::SelfPlayer,
        division_id: row.division_id,
        ship: ReplayPlayerShip {
            id: row.ship_id,
            name_key: format!("IDS_{index}"),
            images: ShipImages::for_ship(&index),
            index,
            name: row.ship_name,
            class: row.species,
            nation: row.nation,
            tier: row.tier,
            is_test_ship: row.is_test_ship,
        },
        survived: row.survived,
        damage: row.damage,
        kills: row.kills,
        spotting_damage: row.spotting,
        potential_damage: row.potential,
        damage_received: row.received,
        planes_killed: row.planes_killed,
        anti_air_damage: row.anti_air_damage,
        personal_rating: row.pr,
        match_contribution: row.mc,
        disconnected: row.disconnected,
    }
}

fn vehicle_keys(player: &NormalizedPlayer) -> VehicleKeys {
    let index = ShipIndex::new(player.ship_index.as_str());

    VehicleKeys {
        account_id: player.db_id,
        entity_id: player.entity_id,
        team_id: TeamId::from(player.team_id),
        is_self: player.is_self,
        ship_id: player.ship_id,
        ship_name_key: format!("IDS_{index}"),
        ship_images: ShipImages::for_ship(&index),
        ship_index: index,
        class: player.ship_class.name().to_owned(),
        class_key: player.ship_class.translation_id(),
        achievements: player
            .achievements
            .iter()
            .map(|achievement| AwardKey {
                id: achievement.name.clone(),
                // The achievement's UI name, which its keys are formed from.
                name_key: format!("IDS_ACHIEVEMENT_{}", achievement.icon_key),
                description_key: format!("IDS_ACHIEVEMENT_DESCRIPTION_{}", achievement.icon_key),
            })
            .collect(),
        ribbons: player
            .ribbons
            .iter()
            .map(|ribbon| {
                let sub = if ribbon.is_subribbon { "SUB" } else { "" };
                AwardKey {
                    id: ribbon.name.clone(),
                    name_key: format!("IDS_RIBBON_{sub}{}", ribbon.name),
                    description_key: format!("IDS_RIBBON_DESCRIPTION_{sub}{}", ribbon.name),
                }
            })
            .collect(),
    }
}

/// Runs blocking work off the runtime's workers.
async fn blocking<T>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, ApiError>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work).await.map_err(|error| internal(format!("the request's task failed: {error}")))
}

fn bad_request(message: String) -> ApiError {
    ApiError::new(ErrorCode::BadRequest, message)
}

fn internal(message: String) -> ApiError {
    ApiError::new(ErrorCode::Internal, message)
}

fn index_failure(error: IndexError) -> ApiError {
    internal(format!("the replay index could not be read: {error}"))
}

fn unknown_replay(arena_id: ArenaId) -> ApiError {
    ApiError::new(ErrorCode::UnknownReplay, format!("no indexed replay has arena id {arena_id}"))
}

#[cfg(test)]
mod tests {
    use wows_toolkit_config::index::rows::Credits;
    use wows_toolkit_config::index::rows::Experience;
    use wows_toolkit_config::index::rows::NetCredits;

    use super::*;

    #[test]
    fn a_summary_carries_the_economics_the_index_stored() {
        let credits = RecordCredits {
            base: Credits::new(80_000),
            gross: Credits::new(152_400),
            battle_cost: Credits::new(171_000),
            net: NetCredits::new(-18_600),
        };
        let experience = RecordExperience { ship: Experience::new(2_420), free: Some(Experience::new(121)) };

        assert_eq!(
            economics(Some(credits), Some(experience)),
            Some(ReplayEconomics {
                base_credits: Some(80_000),
                gross_credits: Some(152_400),
                battle_cost: Some(171_000),
                net_credits: Some(-18_600),
                ship_xp: Some(2_420),
                free_xp: Some(121),
            })
        );
    }

    /// A battle type that pays no credits still reports its experience.
    #[test]
    fn a_summary_without_credits_keeps_its_experience() {
        let experience = RecordExperience { ship: Experience::new(800), free: None };

        assert_eq!(
            economics(None, Some(experience)),
            Some(ReplayEconomics {
                base_credits: None,
                gross_credits: None,
                battle_cost: None,
                net_credits: None,
                ship_xp: Some(800),
                free_xp: None,
            })
        );
    }

    #[test]
    fn a_summary_without_earnings_has_no_economics() {
        assert_eq!(economics(None, None), None);
    }
}
