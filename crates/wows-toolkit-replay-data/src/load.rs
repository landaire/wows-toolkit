//! Replay parse into a [`ReplayReportModel`], and the game-data loads behind it.
//!
//! Reuses the shared pipeline end to end: `ReplayFile::from_file` -> a
//! packet walk through `BattleWorld` -> `NormalizedBattleReport::from_battle_report`
//! -> `ReplayReportModel::from_normalized`. None of those steps are
//! reimplemented here; this module only wires them together and caches the
//! expensive game-data load.
//!
//! **Scope.** Every replay is parsed against the exact build it was recorded
//! on, resolved from its own `clientVersionFromExe` -- never a "latest
//! installed build" heuristic, which would misparse (or outright fail to
//! parse) a replay recorded on an older build still present under `bin/` next
//! to a newer one. A replay whose build has no matching `bin/<build>`
//! directory in the install returns [`ReplayLoadError::UnsupportedVersion`]
//! rather than attempting to resolve it from a `wows-data-mgr` dump -- that
//! fallback path is deferred to a later milestone.
//!
//! **Caching.** Building the game VFS and [`GameMetadataProvider`] for one
//! build loads that whole build's data and is expensive; [`GameDataCache`]
//! loads a build -- either from [`load_current_build`] at app startup for the
//! current install's build, or lazily on the first replay that needs some
//! other build -- and reuses it for later replays recorded on the same build.
//! It holds the install's build and the one most recently asked for; an older
//! one is let go of and loaded again from the disk caches below when asked
//! for. The load itself runs outside any cache-wide
//! lock, so opening replays from two different builds concurrently does not
//! serialize one behind the other; only same-build opens dedupe onto one
//! load. Clone the cache (cheap: an `Arc` around a lock) to share it across
//! views.
//!
//! **GameParams disk cache.** Parsing `GameParams.data` out of the game
//! files is most of a build's load cost. [`GameMetadataProvider::from_vfs`]
//! is only called once per build ever, the first time any install parses it;
//! the parsed params are then written to `game_params_{build}.bin` under
//! [`wows_toolkit_config::storage_dir`] (see [`game_params_bin_path`]), and
//! every later load, this session or a future one, deserializes that file
//! instead of re-walking the VFS.
//!
//! **Versioned constants.** Per-build `CONSUMABLE_IDS`/`BATTLE_STAGES`
//! overrides (fetched from the wows-constants repo and cached
//! on disk) are read fresh on every parse from the shared disk cache at
//! `wows_toolkit_config::storage_dir()/constants_{build}.json`. A missing or
//! unreadable cache file is not an error: it falls back to
//! `serde_json::Value::Null`, which the downstream resolvers already treat as
//! "no overrides"; only a warning is logged.

mod build_slots;

use std::collections::BTreeSet;
use std::io::Read as _;
use std::num::NonZeroUsize;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::RwLock;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use gettext::Catalog;
use serde_json::Value;
use wows_battle_world::BattleWorld;
use wows_battle_world::ids::ShotTracking;
use wows_data_mgr::cas_vfs::BuildCas;
use wows_replay_insights::battle_report::NormalizedBattleReport;
use wows_replays::ParseError;
use wows_replays::ReplayFile;
use wows_replays::analyzer::Analyzer;
use wows_replays::game_constants::GameConstants;
use wows_replays::packet2::Parser;
use wows_replays::types::ArenaId;
use wows_replays::types::GameParamId;
use wows_toolkit_services::memory;
use wows_toolkit_services::memory::ByteCount;
use wows_toolkit_services::memory::MemoryMode;
use wows_toolkit_services::supervision::PanicReport;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;
use wows_toolkit_viewmodel::replay_export::Match as ExportedMatch;
use wows_toolkit_viewmodel::stats::PerGameStat;
use wows_toolkit_viewmodel::upload::Shareable;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::Version;
use wowsunpack::game_data::AssetsBin;
use wowsunpack::game_params::cache as game_params_cache;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::Param;
use wowsunpack::vfs::VfsPath;

use self::build_slots::BuildSlots;
use crate::error::AltRefusal;
use crate::error::ReplayLoadError;
use crate::fire_chance::FireChance;
use crate::install::installed_version;
use crate::model::ReplayReportModel;

/// Path to the versioned GameParams cache for `build`. Releases before 1.1
/// wrote the same file name in the same directory, so their caches are
/// read as they are.
fn game_params_bin_path(build: u32) -> PathBuf {
    let filename = format!("game_params_{build}.bin");
    if let Some(storage_dir) = wows_toolkit_config::storage_dir() {
        storage_dir.join(filename)
    } else {
        PathBuf::from(filename)
    }
}

/// A game translation catalog and the `texts/` directory it was read from.
pub struct GameTranslations {
    catalog: Catalog,
    language: String,
}

impl GameTranslations {
    /// The text `key` names. `None` when the catalog has no entry for it, which gettext reports
    /// by giving the key back.
    pub fn translate<'a>(&'a self, key: &'a str) -> Option<&'a str> {
        let text = self.catalog.gettext(key);

        (text != key).then_some(text)
    }

    /// The catalog's directory under `texts/`, such as `en` or `pt_br`.
    pub fn language(&self) -> &str {
        &self.language
    }
}

fn translation_directories(locale: &str) -> Vec<String> {
    let normalized = locale.replace('-', "_");
    let primary = normalized.split('_').next().unwrap_or("en").to_owned();
    let mut directories = Vec::new();
    for directory in [normalized, primary, "en".to_owned()] {
        if !directories.contains(&directory) {
            directories.push(directory);
        }
    }
    directories
}

fn parse_translation_catalog(path: &Path, build: u32, locale: &str) -> Option<GameTranslations> {
    let file = std::fs::File::open(path).ok()?;
    let catalog = Catalog::parse(file)
        .inspect_err(|err| tracing::warn!(build, locale, path = %path.display(), error = ?err, "game translation catalog would not parse"))
        .ok()?;
    Some(GameTranslations { catalog, language: locale.to_owned() })
}

fn load_translations_catalog(wows_dir: &Path, build: u32, locale: &str) -> Option<GameTranslations> {
    for directory in translation_directories(locale) {
        let path = wows_dir.join(format!("bin/{build}/res/texts/{directory}/LC_MESSAGES/global.mo"));
        if let Some(translations) = parse_translation_catalog(&path, build, &directory) {
            return Some(translations);
        }
    }
    None
}

fn load_dump_translations(cas: &BuildCas, locale: &str) -> Option<GameTranslations> {
    for directory in translation_directories(locale) {
        let Some(path) = cas.derived_path(&format!("translations/{directory}/LC_MESSAGES/global.mo")) else {
            continue;
        };
        if let Some(translations) = parse_translation_catalog(&path, cas.metadata().build, &directory) {
            return Some(translations);
        }
    }
    None
}

fn load_translations_for_build(
    wows_dir: Option<&Path>,
    dump_base: Option<&Path>,
    build: u32,
    locale: &str,
) -> Option<GameTranslations> {
    let dump_dir = dump_base.and_then(|base| dump_for_build(base, build, None));
    let cas = dump_dir.as_deref().and_then(BuildCas::open);

    translation_directories(locale)
        .iter()
        .find_map(|directory| read_build_translations(wows_dir, cas.as_ref(), build, directory))
}

/// `build`'s catalog in `directory`, from the install when it has the build and otherwise from the
/// game-data cache.
fn read_build_translations(
    wows_dir: Option<&Path>,
    cas: Option<&BuildCas>,
    build: u32,
    directory: &str,
) -> Option<GameTranslations> {
    if let Some(wows_dir) = wows_dir {
        let live_path = wows_dir.join(format!("bin/{build}/res/texts/{directory}/LC_MESSAGES/global.mo"));
        if let Some(translations) = parse_translation_catalog(&live_path, build, directory) {
            return Some(translations);
        }
    }
    let path = cas?.derived_path(&format!("translations/{directory}/LC_MESSAGES/global.mo"))?;

    parse_translation_catalog(&path, build, directory)
}

/// Whether `language` is a plain `texts/` directory name, such as `en` or `zh_tw`, and so safe to
/// join into a path.
fn is_language_directory(language: &str) -> bool {
    (1..=16).contains(&language.len()) && language.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

/// `build`'s catalog in exactly `language`, with no fallback to another language. `None` when
/// neither the install nor the game-data cache has one, or when `language` is not a directory name.
pub fn build_translations(
    wows_dir: Option<&Path>,
    dump_base: Option<&Path>,
    build: u32,
    language: &str,
) -> Option<GameTranslations> {
    if !is_language_directory(language) {
        return None;
    }
    let dump_dir = dump_base.and_then(|base| dump_for_build(base, build, None));
    let cas = dump_dir.as_deref().and_then(BuildCas::open);

    read_build_translations(wows_dir, cas.as_ref(), build, language)
}

/// Every language `build` has a catalog in, from the install and the game-data cache, sorted.
pub fn build_translation_languages(wows_dir: Option<&Path>, dump_base: Option<&Path>, build: u32) -> Vec<String> {
    let mut languages = Vec::new();

    if let Some(wows_dir) = wows_dir
        && let Ok(entries) = std::fs::read_dir(wows_dir.join(format!("bin/{build}/res/texts")))
    {
        let installed = entries
            .filter_map(Result::ok)
            .filter(|entry| entry.path().join("LC_MESSAGES/global.mo").is_file())
            .filter_map(|entry| entry.file_name().into_string().ok());
        languages.extend(installed);
    }

    let dump_dir = dump_base.and_then(|base| dump_for_build(base, build, None));
    if let Some(cas) = dump_dir.as_deref().and_then(BuildCas::open) {
        let cached = cas.metadata().derived.keys().filter_map(|path| {
            path.strip_prefix("translations/")?.strip_suffix("/LC_MESSAGES/global.mo").map(str::to_owned)
        });
        languages.extend(cached);
    }

    languages.retain(|language| is_language_directory(language));
    languages.sort();
    languages.dedup();

    languages
}

/// The language of the catalog a provider holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogLanguage {
    /// The catalog's directory under `texts/`, e.g. `en` or `pt_br`.
    pub language: String,
    /// The provider's [`GameMetadataProvider::translation_epoch`] once it held the catalog.
    pub translation_epoch: u64,
}

/// One installed build's `GameMetadataProvider` and base `GameConstants`
/// The `assets.bin` overlay and the blob both its layers read, built together
/// so the blob is read once rather than once per reader.
struct AssetsLayer {
    vfs: VfsPath,
    bytes: Option<Arc<Vec<u8>>>,
}

/// (before a replay's own versioned-constants overrides are merged in).
/// Building this loads that whole build's game data; see [`GameDataCache`].
pub struct LoadedGameData {
    provider: Arc<GameMetadataProvider>,
    base_constants: GameConstants,
    vfs: VfsPath,
    /// The same VFS with `content/assets.bin` overlaid, built on the first
    /// call to [`Self::vfs_with_assets`]. Kept apart from `vfs` because the
    /// overlay reads the whole 174 MiB blob onto the heap and indexes it, and
    /// almost nothing here addresses the paths inside it.
    assets_vfs: OnceLock<AssetsLayer>,
    /// The minimap fonts, parsed on the first call to [`Self::fonts`]. One
    /// set is shared by every renderer of this build rather than each loading
    /// its own: the Warhelios and CJK faces come to over 20 MiB.
    fonts: OnceLock<wows_minimap_renderer::GameFonts>,
    /// The build this data is for. A dump of a different build of the same
    /// version reports its own, which is what a per-build cache is keyed by.
    build: u32,
    version: Option<Version>,
    /// The language of the provider's catalog, recorded with each swap. Locked across the swap.
    catalog_language: Mutex<Option<CatalogLanguage>>,
}

impl LoadedGameData {
    /// The loaded build's metadata provider (ship/module/consumable
    /// GameParams, entity specs, asset lookups) -- the handle later
    /// milestones use to translate listing labels and resolve icons.
    pub fn provider(&self) -> &Arc<GameMetadataProvider> {
        &self.provider
    }

    /// The build this data is for.
    pub fn build(&self) -> u32 {
        self.build
    }

    pub fn version(&self) -> Option<Version> {
        self.version
    }

    /// The language of the provider's display names. `None` when it holds no catalog, or when its
    /// catalog was swapped other than through this data.
    pub fn catalog_language(&self) -> Option<CatalogLanguage> {
        let language = self.catalog_language.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        language.as_ref().filter(|language| language.translation_epoch == self.provider.translation_epoch()).cloned()
    }

    /// Swaps the provider's catalog for `translations` and records its language.
    fn set_translations(&self, translations: GameTranslations) {
        let mut language = self.catalog_language.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        self.provider.set_translations(translations.catalog);
        *language = Some(CatalogLanguage {
            language: translations.language,
            translation_epoch: self.provider.translation_epoch(),
        });
    }

    /// This build's base `GameConstants`, before a specific replay's own
    /// versioned-constants overrides are merged in (see `parse_replay`).
    pub fn base_constants(&self) -> &GameConstants {
        &self.base_constants
    }

    /// This build's VFS -- the handle `icons::IconCache::populate_from_rows`
    /// reads GUI asset bytes (ship-class, captain-skill, achievement, ribbon,
    /// consumable) from, without a second game-data load.
    pub fn vfs(&self) -> &VfsPath {
        &self.vfs
    }

    /// The same VFS, with the paths inside `content/assets.bin` resolvable.
    ///
    /// Built on first use and then shared: a reader who never opens the armor
    /// viewer never pays for it. Falls back to the package VFS when the
    /// overlay cannot be built, which is what a caller reading a path the
    /// packages also hold would have got anyway.
    pub fn vfs_with_assets(&self) -> &VfsPath {
        &self.assets_layer().vfs
    }

    /// The `assets.bin` blob behind [`Self::vfs_with_assets`], for a caller
    /// that parses it rather than addressing paths in it. Shared with the
    /// overlay, so the blob is held once. `None` when this build has none.
    pub fn assets_bin_bytes(&self) -> Option<&Arc<Vec<u8>>> {
        self.assets_layer().bytes.as_ref()
    }

    fn assets_layer(&self) -> &AssetsLayer {
        self.assets_vfs.get_or_init(|| match wowsunpack::game_data::overlay_assets_bin(&self.vfs) {
            Some(overlay) => AssetsLayer { vfs: overlay.vfs, bytes: Some(overlay.bytes) },
            None => {
                tracing::warn!(build = self.build, "no readable assets.bin; using the package VFS");
                AssetsLayer { vfs: self.vfs.clone(), bytes: None }
            }
        })
    }

    /// This build's minimap fonts, loaded on first use and shared by every
    /// renderer drawing for it. `GameFonts` clones by refcount.
    pub fn fonts(&self) -> &wows_minimap_renderer::GameFonts {
        self.fonts.get_or_init(|| wows_minimap_renderer::assets::load_game_fonts(&self.vfs))
    }

    /// `provider` and the files in `vfs` as `build`'s game data, for a test that names what a
    /// build holds.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test(provider: GameMetadataProvider, vfs: VfsPath, build: u32) -> Self {
        let base_constants = GameConstants::from_vfs(&vfs);
        Self {
            provider: Arc::new(provider),
            base_constants,
            vfs,
            assets_vfs: OnceLock::new(),
            fonts: OnceLock::new(),
            build,
            version: None,
            catalog_language: Mutex::new(None),
        }
    }

    /// [`Self::for_test`] for a build that names its version.
    #[cfg(any(test, feature = "test-support"))]
    pub fn for_test_with_version(provider: GameMetadataProvider, vfs: VfsPath, version: Version) -> Self {
        let build = version.build.map_or(0, std::num::NonZeroU32::get);

        Self { version: Some(version), ..Self::for_test(provider, vfs, build) }
    }

    /// Loads `build`'s game data from `wows_dir`. Callers are expected to
    /// have already checked `build` is present under `bin/` (see
    /// [`GameDataCache::get_or_load_build`]); this only reports the errors
    /// that can still occur while actually reading that build's files.
    fn load_build(wows_dir: &Path, build: u32, locale: &str) -> Result<Self, ReplayLoadError> {
        crate::heap_profile::mark(&format!("build{build}.begin"));
        let vfs = wowsunpack::game_data::build_game_vfs_for_build(wows_dir, build, AssetsBin::Omit)
            .map_err(|e| ReplayLoadError::GameData(e.to_string()))?;
        crate::heap_profile::mark(&format!("build{build}.vfs"));
        let provider = Self::load_provider(&vfs, build)?;
        crate::heap_profile::mark(&format!("build{build}.params"));
        let base_constants = GameConstants::from_vfs(&vfs);
        let version = version_from_vfs(&vfs);
        let loaded = Self {
            provider: Arc::new(provider),
            base_constants,
            vfs,
            assets_vfs: OnceLock::new(),
            fonts: OnceLock::new(),
            build,
            version,
            catalog_language: Mutex::new(None),
        };
        if let Some(translations) = load_translations_catalog(wows_dir, build, locale) {
            loaded.set_translations(translations);
        }
        crate::heap_profile::mark(&format!("build{build}.done"));

        Ok(loaded)
    }

    /// Loads a build out of the game-data cache, for a replay recorded on one
    /// the install no longer has.
    ///
    /// The cache is what the Settings drawer downloads, validates and repairs.
    /// Without this only replays from the installed build open, which is most
    /// of a week's worth and none of last year's.
    ///
    /// `build` is what the replay asked for; the dump that answers may be a
    /// different one of the same version, because build numbers are per server
    /// (the China client ships its own for the same major.minor.patch). The
    /// params are cached under the dump's own build number for that reason: one
    /// server's parameters must not answer for another's.
    fn load_dump(dump_dir: &Path, build: u32, locale: &str) -> Result<Self, ReplayLoadError> {
        let cas = BuildCas::open(dump_dir).ok_or_else(|| {
            ReplayLoadError::GameData(format!("no metadata.toml in the dump at {}", dump_dir.display()))
        })?;
        let dump_build = cas.metadata().build;
        if dump_build != build {
            tracing::info!(
                requested_build = build,
                dump_build,
                version = %cas.metadata().version,
                "serving a build from a different dump of the same version"
            );
        }

        let vfs = cas.vfs();
        // The dump's own rkyv cache is free where a parse is seconds and
        // hundreds of megabytes, so it is preferred; `load_game_params` then
        // falls back to this app's cache and finally to parsing the dump's VFS.
        let params = match cas.derived_path("game_params.rkyv").as_deref().and_then(game_params_cache::load) {
            Some(params) => params,
            None => load_game_params(&vfs, dump_build)?,
        };
        let provider = GameMetadataProvider::from_params_with_vfs(params, &vfs)
            .map_err(|e| ReplayLoadError::GameData(e.to_string()))?;

        let base_constants = GameConstants::from_vfs(&vfs);
        let version = version_from_vfs(&vfs);

        let loaded = Self {
            provider: Arc::new(provider),
            base_constants,
            vfs,
            assets_vfs: OnceLock::new(),
            fonts: OnceLock::new(),
            build: dump_build,
            version,
            catalog_language: Mutex::new(None),
        };
        if let Some(translations) = load_dump_translations(&cas, locale) {
            loaded.set_translations(translations);
        }

        Ok(loaded)
    }

    /// Loads `build`'s `GameMetadataProvider`, preferring the on-disk
    /// GameParams cache (see the module doc) over a full VFS parse. A cache
    /// miss (first load ever for this build, on either app) parses from the
    /// VFS and writes the cache for next time; a write failure is logged but
    /// not fatal, since the freshly parsed provider is still usable this
    /// session.
    fn load_provider(vfs: &VfsPath, build: u32) -> Result<GameMetadataProvider, ReplayLoadError> {
        GameMetadataProvider::from_params_with_vfs(load_game_params(vfs, build)?, vfs)
            .map_err(|e| ReplayLoadError::GameData(e.to_string()))
    }
}

fn version_from_vfs(vfs: &VfsPath) -> Option<Version> {
    let mut contents = String::new();
    vfs.join("scripts/entity_defs/Account.def").ok()?.open_file().ok()?.read_to_string(&mut contents).ok()?;
    Version::from_account_def(&contents)
}

/// `build`'s decoded game parameters, preferring the on-disk cache (see the
/// module doc) over a full VFS parse. A cache miss (first load ever for this
/// build, on either app) parses from the VFS and writes the cache for next
/// time; a write failure is logged but not fatal, since the freshly parsed
/// parameters are still usable this session.
pub fn load_game_params(vfs: &VfsPath, build: u32) -> Result<Vec<Param>, ReplayLoadError> {
    let cache_path = game_params_bin_path(build);

    if let Some(params) = game_params_cache::load(&cache_path) {
        tracing::debug!(build, path = %cache_path.display(), "loaded GameParams from disk cache");
        return Ok(params);
    }

    tracing::info!(build, "no GameParams disk cache; parsing from game files");
    // The params alone: a whole provider would also parse the entity scripts, and its params
    // would then be copied out of it while it is still held.
    let mut data = Vec::new();
    vfs.join("content/GameParams.data")
        .and_then(|file| file.open_file())
        .map_err(|e| ReplayLoadError::GameData(e.to_string()))?
        .read_to_end(&mut data)
        .map_err(|e| ReplayLoadError::GameData(e.to_string()))?;
    let params = GameMetadataProvider::params_from_data(data).map_err(|e| ReplayLoadError::GameData(e.to_string()))?;
    if let Err(e) = game_params_cache::save(&cache_path, &params) {
        tracing::warn!(build, path = %cache_path.display(), error = %e, "failed to write GameParams disk cache");
    }

    Ok(params)
}

/// One build's load outcome, filled in exactly once. `Arc`-shared so every
/// caller waiting on the same build's slot (see [`GameDataCache::get_or_load_build`])
/// observes the same result without holding any lock while the load itself
/// runs.
type BuildSlot = OnceLock<Result<Arc<LoadedGameData>, ReplayLoadError>>;

/// Lazily loads and caches each installed build's game data, keyed by build
/// number, so repeated [`parse_replay`] calls for replays on the same build
/// never reload that build's whole game VFS. Cheap to clone (an `Arc` around
/// a lock); share one instance across every replay-inspector view that opens
/// replays.
///
/// At most [`resident_builds`] builds are held; see [`build_slots`].
///
/// The map lock only ever guards inserting/looking up a build's [`BuildSlot`];
/// it is released before the (multi-second) VFS + `GameParams` load runs, so
/// opening two different builds concurrently does not serialize one behind
/// the other. Same-build concurrent opens still dedupe onto that build's
/// single `OnceLock`, which loads once and hands every waiter the same
/// result. A poisoned map lock (some other panic while holding it very
/// briefly) is recovered via the poisoned guard's inner value rather than
/// propagated as a hard panic, so a single bad load can never take down every
/// future open for the session.
#[derive(Clone)]
pub struct GameDataCache {
    wows_dir: Option<PathBuf>,
    /// Shared by every clone, so a change of setting reaches the next build load
    /// wherever it starts.
    storage: Arc<RwLock<CacheStorage>>,
    locale: Arc<Mutex<String>>,
    locale_generation: Arc<AtomicU64>,
    loaded: Arc<Mutex<BuildSlots>>,
}

/// How many builds a [`GameDataCache`] holds: the install's own and the one most recently asked
/// for besides it, or only the install's own when memory is constrained.
fn resident_builds(mode: MemoryMode) -> NonZeroUsize {
    match mode {
        MemoryMode::Normal => NonZeroUsize::new(2).expect("nonzero"),
        MemoryMode::Constrained => NonZeroUsize::MIN,
    }
}

/// The memory a build load is refused without: one build's game data and the room its load
/// works in.
const BUILD_LOAD_NEED: ByteCount = ByteCount::mib(512);

impl GameDataCache {
    pub fn new(wows_dir: PathBuf) -> Self {
        Self::with_install(Some(wows_dir))
    }

    pub fn without_install() -> Self {
        Self::with_install(None)
    }

    /// A cache with no install that holds `data` as already loaded, for a test that names what a
    /// build holds.
    #[cfg(any(test, feature = "test-support"))]
    pub fn holding_for_test(data: Arc<LoadedGameData>) -> Self {
        let cache = Self::without_install();
        cache.slots().hold(data);

        cache
    }

    fn slots(&self) -> std::sync::MutexGuard<'_, BuildSlots> {
        self.loaded.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn with_install(wows_dir: Option<PathBuf>) -> Self {
        let storage = CacheStorage { dump_base: wows_toolkit_config::game_data_dump_base(), auto_dump: false };

        Self {
            wows_dir,
            storage: Arc::new(RwLock::new(storage)),
            locale: Arc::new(Mutex::new("en".to_owned())),
            locale_generation: Arc::new(AtomicU64::new(0)),
            loaded: Arc::new(Mutex::new(BuildSlots::default())),
        }
    }

    /// Whether a game install is configured, against which a build can be judged unreadable.
    pub fn has_install(&self) -> bool {
        self.wows_dir.as_deref().is_some_and(|directory| !directory.as_os_str().is_empty())
    }

    fn dump_base(&self) -> Option<PathBuf> {
        self.storage.read().unwrap_or_else(|poisoned| poisoned.into_inner()).dump_base.clone()
    }

    fn auto_dumps(&self) -> bool {
        self.storage.read().unwrap_or_else(|poisoned| poisoned.into_inner()).auto_dump
    }

    pub fn with_locale(self, locale: &str) -> Self {
        let mut current = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = locale.to_owned();
        self.locale_generation.fetch_add(1, Ordering::AcqRel);
        drop(current);
        self
    }

    pub fn set_locale(&self, locale: &str) {
        let generation = {
            let mut current = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            *current = locale.to_owned();
            self.locale_generation.fetch_add(1, Ordering::AcqRel) + 1
        };
        let builds = self.slots().all_loaded();
        for loaded in builds {
            let build = loaded.build();
            let translations =
                load_translations_for_build(self.wows_dir.as_deref(), self.dump_base().as_deref(), build, locale);
            if let Some(translations) = translations {
                let current = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                if *current == locale && self.locale_generation.load(Ordering::Acquire) == generation {
                    loaded.set_translations(translations);
                }
            }
        }
    }

    /// Whether loading a build out of the install also writes it to the cache,
    /// so the replays recorded on it still open after the game updates.
    ///
    /// This is what the `auto_dump_game_data` checkbox governs. Off by default,
    /// which is the stored default too: a dump is gigabytes.
    pub fn with_auto_dump(self, auto_dump: bool) -> Self {
        self.set_auto_dump(auto_dump);
        self
    }

    /// [`Self::with_auto_dump`] for a cache already in use, from the next build
    /// loaded on.
    pub fn set_auto_dump(&self, auto_dump: bool) {
        self.storage.write().unwrap_or_else(|poisoned| poisoned.into_inner()).auto_dump = auto_dump;
    }

    /// Points the cache at the directory the reader chose for it, the
    /// `game_data_cache_dir` setting. An empty string is the default location.
    pub fn with_cache_dir(self, custom: &str) -> Self {
        self.set_cache_dir(custom);
        self
    }

    /// [`Self::with_cache_dir`] for a cache already in use. Builds already
    /// loaded stay; the next one is read from and dumped to `custom`.
    pub fn set_cache_dir(&self, custom: &str) {
        let dump_base = wows_toolkit_config::game_data_dump_base_with_override(custom);
        self.storage.write().unwrap_or_else(|poisoned| poisoned.into_inner()).dump_base = dump_base;
    }

    /// Whether this build could be read at all: installed, already loaded, or in
    /// the game-data cache.
    ///
    /// Asked before anything is loaded, so a listing can say which of its
    /// replays nothing can open. `version` is the replay's own, for the
    /// cross-server fallback the cache index applies.
    pub fn can_read_build(&self, build: u32, version: Option<&str>) -> bool {
        if self.loaded_build(build).is_some() {
            return true;
        }
        if self.wows_dir.as_deref().is_some_and(|directory| {
            wowsunpack::game_data::list_available_builds(directory).is_ok_and(|available| available.contains(&build))
        }) {
            return true;
        }
        self.dump_base().as_deref().and_then(|base| dump_for_build(base, build, version)).is_some()
    }

    /// Where `build`'s dump sits, for a caller reading a file written beside it.
    pub fn dump_dir_for(&self, build: u32, version: Option<&str>) -> Option<PathBuf> {
        self.dump_base().as_deref().and_then(|base| dump_for_build(base, build, version))
    }

    /// `build`'s game data if it is already loaded, without loading it.
    ///
    /// For a caller that would like a name but will not pay a build load for
    /// it: the Search tab's results can span years of replays, and loading
    /// every build they were recorded on to label a column would cost far
    /// more than the labels are worth.
    pub fn loaded_build(&self, build: u32) -> Option<Arc<LoadedGameData>> {
        self.slots().loaded(build)
    }

    /// The newest build already open, whatever the caller was asking about.
    ///
    /// For drawing a map before a replay has been read: map art is the live
    /// install's for all but a removed map, and a hover has to put something
    /// on screen long before the build a replay was recorded on could be
    /// loaded. `None` before the startup preload has finished, which is the
    /// case a caller shows nothing for rather than waiting.
    pub fn newest_loaded(&self) -> Option<Arc<LoadedGameData>> {
        self.slots().newest()
    }

    /// Lets go of every loaded build but the newest, for a caller that needs the memory back.
    /// A build let go of is freed once no caller holds it, and loaded again when next asked for.
    pub fn release_all_but_newest(&self) {
        self.slots().release_beyond(NonZeroUsize::MIN);
    }

    /// The greatest full version among builds already loaded.
    pub fn latest_loaded_version(&self) -> Option<Version> {
        self.slots().all_loaded().iter().filter_map(|loaded| loaded.version()).max()
    }

    /// Returns `build`'s cached game data, loading and caching it first if
    /// this is the first replay on that build. Checks `build` is actually
    /// installed before attempting the (expensive) VFS build, so a replay
    /// from an uninstalled build reports [`ReplayLoadError::UnsupportedVersion`]
    /// rather than a generic [`ReplayLoadError::GameData`].
    ///
    /// A failed load is not cached permanently: its slot is dropped from the
    /// map afterward so a later open (e.g. once a transient I/O error clears,
    /// or the build gets installed mid-session) gets to retry instead of
    /// replaying the same cached failure forever.
    pub fn get_or_load_build(&self, build: u32) -> Result<Arc<LoadedGameData>, ReplayLoadError> {
        self.get_or_load_build_for(build, None)
    }

    /// As [`Self::get_or_load_build`], with the version of the replay that is
    /// asking.
    ///
    /// The version is what identifies the data a replay needs when the exact
    /// build is not cached: build numbers are per server, so the China client
    /// ships a different one for the same `major.minor.patch` and its dump serves
    /// just as well. A caller with no version gets the exact build or nothing.
    pub fn get_or_load_build_for(
        &self,
        build: u32,
        version: Option<&Version>,
    ) -> Result<Arc<LoadedGameData>, ReplayLoadError> {
        let hint = version.map(|version| format!("{}.{}.{}", version.major, version.minor, version.patch));
        let slot = self.slots().slot(build);

        let (locale, generation) = {
            let locale = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            (locale.clone(), self.locale_generation.load(Ordering::Acquire))
        };
        let result = slot
            .get_or_init(|| {
                Self::load_build_checked(
                    self.wows_dir.as_deref(),
                    self.dump_base().as_deref(),
                    build,
                    hint.as_deref(),
                    &locale,
                )
            })
            .clone();

        let (current_locale, current_generation) = {
            let locale = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            (locale.clone(), self.locale_generation.load(Ordering::Acquire))
        };
        if generation != current_generation
            && let Ok(loaded) = &result
            && let Some(translations) = load_translations_for_build(
                self.wows_dir.as_deref(),
                self.dump_base().as_deref(),
                loaded.build(),
                &current_locale,
            )
        {
            let locale = self.locale.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if *locale == current_locale && self.locale_generation.load(Ordering::Acquire) == current_generation {
                loaded.set_translations(translations);
            }
        }

        // Written after the load rather than during it: the dump reads the same
        // files, and a reader waiting for a replay should not wait for gigabytes
        // of copying first.
        if result.is_ok() && self.auto_dumps() {
            self.dump_installed_build(build);
        }

        match &result {
            Ok(_) => self.slots().release_beyond(resident_builds(memory::mode())),
            Err(_) => self.slots().forget(build, &slot),
        }

        result
    }

    /// Runs the actual (expensive) load for `build`, outside the map lock.
    /// Wrapped in `catch_unwind` so a panic deep in VFS/`GameParams` parsing
    /// (a malformed idx or params blob) surfaces as
    /// [`ReplayLoadError::GameData`] instead of unwinding out of the
    /// `OnceLock` initializer and the background task that runs this.
    /// Writes `build` into the game-data cache, if it is the installed build and
    /// the cache has no dump of it yet.
    ///
    /// Only the installed build: a build that came out of the cache is already
    /// there, and there is nothing else to dump from. The version comes from the
    /// install's own `preferences.xml`, which is what names the data being
    /// copied, and a dump already present is left alone.
    fn dump_installed_build(&self, build: u32) {
        let Some(dump_base) = self.dump_base() else { return };
        let Some(wows_dir) = self.wows_dir.clone() else { return };
        let Some(version) = installed_version(&wows_dir) else {
            tracing::warn!("auto-dump: the install names no version, so nothing is dumped");
            return;
        };
        if version.build_number() != Some(build) {
            return;
        }

        let version_str = format!("{}.{}.{}", version.major, version.minor, version.patch);
        if wows_data_mgr::dump::dump_exists(&dump_base, &version_str, build) {
            return;
        }
        let dump_dir = wows_data_mgr::dump::dump_dir(&dump_base, &version_str, build);
        if !claim_auto_dump(&dump_dir) {
            return;
        }

        // On a thread of its own: this walks the whole install and writes
        // gigabytes, and nothing waits for the result.
        let spawned = std::thread::Builder::new().name("auto-dump-game-data".to_owned()).spawn(move || {
            match wows_data_mgr::dump::dump_renderer_data(
                &wows_dir,
                build,
                &version_str,
                &dump_base,
                None,
                true,
                wows_data_mgr::dump::ArmorExtraction::Skip,
            ) {
                Ok(()) => {
                    tracing::info!(build, version = %version_str, "auto-dump: the build is now cached");
                    copy_constants_into_dump(&dump_base, &version_str, build);
                }
                Err(err) => tracing::warn!(build, version = %version_str, error = ?err, "auto-dump failed"),
            }
        });
        if let Err(err) = spawned {
            AUTO_DUMPS_CLAIMED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).remove(&dump_dir);
            tracing::warn!(error = %err, "auto-dump: no thread to dump on");
        }
    }

    fn load_build_checked(
        wows_dir: Option<&Path>,
        dump_base: Option<&Path>,
        build: u32,
        version: Option<&str>,
        locale: &str,
    ) -> Result<Arc<LoadedGameData>, ReplayLoadError> {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let installed = wows_dir.filter(|wows_dir| match wowsunpack::game_data::list_available_builds(wows_dir) {
                Ok(available) => available.contains(&build),
                Err(error) => {
                    tracing::warn!(%error, "Could not list installed builds; checking cached data");
                    false
                }
            });
            // Not installed: the game-data cache is asked next, which is what it
            // is kept for.
            let source = match installed {
                Some(wows_dir) => BuildSource::Install(wows_dir),
                None => match dump_base.and_then(|base| dump_for_build(base, build, version)) {
                    Some(dump_dir) => BuildSource::Dump(dump_dir),
                    None => {
                        return Err(ReplayLoadError::UnsupportedVersion { build, version: version.map(str::to_owned) });
                    }
                },
            };

            // Held until the load ends, so a load of another build started meanwhile counts it.
            let _admission = memory::admit(BUILD_LOAD_NEED).map_err(|shortfall| ReplayLoadError::NotEnoughMemory {
                needed: shortfall.needed,
                available: shortfall.available,
            })?;
            match source {
                BuildSource::Install(wows_dir) => LoadedGameData::load_build(wows_dir, build, locale),
                BuildSource::Dump(dump_dir) => LoadedGameData::load_dump(&dump_dir, build, locale),
            }
        }));

        match outcome {
            Ok(result) => result.map(Arc::new),
            Err(panic) => Err(ReplayLoadError::GameData(format!("game data load panicked: {}", panic_message(&panic)))),
        }
    }
}

/// Where a build's game data is read from.
enum BuildSource<'a> {
    Install(&'a Path),
    Dump(PathBuf),
}

/// Where builds are cached, and whether a build loaded out of the install is
/// written there.
struct CacheStorage {
    /// Where the dumped builds are, for a replay the install cannot answer.
    ///
    /// `None` only when there is no storage directory at all, which is the one
    /// case nothing can be cached anywhere.
    dump_base: Option<PathBuf>,
    /// The `auto_dump_game_data` setting.
    auto_dump: bool,
}

/// Dump directories an auto-dump has been started for in this process.
///
/// Process-wide rather than per cache, as a settings change replaces the cache
/// while a dump the old one started is still writing. Entries stay for the life
/// of the process, so a failed dump is not repeated for every replay opened.
static AUTO_DUMPS_CLAIMED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Whether the caller is the first in this process to auto-dump into `dump_dir`.
fn claim_auto_dump(dump_dir: &Path) -> bool {
    AUTO_DUMPS_CLAIMED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(dump_dir.to_path_buf())
}

/// Puts this app's versioned constants in the dump beside the build, so a later
/// read of that dump decodes with the same mappings this one did.
fn copy_constants_into_dump(dump_base: &Path, version: &str, build: u32) {
    let constants = load_versioned_constants(build);
    if constants.is_null() {
        return;
    }
    let dump_dir = wows_data_mgr::dump::dump_dir(dump_base, version, build);
    match serde_json::to_vec_pretty(&constants) {
        Ok(bytes) => {
            if let Err(err) = std::fs::write(dump_dir.join("constants.json"), bytes) {
                tracing::warn!(build, error = %err, "auto-dump: the constants were not written beside the dump");
            }
        }
        Err(err) => tracing::warn!(build, error = %err, "auto-dump: the constants would not serialize"),
    }
}

/// The dumped build that answers for `build`, if the cache holds one.
///
/// Exact by build number where the cache has it. Failing that, the index's own
/// version fallback picks the nearest build of the same version, which is how a
/// replay from another server's client is served (`BuildsIndex::resolve_build`).
/// A cache written before `builds.toml` existed is read by its directory name,
/// which ends in the build number.
fn dump_for_build(dump_base: &Path, build: u32, version: Option<&str>) -> Option<PathBuf> {
    match wows_data_mgr::builds::BuildsIndex::load(&dump_base.join("builds.toml")) {
        Ok(index) => {
            if let Some((entry, exact)) = index.resolve_build(build, version) {
                if !exact {
                    tracing::warn!(build, served_by = entry.build, version = %entry.version, "no exact dump for this build");
                }
                return Some(dump_base.join(&entry.dir));
            }
        }
        // The directory-name lookup below still finds a dump by its build number.
        Err(err) => tracing::warn!(build, error = ?err, "the game data builds index does not load"),
    }

    let suffix = format!("_{build}");
    std::fs::read_dir(dump_base).ok()?.flatten().map(|entry| entry.path()).find(|path| {
        path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.ends_with(&suffix))
            && path.join("metadata.toml").exists()
    })
}

/// Drops the per-build caches for builds nothing can open any more.
///
/// A `game_params_<build>.bin` is hundreds of megabytes and one is written per
/// build ever opened, so a year of game updates leaves gigabytes behind.
///
/// A build is kept when the install has it or the game-data cache has a dump for
/// it: both open, and a dumped build's cache is as expensive to rebuild as an
/// installed one's.
pub fn prune_stale_caches(wows_dir: &Path, dump_base: Option<&Path>) {
    let Some(storage_dir) = wows_toolkit_config::storage_dir() else { return };

    let mut keep: std::collections::HashSet<u32> =
        wowsunpack::game_data::list_available_builds(wows_dir).unwrap_or_default().into_iter().collect();
    if let Some(base) = dump_base {
        let index = match wows_data_mgr::builds::BuildsIndex::load(&base.join("builds.toml")) {
            Ok(index) => index,
            Err(err) => {
                // Without the index the keep set is incomplete, and pruning would delete live caches.
                tracing::warn!(error = ?err, "not pruning caches: the game data builds index does not load");
                return;
            }
        };
        keep.extend(index.builds.iter().map(|entry| entry.build));
        // A dump written before the index existed is named for its build.
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(build) = name.to_string_lossy().rsplit('_').next().and_then(|tail| tail.parse::<u32>().ok())
                else {
                    continue;
                };
                if entry.path().join("metadata.toml").exists() {
                    keep.insert(build);
                }
            }
        }
    }

    // Nothing to compare against is not licence to delete everything: an install
    // that could not be listed and no cache means this pass knows nothing.
    if keep.is_empty() {
        return;
    }

    // The cache from before these were keyed by build, which no build can use.
    let _ = std::fs::remove_file(storage_dir.join("game_params.bin"));

    let Ok(entries) = std::fs::read_dir(&storage_dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let stale = stale_cache_build(&name).is_some_and(|build| !keep.contains(&build));
        if stale && let Err(err) = std::fs::remove_file(entry.path()) {
            tracing::warn!(file = %name, error = %err, "a stale per-build cache could not be dropped");
        }
    }
}

/// The build a per-build cache file belongs to, if it is one. A partial write
/// of a cache belongs to its build too, so one a crash left behind goes with it.
fn stale_cache_build(name: &str) -> Option<u32> {
    let params = name.strip_suffix(".partial").unwrap_or(name);
    let rest = params.strip_prefix("game_params_").and_then(|rest| rest.strip_suffix(".bin"));
    let rest = rest.or_else(|| name.strip_prefix("constants_").and_then(|rest| rest.strip_suffix(".json")));
    rest?.parse().ok()
}

/// Determines the current installed build (the highest build number under
/// `wows_dir/bin`, matching [`wowsunpack::game_data::build_game_vfs`]'s own
/// "latest build" choice) and loads it through `game_data`. Loading through
/// the shared cache -- rather than a separate one-off load -- is what lets
/// a replay parse skip straight to an already-warm slot for replays recorded
/// on this build. Synchronous and CPU-bound; run it off the UI thread.
pub fn load_current_build(wows_dir: &Path, game_data: &GameDataCache) -> Result<Arc<LoadedGameData>, String> {
    let available = wowsunpack::game_data::list_available_builds(wows_dir).map_err(|e| e.to_string())?;
    let build =
        *available.last().ok_or_else(|| format!("no installed builds found under {}/bin", wows_dir.display()))?;
    game_data.get_or_load_build(build).map_err(|e| e.to_string())
}

/// Extracts a human-readable message out of a caught panic payload, falling
/// back to a generic message for payloads that are neither `&str` nor
/// `String` (the two types `panic!`/`.expect()` actually produce).
fn panic_message(panic: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = panic.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = panic.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

/// Reads every recording of one battle into a single report.
///
/// The merge walks all of the streams together so the world sees what any of
/// them saw. Returns the report and whether every stream was read to its end,
/// which is what the single-replay path calls `read_whole`: a recording of a
/// battle still in progress has an unreadable tail in either path.
fn merged_report(
    primary: &ReplayFile,
    alts: &[PathBuf],
    loaded: &LoadedGameData,
    constants: &GameConstants,
    version: Version,
) -> Result<(wows_battle_world::report::BattleReport, bool), ReplayLoadError> {
    let mut read = Vec::with_capacity(alts.len());
    for path in alts {
        let alt = ReplayFile::from_file(path).map_err(|report| ReplayLoadError::Parse(format!("{report:?}")))?;
        read.push(alt);
    }

    let mut session = wows_battle_world::merged::MergedReplays::new(
        loaded.provider.entity_specs(),
        loaded.provider.as_ref(),
        constants,
        version,
        primary,
        &read,
    )
    .map_err(|err| ReplayLoadError::Parse(err.to_string()))?;

    while session.step().map_err(|err| ReplayLoadError::Parse(err.to_string()))?.is_some() {}
    session.finish();
    let read_whole = !session.truncated();
    Ok((session.into_world().into_report(), read_whole))
}

/// Whether a recording belongs to the battle a report was read from.
///
/// Two answers that both mean no: a different game version, whose packets the
/// same parser would read as something else, and a different battle. `None` for
/// an arena id that could not be read at all, which is not evidence either way
/// and is refused for that reason.
pub fn alt_belongs(
    primary_version: &str,
    alt_version: &str,
    primary_arena: Option<wows_replays::types::ArenaId>,
    alt_arena: Option<wows_replays::types::ArenaId>,
) -> Result<(), AltRefusal> {
    if primary_version != alt_version {
        return Err(AltRefusal::Version { primary: primary_version.to_owned(), alt: alt_version.to_owned() });
    }
    match (primary_arena, alt_arena) {
        (_, None) => Err(AltRefusal::NoArenaId),
        (Some(primary), Some(alt)) if primary != alt => Err(AltRefusal::OtherBattle { primary, alt }),
        _ => Ok(()),
    }
}

/// Reads the disk-cached versioned constants for `build`
/// (`constants_{build}.json` under the shared storage directory). Falls back
/// to `Value::Null` (no overrides) whenever the storage directory is
/// unavailable, the file is missing, or it fails to parse, logging a warning
/// in each case; this is a degraded-but-valid parse, not an error.
fn load_versioned_constants(build: u32) -> Value {
    let Some(storage_dir) = wows_toolkit_config::storage_dir() else {
        tracing::warn!(build, "no storage directory available; parsing without versioned constants");
        return Value::Null;
    };

    let path = storage_dir.join(format!("constants_{build}.json"));
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!(build, path = %path.display(), error = %e, "no cached versioned constants; parsing without overrides");
            return Value::Null;
        }
    };

    match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(e) => {
            tracing::warn!(build, path = %path.display(), error = %e, "cached versioned constants did not parse; parsing without overrides");
            Value::Null
        }
    }
}

/// The constants this build decodes its battle results through, and how far they
/// can be trusted.
///
/// Read from three sources, in order: the build's own dump, the versioned
/// storage cache, and the copy embedded in this executable. Judging only the
/// cache would call a replay mismatched on a machine that has simply never
/// fetched one.
fn resolve_constants(
    build: u32,
    version: &Version,
    game_data: &GameDataCache,
) -> (Value, wows_toolkit_viewmodel::index_rows::ConstantsFit) {
    let dump_constants = game_data
        .dump_dir_for(build, Some(&format!("{}.{}.{}", version.major, version.minor, version.patch)))
        .and_then(|dir| std::fs::read(dir.join("constants.json")).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let cached_constants = match load_versioned_constants(build) {
        Value::Null => None,
        cached => Some(cached),
    };
    wows_toolkit_viewmodel::index_rows::resolve_replay_constants(
        dump_constants,
        cached_constants,
        embedded_constants(),
        build,
        Some(*version),
    )
}

/// The mapping this executable was built with, for a build nothing newer has
/// been published or fetched for.
fn embedded_constants() -> &'static Value {
    static EMBEDDED: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    EMBEDDED.get_or_init(|| {
        serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/constants.json")))
            .expect("the embedded constants did not parse")
    })
}

/// The constants a replay recorded on `build`/`version` decodes with.
pub fn decode_constants(
    loaded: &LoadedGameData,
    build: u32,
    version: Version,
    game_data: &GameDataCache,
) -> GameConstants {
    let (constants_json, _) = resolve_constants(build, &version, game_data);
    merge_decode_constants(loaded, &constants_json, version)
}

/// The constants the build `loaded` holds decodes with, for a walk over
/// replays that all read through that one build.
pub fn loaded_build_constants(loaded: &LoadedGameData, game_data: &GameDataCache) -> GameConstants {
    match loaded.version() {
        Some(version) => decode_constants(loaded, loaded.build(), version, game_data),
        // Versioned constants are looked up by version, so a build that names
        // none has only its own.
        None => loaded.base_constants().clone(),
    }
}

/// The build's game constants overlaid with its resolved versioned constants.
fn merge_decode_constants(loaded: &LoadedGameData, constants_json: &Value, version: Version) -> GameConstants {
    let mut constants = loaded.base_constants.clone();
    constants.merge_replay_constants(constants_json, version);
    wowsunpack::game_constants::apply_version_consumables(constants.common_mut(), version);
    constants
}

/// Whose recordings a battle was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perspectives {
    /// Its own recording alone.
    Own,
    /// Its own and other recordings of the same battle, which carry what their players' clients
    /// saw, an enemy's build among it.
    Merged,
}

/// One parsed replay: the presentation model, plus the [`LoadedGameData`] it
/// was parsed against. Callers that need to resolve icon bytes for the
/// model's rows (ship-class, achievement, ribbon, captain-skill, consumable,
/// nation flag) read them from `game_data.vfs()` -- the exact VFS the parse
/// itself used, so resolving icons never triggers a second game-data load.
pub struct ParsedReplay {
    pub model: ReplayReportModel,
    /// The battle as the replay index reads it, kept from this parse so
    /// indexing does not walk the packets a second time.
    pub indexable: IndexableBattle,
    /// The match as the Export menu writes it, kept in its debug form: the
    /// debug toggle is a runtime one, so an ordinary export strips a copy
    /// rather than reparsing.
    pub export: ExportedMatch,
    /// What the data-sharing setting needs to decide what this battle
    /// contributes, taken while the report was still open.
    pub shareable: Shareable,
    pub game_data: Arc<LoadedGameData>,
    /// Whether other recordings of the battle were read with this one.
    pub perspectives: Perspectives,
    /// Pretty-printed replay header/metadata JSON (`ReplayFile::raw_meta`),
    /// for the debug-mode raw-metadata viewer. Falls back to the unparsed raw
    /// string when it does not parse as JSON.
    pub raw_metadata_json: String,
    /// Pretty-printed battle-results JSON (`BattleReport::battle_results`),
    /// for the debug-mode raw-results viewer. `None` when the replay carries
    /// no battle-results packet (e.g. the player left before the server sent
    /// one).
    pub raw_results_json: Option<String>,
    /// The same results with their positional arrays resolved to named
    /// fields, for the debug-mode mapped viewer. `None` for the same reason
    /// the raw payload is.
    pub mapped_results_json: Option<String>,
    /// The recording player's effective fire chance, when the facts behind it
    /// resolve. See
    /// [`wows_replay_insights::fire_chance::sections::compute_fire_chance`].
    /// Named here because this is where the replay's build is open.
    pub fire_chance: Option<FireChance>,
    /// This battle as the Stats tab records it. `None` when the replay names
    /// no recording player.
    pub session_stat: Option<PerGameStat>,
    /// What an export of this battle is called, without its extension: ship,
    /// map, scenario, mode and time.
    /// Kept from the parse because it needs the build's own translations.
    pub export_stem: String,
}

/// What the replay index needs from one parsed battle.
///
/// The figures themselves are all on [`NormalizedBattleReport`]; what is
/// beside it here is what the battle report carries and the normalized form
/// does not.
pub struct IndexableBattle {
    pub normalized: NormalizedBattleReport,
    pub arena_id: ArenaId,
    /// The mode's numeric id, when the table recognises it. `None` for one it
    /// does not, which the re-index hint counts.
    pub game_mode_id: Option<i32>,
    pub version_build: Option<u32>,
    /// Whether the mapping the results were read through belongs to this build.
    /// Results read through one that does not are never stored: the keys they are
    /// read by move between builds, so the figures would be wrong rather than
    /// missing.
    pub constants_fit: wows_toolkit_viewmodel::index_rows::ConstantsFit,
    /// The ship the recording player was in.
    pub self_ship_id: Option<GameParamId>,
    /// Whether the server results are still to come, which is ordinary for a
    /// replay of a battle that has only just ended.
    pub results_pending: bool,
}

/// Where the fire-section cache lives for `build`.
///
/// Persisted so a build is resolved once. `None` when there is no storage
/// directory, in which case resolution still runs and simply is not persisted.
fn fire_section_cache_dir(build: u32) -> Option<std::path::PathBuf> {
    wows_toolkit_config::storage_dir().map(|dir| dir.join("game_data").join("fire_sections").join(build.to_string()))
}

/// Pretty-prints `raw` as JSON when it parses, falling back to the original
/// string unchanged otherwise. Used for the debug-mode raw viewers; never
/// panics on a malformed payload.
fn pretty_json_or_raw(raw: &str) -> String {
    serde_json::from_str::<Value>(raw)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| raw.to_string())
}

/// Reads and parses one replay file into a presentation-ready
/// [`ReplayReportModel`], resolving `game_data` to the build the replay was
/// actually recorded on (never a "latest installed" guess; see the module
/// doc). Synchronous and CPU-bound; callers run it off the UI thread.
///
/// `personal_rating` is the expected-values table the per-row PR column is
/// computed against; absent until it has been downloaded, in which case the
/// column stays empty until [`ReplayReportModel::populate_personal_ratings`]
/// is applied later, once the table has been fetched.
pub fn parse_replay(
    path: &Path,
    game_data: &GameDataCache,
    personal_rating: Option<&PersonalRatingData>,
) -> Result<ParsedReplay, ReplayLoadError> {
    parse_replay_with_alts(path, &[], game_data, personal_rating)
}

/// The same, reading other recordings of the same battle alongside it.
///
/// One replay records one player's view: what their team saw, when they saw it.
/// Another player's recording of the same battle saw different things, and a
/// battle read through both has no fog between them -- enemy positions, builds,
/// torpedoes and consumables the primary never saw. What merges them is
/// `wows_battle_world::merged::MergedReplays`.
///
/// `alts` that do not belong to this battle are refused before anything is read
/// (see [`alt_belongs`]).
///
/// A panic in the decoders ends this parse with [`ReplayLoadError::Panicked`] rather than
/// unwinding into the caller, whose worker would otherwise take the session down with it.
pub fn parse_replay_with_alts(
    path: &Path,
    alts: &[PathBuf],
    game_data: &GameDataCache,
    personal_rating: Option<&PersonalRatingData>,
) -> Result<ParsedReplay, ReplayLoadError> {
    #[cfg(any(test, feature = "test-support"))]
    crate::parse_count::note(path);

    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        #[cfg(any(test, feature = "test-support"))]
        crate::simulated_panic::panic_if_asked(path);
        read_replay_with_alts(path, alts, game_data, personal_rating)
    }));

    read.unwrap_or_else(|payload| {
        let report = PanicReport::caught(payload.as_ref());
        tracing::error!(path = %path.display(), %report, "the replay parse panicked");
        Err(ReplayLoadError::Panicked { report })
    })
}

fn read_replay_with_alts(
    path: &Path,
    alts: &[PathBuf],
    game_data: &GameDataCache,
    personal_rating: Option<&PersonalRatingData>,
) -> Result<ParsedReplay, ReplayLoadError> {
    let replay_file = ReplayFile::from_file(path).map_err(|report| {
        let is_io = matches!(report.current_context(), ParseError::Io(_));
        let message = format!("{report:?}");
        if is_io { ReplayLoadError::Io(message) } else { ReplayLoadError::Parse(message) }
    })?;
    let meta = &replay_file.meta;

    let version = Version::try_from_client_exe(&meta.clientVersionFromExe).ok_or(ReplayLoadError::VersionParse)?;
    let build = version.build_number().ok_or(ReplayLoadError::VersionParse)?;
    let loaded = game_data.get_or_load_build_for(build, Some(&version))?;

    let (constants_json, constants_fit) = resolve_constants(build, &version, game_data);
    let constants = merge_decode_constants(&loaded, &constants_json, version);

    // Whether the stream was read to its end, which is what tells a battle with
    // no results from one whose tail was never reached.
    let (report, read_whole) = if alts.is_empty() {
        let mut world = BattleWorld::new(meta, loaded.provider.as_ref(), Some(&constants));
        world.set_shot_tracking(ShotTracking::Untracked);

        let mut parser = Parser::with_version(loaded.provider.entity_specs(), version);
        let mut remaining = replay_file.packet_data();
        while !remaining.is_empty() {
            match parser.parse_packet(&mut remaining) {
                Ok(packet) => world.process(&packet),
                Err(_) => break,
            }
        }
        let read_whole = remaining.is_empty();
        world.finish();
        (world.into_report(), read_whole)
    } else {
        merged_report(&replay_file, alts, &loaded, &constants, version)?
    };
    let raw_results_json = report.battle_results().map(pretty_json_or_raw);
    // The debug menu's "Battle Results: Mapped JSON": the same
    // resolution the normalized report reads its per-player figures through.
    let mapped_results_json = report
        .battle_results()
        .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
        .map(|raw| wows_replay_insights::battle_report::resolve_battle_results(raw, &constants_json))
        .and_then(|resolved| serde_json::to_string_pretty(&resolved).ok());
    let mut normalized =
        NormalizedBattleReport::from_battle_report(&report, meta, loaded.provider.as_ref(), &constants_json);
    // The economics are read through the constants' private-results indices,
    // which move between builds, so another build's mapping misreads them.
    if constants_fit == wows_toolkit_viewmodel::index_rows::ConstantsFit::Mismatched {
        normalized.economics = None;
    }
    // Rated before anything reads it, so the table, the badge and the export
    // all carry the same numbers.
    if let Some(table) = personal_rating {
        normalized.populate_personal_ratings(table);
        // An unloaded table rates nobody, and its revision would mark the rows rated.
        if table.is_loaded() {
            normalized.populate_match_contribution(table);
        }
    }
    let model = ReplayReportModel::from_normalized(
        &normalized,
        meta,
        loaded.provider.as_ref(),
        &constants_json,
        report.game_chat(),
        report.players(),
    );
    // Reading the build's assets.bin is the expensive half, which is why the
    // result is cached per build on disk. A build that ships none simply has
    // no fire chance rather than failing the parse.
    let cache_dir = fire_section_cache_dir(build);
    let fire_chance = wows_replay_insights::fire_chance::sections::compute_fire_chance(
        &report,
        loaded.provider.as_ref(),
        loaded.vfs(),
        build,
        cache_dir.as_deref(),
    )
    .map(|analysis| FireChance::named(analysis, loaded.provider.as_ref(), &version));

    // What sharing needs, taken here because this is the one place the whole
    // report exists: the payloads are per player, and the report is dropped
    // below.
    let shareable = Shareable {
        game_type: meta.gameType.clone().unwrap_or_default(),
        version,
        self_confirmed_non_test: crate::shareable::self_is_not_a_test_ship(&report),
        // The end-of-battle results being in the stream is what says the file is
        // the whole battle. A parse that stopped early is not evidence of
        // absence, and the loop above stops on the first packet it cannot read.
        results: if report.battle_results().is_some() {
            wows_toolkit_viewmodel::upload::ResultsScan::Present
        } else if read_whole {
            wows_toolkit_viewmodel::upload::ResultsScan::Absent
        } else {
            wows_toolkit_viewmodel::upload::ResultsScan::Truncated
        },
        builds: report
            .players()
            .iter()
            .filter(|player| !player.is_bot())
            .filter_map(|player| {
                let realm = player.initial_state().realm().filter(|realm| !realm.trim().is_empty())?;
                wows_toolkit_viewmodel::upload::build_tracker::BuildTrackerPayload::build_from(
                    player,
                    realm.to_owned(),
                    report.version(),
                    meta.gameType.clone().unwrap_or_default(),
                    loaded.provider.as_ref(),
                )
            })
            .collect(),
    };

    let export = ExportedMatch::new(&normalized, report.players(), report.game_chat(), true);
    let raw_metadata_json = pretty_json_or_raw(&replay_file.raw_meta);
    // Built here because this is where the build that named the achievements
    // is open; the row itself is only written when the reader asks for it.
    let export_stem = wows_toolkit_viewmodel::replay_export::exported_file_stem(meta, loaded.provider.as_ref());
    let session_stat = PerGameStat::from_report(&normalized, &meta.dateTime, &|name| {
        <GameMetadataProvider as GameParamProvider>::game_param_by_name(loaded.provider.as_ref(), name)
            .map(|param| param.id())
    });

    let indexable = IndexableBattle {
        arena_id: report.arena_id(),
        game_mode_id: report.game_mode_id().known().map(|mode| mode.id()),
        version_build: version.build_number(),
        constants_fit,
        self_ship_id: normalized.players.iter().find(|player| player.is_self).map(|player| player.ship_id),
        // The results are pending when the packet stream carries none, which
        // is what a replay of a battle that just ended looks like.
        results_pending: report.battle_results().is_none(),
        normalized,
    };

    Ok(ParsedReplay {
        model,
        indexable,
        session_stat,
        export_stem,
        shareable,
        export,
        game_data: loaded,
        perspectives: if alts.is_empty() { Perspectives::Own } else { Perspectives::Merged },
        raw_metadata_json,
        raw_results_json,
        mapped_results_json,
        fire_chance,
    })
}

/// Reads a recording and says whether it belongs to the battle `primary` was read
/// from, without parsing either in full.
///
/// The header carries the version, and one scan of the stream carries the battle
/// it belongs to; a recording that fails either is refused before it can reach a
/// merge, where it would cost a whole re-read to find out. Synchronous; callers
/// run it off the UI thread.
pub fn check_alt(primary: &Path, alt: &Path, game_data: &GameDataCache) -> Result<(), ReplayLoadError> {
    // The message reaches a toast, so it is the error's own sentence rather
    // than the rootcause dump the panel's failed state prints.
    let read = |path: &Path| {
        ReplayFile::from_file(path).map_err(|report| ReplayLoadError::Parse(report.current_context().to_string()))
    };
    let primary_file = read(primary)?;
    let alt_file = read(alt)?;

    let version =
        Version::try_from_client_exe(&primary_file.meta.clientVersionFromExe).ok_or(ReplayLoadError::VersionParse)?;
    let build = version.build_number().ok_or(ReplayLoadError::VersionParse)?;
    let loaded = game_data.get_or_load_build_for(build, Some(&version))?;
    let specs = loaded.provider.entity_specs();

    let arena_of = |file: &ReplayFile| wows_replays::analyzer::arena_scan::scan_arena_id(specs, version, file);
    alt_belongs(
        &primary_file.meta.clientVersionFromExe,
        &alt_file.meta.clientVersionFromExe,
        arena_of(&primary_file),
        arena_of(&alt_file),
    )
    .map_err(ReplayLoadError::AltRefused)
}

#[cfg(test)]
mod alt_perspective_tests {
    use wows_replays::types::ArenaId;

    use super::alt_belongs;
    use crate::error::AltRefusal;

    /// Another recording of the same battle on the same version is taken; the
    /// three ways it can fail to be that are each refused with their own reason.
    #[test]
    fn only_another_recording_of_the_same_battle_is_taken() {
        let battle = ArenaId::new(4_242);
        assert_eq!(alt_belongs("12,3,0,0", "12,3,0,0", Some(battle), Some(battle)), Ok(()));

        assert_eq!(
            alt_belongs("12,3,0,0", "12,4,0,0", Some(battle), Some(battle)),
            Err(AltRefusal::Version { primary: "12,3,0,0".to_owned(), alt: "12,4,0,0".to_owned() }),
            "a recording from another version reads as different packets entirely"
        );

        let other = ArenaId::new(7);
        assert_eq!(
            alt_belongs("12,3,0,0", "12,3,0,0", Some(battle), Some(other)),
            Err(AltRefusal::OtherBattle { primary: battle, alt: other })
        );

        assert_eq!(
            alt_belongs("12,3,0,0", "12,3,0,0", Some(battle), None),
            Err(AltRefusal::NoArenaId),
            "a recording whose battle cannot be read is not evidence either way"
        );
    }

    /// A primary whose own battle could not be read still takes a recording that
    /// names one: the merge itself is what would fail, and it says so.
    #[test]
    fn a_primary_with_no_battle_of_its_own_is_not_the_refusal() {
        assert_eq!(alt_belongs("12,3,0,0", "12,3,0,0", None, Some(ArenaId::new(1))), Ok(()));
    }
}

#[cfg(test)]
mod session_stat_tests {
    use crate::test_support::fixture_normalized_battle_report;
    use wows_replay_insights::battle_report::AchievementResult;
    use wows_replay_insights::battle_report::CreditEarnings;
    use wows_replay_insights::battle_report::Economics;
    use wows_replay_insights::battle_report::ExperienceEarnings;
    use wows_replay_insights::battle_report::NetCredits;
    use wows_replay_insights::battle_report::OperatingCosts;
    use wows_replay_insights::battle_report::PremiumAccount;
    use wows_replays::analyzer::battle_controller::BattleResult;
    use wows_replays::types::GameParamId;
    use wows_toolkit_viewmodel::stats::PerGameStat;
    use wowsunpack::game_params::types::Credits;
    use wowsunpack::game_params::types::Doubloons;
    use wowsunpack::game_params::types::Experience;

    /// The game writes `DD.MM.YYYY HH:MM:SS`, which the stored row carries
    /// verbatim so rows dedupe on the same string.
    const GAME_TIME: &str = "28.12.2023 00:52:26";

    fn named(_name: &str) -> Option<GameParamId> {
        Some(GameParamId::from(4242u32))
    }

    fn unnamed(_name: &str) -> Option<GameParamId> {
        None
    }

    /// The row is read off the recording player, not off whoever is first in
    /// the roster.
    #[test]
    fn the_row_carries_the_recording_players_own_figures() {
        let report = fixture_normalized_battle_report();
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert_eq!(stat.damage, 50_000);
        assert_eq!(stat.spotting_damage, 8_000);
        assert_eq!(stat.frags, 1);
        assert_eq!(stat.base_xp, 1_500);
        assert_eq!(stat.raw_xp, 1_200);
    }

    /// The figures beyond the core columns come off the same player, and a figure the results
    /// lack is absent rather than zero.
    #[test]
    fn the_row_carries_the_recording_players_battle_details() {
        let report = fixture_normalized_battle_report();
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        insta::assert_debug_snapshot!(stat.details, @r"
        BattleDetails {
            potential_damage: Some(
                20000,
            ),
            received_damage: Some(
                4000,
            ),
            hits: Some(
                12,
            ),
            fires: Some(
                1,
            ),
            floods: Some(
                0,
            ),
            citadels: Some(
                1,
            ),
            crits: Some(
                0,
            ),
            distance: Some(
                Km(
                    12.5,
                ),
            ),
            capture_points: None,
            planes_killed: None,
            anti_air_damage: None,
            time_lived: None,
            survived: Some(
                true,
            ),
            torpedoes_spotted: Some(
                0,
            ),
            heals: None,
            free_xp: None,
            gross_credits: None,
            net_credits: None,
        }
        ");
    }

    /// A battle that paid 94,000 credits and cost 105,000 to run.
    fn economics() -> Economics {
        Economics {
            premium: PremiumAccount::None,
            credits: Some(CreditEarnings {
                base: Credits::new(60_000),
                battle: Credits::new(60_000),
                bonuses: Credits::new(35_000),
                compensation: Credits::new(0),
                penalty: Credits::new(1_000),
                gross: Credits::new(94_000),
                costs: OperatingCosts {
                    service: Credits::new(90_000),
                    resupply: Credits::new(15_000),
                    camouflage: Credits::new(0),
                    signals: Credits::new(0),
                    economic_bonuses: Credits::new(0),
                    doubloons: Doubloons::new(0),
                },
            }),
            experience: Some(ExperienceEarnings {
                base: Experience::new(1_200),
                ship: Experience::new(1_800),
                free: Some(Experience::new(90)),
                commander: Some(Experience::new(1_800)),
            }),
        }
    }

    /// The recording player's free experience, credits earned and net credits are kept, a loss
    /// as a negative net.
    #[test]
    fn the_row_carries_the_recording_players_earnings() {
        let mut report = fixture_normalized_battle_report();
        report.economics = Some(economics());
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert_eq!(stat.details.free_xp, Some(Experience::new(90)));
        assert_eq!(stat.details.gross_credits, Some(Credits::new(94_000)));
        assert_eq!(stat.details.net_credits, Some(NetCredits::new(-11_000)));
    }

    /// A battle type that pays no credits records none, and keeps the experience it paid.
    #[test]
    fn a_battle_that_pays_no_credits_records_none() {
        let mut report = fixture_normalized_battle_report();
        report.economics = Some(Economics { credits: None, ..economics() });
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert_eq!(stat.details.gross_credits, None);
        assert_eq!(stat.details.net_credits, None);
        assert_eq!(stat.details.free_xp, Some(Experience::new(90)));
    }

    /// The date is rewritten so a string sort is a chronological one; the
    /// stored `game_time` is left as the game wrote it.
    #[test]
    fn the_sort_key_reorders_the_date_and_the_game_time_does_not() {
        let report = fixture_normalized_battle_report();
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert_eq!(stat.game_time, GAME_TIME);
        assert_eq!(stat.sort_key, "2023-12-28 00:52:26");
    }

    /// A battle whose result never resolved is none of won, lost or drawn,
    /// rather than counting as a loss.
    #[test]
    fn an_unresolved_result_is_not_recorded_as_any_outcome() {
        let report = fixture_normalized_battle_report();
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert!(!stat.is_win && !stat.is_loss && !stat.is_draw);
    }

    #[test]
    fn a_win_is_recorded_as_one() {
        let mut report = fixture_normalized_battle_report();
        report.metadata.battle_result = Some(BattleResult::Win(0));
        let stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("the report names a self player");

        assert!(stat.is_win);
        assert!(!stat.is_loss);
    }

    /// An achievement the build cannot name is left out: stored under a
    /// stand-in id, every unnamed achievement would aggregate as one.
    #[test]
    fn an_achievement_the_build_cannot_name_is_left_out() {
        let mut report = fixture_normalized_battle_report();
        let earned = AchievementResult {
            name: "PCH001_Achievement".to_string(),
            display_name: "First Blood".to_string(),
            description: String::new(),
            icon_key: "first_blood".to_string(),
            count: 1,
        };
        report.players[0].achievements = vec![earned];

        let named_stat = PerGameStat::from_report(&report, GAME_TIME, &named).expect("a self player");
        assert_eq!(named_stat.achievements.len(), 1);

        let unnamed_stat = PerGameStat::from_report(&report, GAME_TIME, &unnamed).expect("a self player");
        assert!(unnamed_stat.achievements.is_empty());
    }

    /// A replay nobody was recording has no game to record.
    #[test]
    fn a_report_with_no_recording_player_records_nothing() {
        let mut report = fixture_normalized_battle_report();
        report.players.clear();
        assert!(PerGameStat::from_report(&report, GAME_TIME, &named).is_none());
    }
}

#[cfg(test)]
mod tests {
    fn loaded(build: u32) -> std::sync::Arc<super::LoadedGameData> {
        let provider = wowsunpack::game_params::provider::GameMetadataProvider::from_params_no_specs(Vec::new())
            .expect("an empty provider builds");
        let vfs: wowsunpack::vfs::VfsPath = wowsunpack::vfs::MemoryFS::new().into();
        std::sync::Arc::new(super::LoadedGameData::for_test(provider, vfs, build))
    }

    /// A constrained session holds the newest build alone, and a purge leaves only the newest
    /// of a cache that holds more.
    #[test]
    fn constrained_memory_holds_only_the_newest_build() {
        use wows_toolkit_services::memory::MemoryMode;

        let cache = super::GameDataCache::without_install();
        for build in [900, 100, 200] {
            cache.slots().hold(loaded(build));
        }
        cache.slots().release_beyond(super::resident_builds(MemoryMode::Normal));
        assert!(cache.loaded_build(200).is_some(), "a normal session holds the latest asked for too");

        cache.slots().release_beyond(super::resident_builds(MemoryMode::Constrained));
        assert!(cache.loaded_build(200).is_none());
        assert!(cache.loaded_build(900).is_some());

        cache.slots().hold(loaded(300));
        cache.release_all_but_newest();
        assert!(cache.loaded_build(300).is_none());
        assert!(cache.loaded_build(900).is_some());
    }

    /// A per-build cache file is recognised by its name, and nothing else in the
    /// storage directory is: the settings database lives there too.
    #[test]
    fn only_a_per_build_cache_is_named_as_one() {
        assert_eq!(super::stale_cache_build("game_params_12345.bin"), Some(12345));
        assert_eq!(super::stale_cache_build("constants_12345.json"), Some(12345));
        assert_eq!(super::stale_cache_build("game_params_12345.bin.partial"), Some(12345));
        assert_eq!(super::stale_cache_build("constants_12345.json.partial"), None);
        assert_eq!(super::stale_cache_build("wows_toolkit.db"), None);
        assert_eq!(super::stale_cache_build("game_params.bin"), None, "the unkeyed one is handled on its own");
        assert_eq!(super::stale_cache_build("game_params_notabuild.bin"), None);
    }

    /// A cache directory chosen while the game data is in use reaches every
    /// holder of the cache, without loading it again.
    #[test]
    fn a_cache_directory_chosen_later_reaches_every_clone() {
        const BUILD: u32 = 987_654_321;

        let dir = tempfile::tempdir().expect("a temp directory");
        let dump = wows_data_mgr::dump::dump_dir(dir.path(), "14.1.0", BUILD);
        std::fs::create_dir_all(&dump).expect("the dump directory is made");
        std::fs::write(dump.join("metadata.toml"), "").expect("the metadata is written");

        let cache = super::GameDataCache::without_install();
        let held = cache.clone();
        assert_eq!(held.dump_dir_for(BUILD, None), None);

        cache.set_cache_dir(dir.path().to_str().expect("the temp path is UTF-8"));
        assert_eq!(held.dump_dir_for(BUILD, None), Some(dump));
    }

    /// A build the install no longer has is answered from the game-data cache:
    /// by its own number where the cache holds it, by another dump of the same
    /// version otherwise (build numbers are per server), and by a pre-index
    /// dump's directory name failing both.
    #[test]
    fn a_dump_answers_for_a_build_that_is_not_installed() {
        let base = tempfile::tempdir().expect("a temp directory");
        let base = base.path();

        for dir in ["0.10.5_100", "0.10.5_101", "0.9.0_99"] {
            std::fs::create_dir_all(base.join(dir)).expect("the dump directory is created");
            std::fs::write(base.join(dir).join("metadata.toml"), "").expect("the dump is marked");
        }
        std::fs::write(
            base.join("builds.toml"),
            r#"
[[builds]]
version = "0.10.5"
build = 100
dir = "0.10.5_100"
dumped_at = "2026-01-01T00:00:00Z"

[[builds]]
version = "0.10.5"
build = 101
dir = "0.10.5_101"
dumped_at = "2026-01-01T00:00:00Z"
"#,
        )
        .expect("the index is written");

        assert_eq!(super::dump_for_build(base, 100, None), Some(base.join("0.10.5_100")), "exact by build number");
        assert_eq!(
            super::dump_for_build(base, 102, Some("0.10.5")),
            Some(base.join("0.10.5_101")),
            "the nearest build of the version the replay names"
        );
        assert_eq!(super::dump_for_build(base, 102, None), None, "and nothing without a version to fall back on");
        assert_eq!(
            super::dump_for_build(base, 99, None),
            Some(base.join("0.9.0_99")),
            "a dump the index does not list is found by its directory name"
        );
    }

    use super::*;

    /// Parses a real replay against a real game install. Needs local game
    /// data + a replay recorded on an installed build, which cannot be
    /// cheaply fabricated (see `model.rs`'s equivalent ignored test). Exercises
    /// the exact `GameDataCache` path the app's parse uses in production: the
    /// build is resolved from the replay's own `clientVersionFromExe`, not
    /// supplied by the test, so this also proves the per-build resolution
    /// works against a real install. Run with:
    ///
    /// ```text
    /// bin/buck2 test //crates/wows-toolkit-replay-data:wows_toolkit_replay_data_test -- \
    ///   --env WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR="E:\WoWs\World_of_Warships" \
    ///   --env WOWS_REPLAY_INSPECTOR_LOAD_TEST_REPLAY="E:\WoWs\World_of_Warships\replays\some.wowsreplay" \
    ///   --test-arg=--ignored --test-arg=--nocapture \
    ///   --test-arg=parse_replay_against_a_real_current_version_install_produces_a_sane_model
    /// ```
    #[test]
    #[ignore = "needs a local game install + a replay recorded on an installed build; see the doc comment for the run command"]
    fn parse_replay_against_a_real_current_version_install_produces_a_sane_model() {
        let wows_dir = std::env::var("WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR")
            .expect("set WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR to a WoWs install directory");
        let replay_path = std::env::var("WOWS_REPLAY_INSPECTOR_LOAD_TEST_REPLAY")
            .expect("set WOWS_REPLAY_INSPECTOR_LOAD_TEST_REPLAY to a .wowsreplay path recorded on an installed build");

        let game_data = GameDataCache::new(PathBuf::from(&wows_dir));

        // The real cached expected-values table when there is one, so this
        // also exercises the rating path end to end against real data.
        let personal_rating = wows_toolkit_viewmodel::personal_rating::load_cached().ok();
        let parsed = parse_replay(Path::new(&replay_path), &game_data, personal_rating.as_ref())
            .expect("failed to parse the replay");
        let model = &parsed.model;

        assert!(!model.rows.is_empty(), "expected at least one player row");
        let self_row = model.rows.iter().find(|r| r.is_self).expect("expected a self player row");
        println!(
            "parsed {} rows; self player {:?} observed_damage={}; {} chat messages",
            model.rows.len(),
            self_row.display_name,
            self_row.observed_damage,
            model.chat.len()
        );
        let any_nonzero_damage =
            model.rows.iter().any(|r| r.observed_damage > 0 || r.actual_damage.is_some_and(|d| d > 0));
        assert!(any_nonzero_damage, "expected at least one row with nonzero damage");

        if parsed.raw_results_json.is_some() {
            assert!(
                model.rows.iter().any(|row| row.actual_damage.is_some()),
                "battle results should map damage onto at least one row"
            );
        }

        // The expected-values table does not cover event and test ships.
        // Exercise ratings only when this replay has a ship the table can rate.
        if let Some(personal_rating) = &personal_rating {
            let rateable = model
                .rows
                .iter()
                .filter(|row| {
                    row.actual_damage.is_some()
                        && row
                            .ship_id
                            .and_then(|ship_id| personal_rating.get_ship_expected(ship_id))
                            .is_some_and(|expected| expected.average_damage_dealt != 0.0)
                })
                .count();
            let rated = model.rows.iter().filter(|row| row.personal_rating.is_some()).count();
            println!("{rated} of {rateable} rateable rows carry a personal rating");
            if parsed.raw_results_json.is_some() && rateable > 0 {
                assert!(rated > 0, "a rateable replay with results should rate at least one row");
            }
        }
    }

    /// Parses a replay whose ships send model `effects`, such as
    /// `20261112_193510_PXSC999-Siegfried-1510_e15_Bermuda_Triangle_2.wowsreplay`
    /// (15.10, build 13533378), which ended the parse with a panic. Run with:
    ///
    /// ```text
    /// WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR="E:\WoWs\World_of_Warships" \
    /// WOWS_REPLAY_INSPECTOR_EFFECTS_REPLAY="C:\Downloads\20261112_193510_PXSC999-Siegfried-1510_e15_Bermuda_Triangle_2.wowsreplay" \
    /// cargo test -p wows-toolkit-replay-data -- --ignored a_replay_with_model_effects_parses
    /// ```
    #[test]
    #[ignore = "needs a local game install and a replay with model effects; see the doc comment for the run command"]
    fn a_replay_with_model_effects_parses() {
        let wows_dir = std::env::var("WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR")
            .expect("set WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR to a WoWs install directory");
        let replay_path = std::env::var("WOWS_REPLAY_INSPECTOR_EFFECTS_REPLAY")
            .expect("set WOWS_REPLAY_INSPECTOR_EFFECTS_REPLAY to a replay whose ships send model effects");

        let game_data = GameDataCache::new(PathBuf::from(&wows_dir));
        let parsed = parse_replay(Path::new(&replay_path), &game_data, None).expect("the replay parses");

        assert!(!parsed.model.rows.is_empty(), "the replay lists its players");
    }

    /// Loads a real install's decoded parameters and writes them out in the
    /// minimal format, which is what the Unpacker's dump menu does. Needs a
    /// local game install. Run with:
    ///
    /// ```text
    /// WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR="E:\WoWs\World_of_Warships" \
    /// cargo test -p wows-toolkit-replay-data -- --ignored --nocapture the_minimal_parameter_dump_writes_a_real_installs_parameters
    /// ```
    #[test]
    #[ignore = "needs a local game install; see the doc comment for the run command"]
    fn the_minimal_parameter_dump_writes_a_real_installs_parameters() {
        use wows_toolkit_viewmodel::unpacker::game_params;

        let wows_dir = std::env::var("WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR")
            .expect("set WOWS_REPLAY_INSPECTOR_LOAD_TEST_DIR to a WoWs install directory");
        let dir = PathBuf::from(&wows_dir);
        let build = wowsunpack::game_data::list_available_builds(&dir)
            .expect("the install lists its builds")
            .into_iter()
            .max()
            .expect("the install has at least one build");
        let vfs = wowsunpack::game_data::build_game_vfs_for_build(&dir, build, AssetsBin::Omit)
            .expect("the build's VFS opens");

        let params = load_game_params(&vfs, build).expect("the build's parameters load");
        assert!(!params.is_empty(), "a real install decodes to at least one parameter");

        let out = std::env::temp_dir().join(format!("wt-replay-data-minparams-{}.json", std::process::id()));
        game_params::write_value(&params, &out, game_params::GameParamsFormat::MinimalJson)
            .expect("the minimal dump writes");

        let written = std::fs::metadata(&out).expect("the dump exists").len();
        println!("wrote {} parameters as {written} bytes of minimal JSON", params.len());
        assert!(written > 0, "the dump is not empty");
        let _ = std::fs::remove_file(&out);
    }

    /// A directory under the OS temp dir with an empty `bin/` subfolder, so
    /// `list_available_builds` succeeds (no builds installed) instead of
    /// failing outright on a missing `bin/` dir. Removed on drop.
    struct EmptyGameDir(PathBuf);

    impl EmptyGameDir {
        fn new(unique: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("wt-replay-data-load-test-{unique}"));
            std::fs::create_dir_all(dir.join("bin")).expect("failed to create empty test bin/ dir");
            Self(dir)
        }
    }

    impl Drop for EmptyGameDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Fix under test: a panic that occurs while some other caller briefly
    /// holds `GameDataCache`'s map-level lock must not turn every later
    /// `get_or_load_build` call into a hard panic. Before the per-build
    /// `OnceLock` restructuring, this cache used a single `Mutex` held across
    /// the whole (expensive) load, and looked it up with
    /// `.expect("game data cache mutex poisoned")`; poisoning it here would
    /// have made this test's second call panic too.
    #[test]
    fn get_or_load_build_survives_a_poisoned_map_lock() {
        let game_dir = EmptyGameDir::new("poison");
        let cache = GameDataCache::new(game_dir.0.clone());

        let loaded = Arc::clone(&cache.loaded);
        let poisoned = std::thread::spawn(move || {
            let _guard = loaded.lock().unwrap();
            panic!("deliberately poisoning the cache lock for the test");
        })
        .join();
        assert!(poisoned.is_err(), "the spawned thread was expected to panic");

        match cache.get_or_load_build(1) {
            Err(ReplayLoadError::UnsupportedVersion { build: 1, .. }) => {}
            Err(other) => panic!("expected UnsupportedVersion despite the poisoned lock, got: {other}"),
            Ok(_) => panic!("expected UnsupportedVersion despite the poisoned lock, got Ok"),
        }
    }

    /// Fix under test: a failed build load is not cached forever -- the next
    /// call for the same (still-uninstalled) build retries rather than
    /// short-circuiting on a stale cached error.
    #[test]
    fn get_or_load_build_retries_after_a_failed_load() {
        let game_dir = EmptyGameDir::new("retry");
        let cache = GameDataCache::new(game_dir.0.clone());

        assert!(matches!(cache.get_or_load_build(7), Err(ReplayLoadError::UnsupportedVersion { build: 7, .. })));
        assert!(matches!(cache.get_or_load_build(7), Err(ReplayLoadError::UnsupportedVersion { build: 7, .. })));
        assert!(cache.loaded.lock().unwrap().is_empty(), "a failed build's slot should not linger in the cache");
    }

    /// Every replay opened on the installed build asks for a dump, many at
    /// once while a replay list loads. Only one may write it.
    #[test]
    fn concurrent_auto_dump_requests_start_one_dump() {
        let dump_dir = std::env::temp_dir().join("wt-replay-data-load-test-auto-dump-claim");
        let barrier = std::sync::Barrier::new(16);
        let claimed = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..16)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        claim_auto_dump(&dump_dir)
                    })
                })
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().expect("a claiming thread panicked"))
                .filter(|won| *won)
                .count()
        });
        assert_eq!(claimed, 1);
    }

    /// A decoder fault ends the parse with an error naming it, on the caller's thread, rather
    /// than unwinding into the caller.
    #[test]
    fn a_panicking_parse_is_a_load_error() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let path = dir.path().join("faulting.wowsreplay");
        crate::simulated_panic::panic_on_parse(&path);
        let game_data = GameDataCache::new(dir.path().to_path_buf());

        let read = parse_replay(&path, &game_data, None);

        let Err(ReplayLoadError::Panicked { report }) = read else {
            panic!("the parse is a panicked load error: {:?}", read.map(|_| ()));
        };
        assert!(report.to_string().starts_with("a simulated decoder fault in"), "the report names the panic: {report}");
    }

    #[test]
    fn panic_message_reads_str_and_string_payloads_and_falls_back_otherwise() {
        let str_payload: Box<dyn std::any::Any + Send> = Box::new("boom");
        assert_eq!(panic_message(&str_payload), "boom");

        let string_payload: Box<dyn std::any::Any + Send> = Box::new(String::from("also boom"));
        assert_eq!(panic_message(&string_payload), "also boom");

        let other_payload: Box<dyn std::any::Any + Send> = Box::new(42_i32);
        assert_eq!(panic_message(&other_payload), "unknown panic");
    }
}
