//! Typed query API for the replay index. Populated in later tasks.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;

use jiff::Timestamp;
use sqlx::AssertSqlSafe;
use sqlx::QueryBuilder;
use sqlx::Row;
use sqlx::Sqlite;
use sqlx::SqlitePool;
use wows_core::game_types::AccountId;
use wows_core::game_types::ArenaId;
use wows_core::game_types::GameParamId;
use wows_core::game_types::MatchContributionVersion;
use wows_core::rating_scope::RatingScope;

use super::query_ast::MatchExpr;
use super::query_sql::CompileCtx;
use super::query_sql::push_match_expr;
use super::root_spelling;
use super::rows::ClanCorrection;
use super::rows::Credits;
use super::rows::DivisionMate;
use super::rows::DivisionMateEncounter;
use super::rows::Experience;
use super::rows::IndexError;
use super::rows::IndexSource;
use super::rows::IndexWriteMode;
use super::rows::IndexedVehicleRow;
use super::rows::MatchFilter;
use super::rows::MatchHit;
use super::rows::MatchOutcome;
use super::rows::NamedPlayer;
use super::rows::NetCredits;
use super::rows::ObjectiveMatch;
use super::rows::PlayerEncounter;
use super::rows::PlayerFacet;
use super::rows::PrGap;
use super::rows::PrInputs;
use super::rows::PrRepair;
use super::rows::PrTarget;
use super::rows::RecordCredits;
use super::rows::RecordExperience;
use super::rows::RecordId;
use super::rows::ReplayRecord;
use super::rows::ResultsWrite;
use super::rows::RowSummary;
use super::rows::ShipFacet;
use super::rows::SourceId;
use super::rows::SourceKind;
use super::rows::TwitchChatter;
use super::rows::TwitchDetection;
use super::rows::TwitchHistory;
use super::rows::TwitchLogin;
use super::rows::TwitchSightings;
use super::rows::VehicleRelation;
use super::rows::stored_rating_scope;

/// Indexer revision stamped on every replay row a build of the toolkit writes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct IndexRevision(i64);

const REPLAY_INDEX_REVISION: IndexRevision = IndexRevision(4);

/// Client builds a reparse rule applies to, compared with the replay's
/// `version_build`.
enum ReparseBuilds {
    All,
    /// This build and every later one.
    From(u32),
}

impl ReparseBuilds {
    fn contains(&self, build: Option<u32>) -> bool {
        match *self {
            Self::All => true,
            Self::From(first) => build.is_some_and(|build| build >= first),
        }
    }
}

/// Rows of `builds` written by an indexer older than `fixed_in` are parsed again.
struct ReparseRule {
    builds: ReparseBuilds,
    fixed_in: IndexRevision,
}

/// When a parser fix changes what replays of some builds index to, raise
/// [`REPLAY_INDEX_REVISION`] and add a rule naming those builds and the new
/// revision. Rows outside every rule stay current at the revision they have.
const REPARSE_RULES: &[ReparseRule] = &[
    // Rows written before revisions were recorded.
    ReparseRule { builds: ReparseBuilds::All, fixed_in: IndexRevision(1) },
    // 15.10 changed the ship config's modernization layout. The bound is one past
    // the newest known 15.9 build (13357625), so every 15.10 build is covered.
    ReparseRule { builds: ReparseBuilds::From(13_357_626), fixed_in: IndexRevision(2) },
    // The recording player's credits and experience joined the record.
    ReparseRule { builds: ReparseBuilds::All, fixed_in: IndexRevision(3) },
    // Planes shot down and anti-air damage joined the roster rows.
    ReparseRule { builds: ReparseBuilds::All, fixed_in: IndexRevision(4) },
];

fn needs_reparse(written_by: IndexRevision, build: Option<u32>) -> bool {
    REPARSE_RULES.iter().any(|rule| written_by < rule.fixed_in && rule.builds.contains(build))
}

/// A replay row with what decides whether it must be parsed again.
struct RecordRevision {
    path: String,
    written_by: IndexRevision,
    build: Option<u32>,
    /// A roster row of the arena carries no MC from the formula the caller rates with.
    mc_stale: bool,
}

impl RecordRevision {
    fn is_stale(&self) -> bool {
        self.mc_stale || needs_reparse(self.written_by, self.build)
    }
}

/// `rateable_mc` is the MC formula revision the caller's indexing pass computes,
/// or `None` when it has no expected values to rate with. Under `None` MC never
/// makes a row stale, since a reparse could not fill it.
///
/// Bot rows (`account_id = 0`) from older indexers are skipped: no parse
/// rewrites them, so they would keep the record stale forever.
async fn record_revisions(
    pool: &SqlitePool,
    source: SourceId,
    rateable_mc: Option<MatchContributionVersion>,
) -> Result<Vec<RecordRevision>, IndexError> {
    let rows = sqlx::query(
        "SELECT r.replay_path, r.index_revision, m.version_build, \
           (?2 IS NOT NULL AND EXISTS (SELECT 1 FROM indexed_vehicle v \
              WHERE v.arena_id = r.arena_id AND v.account_id <> 0 \
                AND (v.mc_version IS NULL OR v.mc_version < ?2))) AS mc_stale \
         FROM replay_record r \
         LEFT JOIN indexed_match m ON m.arena_id = r.arena_id WHERE r.source_id = ?1",
    )
    .bind(source.0)
    .bind(rateable_mc.map(|version| i64::from(version.0)))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            let build: Option<i64> = row.try_get("version_build")?;
            Ok(RecordRevision {
                path: row.try_get("replay_path")?,
                written_by: IndexRevision(row.try_get("index_revision")?),
                build: build.and_then(|build| u32::try_from(build).ok()),
                mc_stale: row.try_get("mc_stale")?,
            })
        })
        .collect()
}

/// The column list every query mapped by [`row_to_match_hit`] selects, so the
/// two callers cannot drift apart.
///
/// `self_ship_name` is a correlated scalar subquery, not a join. A join against
/// `indexed_vehicle` could fan one hit out into a row per matching roster row;
/// a scalar subquery is one value per outer row by construction, so the result
/// count is unchanged whatever the roster holds. It is keyed on the chosen
/// record's own `self_ship_id` rather than on `relation = 'self'`: the roster
/// holds one relation per player, written by whichever replay indexed the arena
/// last, which is not necessarily the record this hit picked. Nor is it keyed on
/// `self_account_id`, which is absent on a spectator recording -- exactly the
/// kind of row that most needs naming.
const MATCH_HIT_COLUMNS: &str = "m.arena_id, m.timestamp, m.map, m.game_mode, m.game_mode_id, m.game_type, \
     m.match_group, m.version_build, r.source_id, r.outcome, r.self_account_id, r.self_ship_id, \
     (SELECT v.ship_name FROM indexed_vehicle v \
        WHERE v.arena_id = m.arena_id AND v.ship_id = r.self_ship_id LIMIT 1) AS self_ship_name, \
     (SELECT v.mc FROM indexed_vehicle v \
        WHERE v.arena_id = m.arena_id AND v.account_id = r.self_account_id LIMIT 1) AS self_mc, \
     r.self_survived, r.self_damage, r.self_kills, r.self_pr, r.self_base_credits, r.self_gross_credits, \
     r.self_battle_cost, r.self_net_credits, r.self_ship_xp, r.self_free_xp, r.results_available, r.replay_path, \
     r.file_mtime";

/// The live source's id, or `None` when the indexer has not created it yet.
/// Readers must not create the row; that is the indexing path's job. A reader
/// that inserted would race the indexing thread's non-atomic check-then-insert
/// and could leave two `Live` rows behind.
pub async fn live_source_id(pool: &SqlitePool) -> Result<Option<SourceId>, IndexError> {
    let existing: Option<(i64,)> =
        sqlx::query_as("SELECT source_id FROM index_source WHERE kind = ?1 ORDER BY source_id LIMIT 1")
            .bind(SourceKind::Live.as_db_str())
            .fetch_optional(pool)
            .await?;
    Ok(existing.map(|(id,)| SourceId(id)))
}

/// Return the id of the source rooted at `root_path`, creating it if absent.
///
/// `INSERT ... ON CONFLICT DO NOTHING` followed by a re-select, so two threads
/// racing on a fresh database both end up with the same id rather than one
/// failing. The unique indexes from migration 008 are what make the conflict
/// arm reachable. The `ON CONFLICT` is unqualified, so it also absorbs a
/// conflict on `idx_source_single_live` (at most one `Live` source), not only
/// one on `root_path`; for a `Live` insert that lost to that index instead,
/// the row exists at a different `root_path`, so the `root_path` re-select
/// below finds nothing and the `Live`-specific fallback below that resolves it.
///
/// The re-select matches on `root_path` alone, not `(root_path, kind)`, so if
/// a source already owns `root_path` under a different `kind`, this returns
/// that existing source rather than creating a second one for `kind`. This is
/// intentional: a directory has exactly one source, whatever kind it was
/// first registered as. Callers that need a specific kind must check the
/// returned source's kind themselves.
///
/// A source whose root names the same directory under another spelling, through a symbolic link
/// or a bind mount, is that directory's source too, so it is reused rather than a second created.
pub async fn ensure_source(
    pool: &SqlitePool,
    name: &str,
    kind: SourceKind,
    root_path: &Path,
    now: Timestamp,
) -> Result<SourceId, IndexError> {
    // Immediate, so two spellings of one directory written at once still land on one source.
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;

    // A root written exactly so goes through the insert below, which is what keeps racing writers
    // on one row.
    let owner = source_at_root(&mut *tx, root_path).await?;
    if let Some(respelled) = owner.filter(|owner| owner.root_path.as_deref() != Some(root_path)) {
        tx.commit().await?;
        return Ok(respelled.id);
    }

    let root = root_path.to_string_lossy().to_string();

    sqlx::query(
        "INSERT INTO index_source (name, kind, root_path, added_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT DO NOTHING",
    )
    .bind(name)
    .bind(kind.as_db_str())
    .bind(&root)
    .bind(now.as_second())
    .execute(&mut *tx)
    .await?;

    let row: Option<(i64,)> = sqlx::query_as("SELECT source_id FROM index_source WHERE root_path = ?1")
        .bind(&root)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;

    match row {
        Some((id,)) => Ok(SourceId(id)),
        // Absent here means the insert's conflict was not on root_path. The
        // only other unique index the insert can hit is idx_source_single_live,
        // which only a Live insert can violate, so only Live gets a fallback.
        None if kind == SourceKind::Live => {
            live_source_id(pool).await?.ok_or(IndexError::SourceCreationFailed { root_path: root_path.to_path_buf() })
        }
        None => Err(IndexError::SourceCreationFailed { root_path: root_path.to_path_buf() }),
    }
}

/// The source rooted at `root_path` under any spelling: written exactly so first, else the one
/// whose root resolves to the same directory. A root that does not resolve, as on a drive not
/// mounted, matches only as written.
pub async fn source_at_root<'e, E>(executor: E, root_path: &Path) -> Result<Option<IndexSource>, IndexError>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let mut sources = list_sources(executor).await?;
    if let Some(exact) = sources.iter().position(|source| source.root_path.as_deref() == Some(root_path)) {
        return Ok(Some(sources.swap_remove(exact)));
    }

    let Ok(resolved) = std::fs::canonicalize(root_path) else {
        return Ok(None);
    };

    Ok(sources.into_iter().find(|source| {
        source.root_path.as_deref().is_some_and(|root| std::fs::canonicalize(root).is_ok_and(|root| root == resolved))
    }))
}

/// `install` spelled as the Live source's root spells it, when that root is in `install` reached
/// under another spelling, so the install's replays keep matching the records stored for them.
/// `install` as given without a Live source, or when the two do not resolve to one directory.
pub async fn live_install_spelling(pool: &SqlitePool, install: &Path) -> Result<PathBuf, IndexError> {
    let live_root: Option<(Option<String>,)> =
        sqlx::query_as("SELECT root_path FROM index_source WHERE kind = ?1 ORDER BY source_id LIMIT 1")
            .bind(SourceKind::Live.as_db_str())
            .fetch_optional(pool)
            .await?;
    let Some((Some(live_root),)) = live_root else {
        return Ok(install.to_path_buf());
    };

    Ok(root_spelling::spelling_within(install, Path::new(&live_root)).unwrap_or_else(|| install.to_path_buf()))
}

/// Return the id of the source that owns `root_path`, creating a `Live` source
/// there if none exists yet. When `root_path` is already owned by a source of
/// some other kind, [`ensure_source`]'s adoption returns that source's id, so
/// the result may not be a `Live` source. Only the indexing path may call
/// this; readers use [`live_source_id`].
pub async fn ensure_default_source(
    pool: &SqlitePool,
    root_path: &Path,
    now: Timestamp,
) -> Result<SourceId, IndexError> {
    if let Some(id) = live_source_id(pool).await? {
        return Ok(id);
    }
    ensure_source(pool, "Live replays", SourceKind::Live, root_path, now).await
}

/// List every group, newest first.
pub async fn list_sources<'e, E>(executor: E) -> Result<Vec<IndexSource>, IndexError>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let rows: Vec<(i64, String, String, Option<String>)> =
        sqlx::query_as("SELECT source_id, name, kind, root_path FROM index_source ORDER BY added_at DESC")
            .fetch_all(executor)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, kind, root)| IndexSource {
            id: SourceId(id),
            name,
            kind: SourceKind::from_db_str(&kind).unwrap_or(SourceKind::AdHoc),
            root_path: root.map(std::path::PathBuf::from),
        })
        .collect())
}

/// Point `source` at a new root, rewriting its records' path prefixes. Returns
/// how many records were repointed.
///
/// A record's path counts as "under `old_root`" only when the character right
/// after the matched prefix is a path separator (or the path ends there), so
/// a sibling directory that merely shares a literal prefix -- `D:/oldarchive`
/// versus `D:/old` -- is left alone. `old_root` and `new_root` are normalised
/// by trimming a trailing `/` or `\` before matching, so a caller passing
/// either form gets the same result. The prefix match is case-sensitive, so
/// on a case-insensitive filesystem a root differing only in case from the
/// stored `replay_path` values (`d:/old` vs `D:/old`) matches no records and
/// this returns zero moved.
///
/// Fails before opening a transaction if `old_root` and `new_root` overlap
/// (they name the same directory, or one is an ancestor of the other):
/// rewriting a prefix while part of it is itself moving cannot be expressed
/// as one substitution, since a record's rewritten path could land on another
/// record's not-yet-rewritten path. `old_root == new_root` falls under "name
/// the same directory" and is rejected the same way, not treated as a no-op.
/// It also fails up front if `new_root` is already another source's `root_path`.
///
/// The remaining writes happen in one transaction, rolled back explicitly on
/// any error so the caller never observes a half-relocated source.
pub async fn relocate_source(
    pool: &SqlitePool,
    source: SourceId,
    old_root: &Path,
    new_root: &Path,
) -> Result<u64, IndexError> {
    let old = normalize_root(old_root);
    let new = normalize_root(new_root);

    if roots_overlap(&old, &new) {
        return Err(IndexError::RelocationNested { old_root: PathBuf::from(old), new_root: PathBuf::from(new) });
    }

    let owner: Option<(i64,)> =
        sqlx::query_as("SELECT source_id FROM index_source WHERE root_path = ?1 AND source_id <> ?2")
            .bind(&new)
            .bind(source.0)
            .fetch_optional(pool)
            .await?;
    if let Some((owner_id,)) = owner {
        return Err(IndexError::RootAlreadyOwned { root_path: PathBuf::from(new), owner: SourceId(owner_id) });
    }

    let mut tx = pool.begin().await?;
    match relocate_source_in_tx(&mut tx, source, &old, &new).await {
        Ok(moved) => {
            tx.commit().await?;
            Ok(moved)
        }
        Err(err) => {
            tx.rollback().await?;
            Err(err)
        }
    }
}

/// Strips a trailing `/` or `\` so `old_root`/`new_root` can be passed with or
/// without one and still line up with the boundary-checked prefix match below.
fn normalize_root(root: &Path) -> String {
    root.to_string_lossy().trim_end_matches(['/', '\\']).to_string()
}

/// True if `outer` names the same directory as `inner`, or is an ancestor
/// directory of it: `inner` equals `outer`, or starts with `outer` followed
/// immediately by a path separator.
fn is_root_or_ancestor(outer: &str, inner: &str) -> bool {
    if inner == outer {
        return true;
    }
    match inner.strip_prefix(outer) {
        Some(rest) => matches!(rest.chars().next(), Some('/') | Some('\\')),
        None => false,
    }
}

fn roots_overlap(old: &str, new: &str) -> bool {
    is_root_or_ancestor(old, new) || is_root_or_ancestor(new, old)
}

async fn relocate_source_in_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    source: SourceId,
    old: &str,
    new: &str,
) -> Result<u64, IndexError> {
    let old_len = old.chars().count() as i64;

    // A record under old_root whose rewritten path already equals another
    // record's path in the same source, where that other record is NOT itself
    // under old_root (so it keeps its path rather than also moving), would
    // collide on (source_id, replay_path) once rewritten. Detect that up front
    // rather than let the UPDATE below fail partway through the source.
    //
    // "Under old_root" requires SUBSTR to match the literal prefix AND the
    // next character to be a path separator (or the path to end exactly at
    // the prefix), so a sibling directory such as D:/oldarchive never counts
    // as being under D:/old.
    let collision: Option<(String,)> = sqlx::query_as(
        "SELECT r2.replay_path FROM replay_record r1 \
         JOIN replay_record r2 ON r2.source_id = r1.source_id \
           AND r2.replay_path = (?1 || SUBSTR(r1.replay_path, ?2)) \
         WHERE r1.source_id = ?3 \
           AND SUBSTR(r1.replay_path, 1, ?4) = ?5 \
           AND (LENGTH(r1.replay_path) = ?4 OR SUBSTR(r1.replay_path, ?4 + 1, 1) IN ('/', '\\')) \
           AND r2.record_id <> r1.record_id \
           AND NOT ( \
             SUBSTR(r2.replay_path, 1, ?4) = ?5 \
             AND (LENGTH(r2.replay_path) = ?4 OR SUBSTR(r2.replay_path, ?4 + 1, 1) IN ('/', '\\')) \
           ) \
         LIMIT 1",
    )
    .bind(new)
    .bind(old_len + 1)
    .bind(source.0)
    .bind(old_len)
    .bind(old)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((path,)) = collision {
        return Err(IndexError::RelocationCollision { path: PathBuf::from(path) });
    }

    // LIKE would treat _ and % in a path as wildcards; comparing an explicit
    // substr keeps the match literal. The boundary clause mirrors the
    // collision precheck above, so a sibling directory is never rewritten.
    let moved = sqlx::query(
        "UPDATE replay_record SET replay_path = ?1 || SUBSTR(replay_path, ?2) \
         WHERE source_id = ?3 \
           AND SUBSTR(replay_path, 1, ?4) = ?5 \
           AND (LENGTH(replay_path) = ?4 OR SUBSTR(replay_path, ?4 + 1, 1) IN ('/', '\\'))",
    )
    .bind(new)
    .bind(old_len + 1)
    .bind(source.0)
    .bind(old_len)
    .bind(old)
    .execute(&mut **tx)
    .await?
    .rows_affected();

    sqlx::query("UPDATE index_source SET root_path = ?1 WHERE source_id = ?2")
        .bind(new)
        .bind(source.0)
        .execute(&mut **tx)
        .await?;

    Ok(moved)
}

/// Delete a source. Its `replay_record` rows go with it via `ON DELETE CASCADE`
/// on `replay_record.source_id`; `indexed_match` and `indexed_vehicle` are keyed
/// by `arena_id`, shared across sources, and are not touched.
pub async fn forget_source(pool: &SqlitePool, source: SourceId) -> Result<(), IndexError> {
    sqlx::query("DELETE FROM index_source WHERE source_id = ?1").bind(source.0).execute(pool).await?;
    Ok(())
}

/// Delete the records of `paths` in `source`, returning how many there were. As with
/// [`forget_source`], the shared match and roster rows are not touched.
pub async fn forget_records(pool: &SqlitePool, source: SourceId, paths: &[PathBuf]) -> Result<u64, IndexError> {
    let mut tx = pool.begin().await?;
    let mut forgotten = 0;
    for path in paths {
        let deleted = sqlx::query("DELETE FROM replay_record WHERE source_id = ?1 AND replay_path = ?2")
            .bind(source.0)
            .bind(path.to_string_lossy().to_string())
            .execute(&mut *tx)
            .await?;
        forgotten += deleted.rows_affected();
    }
    tx.commit().await?;

    Ok(forgotten)
}

/// Moves the record of `from` in `source` to `to`, unless `to` already has one. For a replay
/// recorded under another spelling of the path it is read by. Returns whether a record moved.
pub async fn rename_record(pool: &SqlitePool, source: SourceId, from: &Path, to: &Path) -> Result<bool, IndexError> {
    let moved = sqlx::query(
        "UPDATE replay_record SET replay_path = ?3 WHERE source_id = ?1 AND replay_path = ?2 \
         AND NOT EXISTS (SELECT 1 FROM replay_record WHERE source_id = ?1 AND replay_path = ?3)",
    )
    .bind(source.0)
    .bind(from.to_string_lossy().to_string())
    .bind(to.to_string_lossy().to_string())
    .execute(pool)
    .await?;

    Ok(moved.rows_affected() > 0)
}

/// Incremental write; see [`upsert_match_with_mode`].
pub async fn upsert_match(pool: &SqlitePool, m: &ObjectiveMatch) -> Result<(), IndexError> {
    upsert_match_with_mode(pool, m, IndexWriteMode::Incremental).await
}

/// `game_mode_id` is old-wins under [`IndexWriteMode::Incremental`], for the
/// same reason as `indexed_vehicle.pr` (see [`upsert_vehicles_with_mode`]): the
/// id recorded for a match is a point-in-time fact about that indexing pass,
/// and a re-index must not restamp it. [`IndexWriteMode::Replace`] does restamp
/// it, because a pass that decoded it through constants from another build had
/// no fact to record.
pub async fn upsert_match_with_mode<'e>(
    executor: impl sqlx::Executor<'e, Database = Sqlite>,
    m: &ObjectiveMatch,
    mode: IndexWriteMode,
) -> Result<(), IndexError> {
    let game_mode_id = match mode {
        IndexWriteMode::Incremental => "game_mode_id=COALESCE(game_mode_id, ?5)",
        IndexWriteMode::Replace => "game_mode_id=?5",
    };
    let sql = format!(
        "INSERT INTO indexed_match \
         (arena_id, timestamp, map, game_mode, game_mode_id, game_type, match_group, version_build) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
         ON CONFLICT(arena_id) DO UPDATE SET \
           timestamp=?2, map=?3, game_mode=?4, {game_mode_id}, game_type=?6, \
           match_group=?7, version_build=?8"
    );
    sqlx::query(AssertSqlSafe(sql.as_str()))
        .bind(m.arena_id.raw())
        .bind(m.timestamp.as_second())
        .bind(&m.map)
        .bind(&m.game_mode)
        .bind(m.game_mode_id)
        .bind(&m.game_type)
        .bind(&m.match_group)
        .bind(m.version_build.map(|v| v as i64))
        .execute(executor)
        .await?;
    Ok(())
}

/// Incremental write with trusted results; see [`upsert_vehicles_with_mode`].
pub async fn upsert_vehicles(pool: &SqlitePool, rows: &[IndexedVehicleRow]) -> Result<(), IndexError> {
    upsert_vehicles_with_mode(pool, rows, IndexWriteMode::Incremental, ResultsWrite::Store).await
}

/// `pr` is old-wins under [`IndexWriteMode::Incremental`] with [`ResultsWrite::Store`]:
/// a stored rating is a point-in-time value and re-indexing must not restamp
/// it. A rebuilt report always recomputes its rating against whatever expected
/// values are loaded today, so a new-wins assignment would let one "Index all
/// replays" rewrite every rating in the database, and the same battle would
/// report a different number month to month. The fallback arm still fills a
/// NULL from a re-index that carries a number, and the INSERT arm is
/// unaffected.
///
/// Cementing a stored value is safe because a rating can only exist where the
/// parse had server results: without them `actual_damage` is `None` and
/// `populate_personal_ratings` bails, so no rating computed against an unknown
/// outcome can be made permanent here. [`IndexWriteMode::Replace`] is the
/// deliberate exception under [`ResultsWrite::Store`]: it rewrites `pr` too,
/// because a pass that decoded it through constants from another build had no
/// fact worth cementing.
///
/// `results` overrides all of the above: under [`ResultsWrite::Keep`] the pass
/// cannot vouch for `damage`, `kills`, `spotting`, `potential`, `received`,
/// `planes_killed`, `anti_air_damage`, or `pr` at all, so every one of those
/// columns only fills a NULL a stored row already has, whatever `mode` says.
///
/// `mc` follows `pr`, except that an MC from an older formula is not a fact: under
/// Incremental with Store, the pass's `mc`, `mc_version` and
/// `mc_torpedoes_observed` replace the stored ones when the pass carries a
/// revision and the stored `mc` is NULL, its `mc_version` is NULL or older, or
/// at the same revision only the pass observed torpedo warnings (a replay from
/// the player's own team). Under Keep `mc` and its `mc_torpedoes_observed` only
/// fill a NULL, but the pass's `mc_version` is taken whenever it has one: a
/// reparse with the same constants could not vouch for more, so the row is not
/// left stale.
pub async fn upsert_vehicles_with_mode(
    pool: &SqlitePool,
    rows: &[IndexedVehicleRow],
    mode: IndexWriteMode,
    results: ResultsWrite,
) -> Result<(), IndexError> {
    let results_cols = match results {
        ResultsWrite::Store => {
            let ratings = match mode {
                IndexWriteMode::Incremental => {
                    let new_mc_wins = "?26 IS NOT NULL AND (mc IS NULL OR mc_version IS NULL OR mc_version < ?26 \
                         OR (mc_version = ?26 AND ?25 IS NOT NULL AND ?27 AND NOT mc_torpedoes_observed))";
                    format!(
                        "pr=COALESCE(pr, ?20), \
                         mc=CASE WHEN {new_mc_wins} THEN ?25 ELSE mc END, \
                         mc_version=CASE WHEN {new_mc_wins} THEN ?26 ELSE mc_version END, \
                         mc_torpedoes_observed=CASE WHEN {new_mc_wins} THEN ?27 ELSE mc_torpedoes_observed END"
                    )
                }
                IndexWriteMode::Replace => "pr=?20, mc=?25, mc_version=?26, mc_torpedoes_observed=?27".to_owned(),
            };
            format!(
                "damage=?15, kills=?16, spotting=?17, potential=?18, received=?19, planes_killed=?28, \
                 anti_air_damage=?29, {ratings}"
            )
        }
        ResultsWrite::Keep => "damage=COALESCE(damage, ?15), kills=COALESCE(kills, ?16), \
             spotting=COALESCE(spotting, ?17), potential=COALESCE(potential, ?18), \
             received=COALESCE(received, ?19), planes_killed=COALESCE(planes_killed, ?28), \
             anti_air_damage=COALESCE(anti_air_damage, ?29), pr=COALESCE(pr, ?20), \
             mc=COALESCE(mc, ?25), mc_version=COALESCE(?26, mc_version), \
             mc_torpedoes_observed=CASE WHEN mc IS NULL THEN ?27 ELSE mc_torpedoes_observed END"
            .to_string(),
    };
    let sql = format!(
        "INSERT INTO indexed_vehicle \
         (arena_id, account_id, player_name, clan, realm, ship_id, ship_index, ship_name, nation, species, \
          tier, relation, division_id, survived, damage, kills, spotting, potential, received, pr, is_test_ship, \
          disconnected, is_stream_sniper, sniper_twitch_login, mc, mc_version, mc_torpedoes_observed, \
          planes_killed, anti_air_damage) \
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,\
                 ?28,?29) \
         ON CONFLICT(arena_id, account_id, ship_id) DO UPDATE SET \
           player_name=?3, clan=?4, realm=?5, ship_index=?7, ship_name=?8, nation=?9, species=?10, \
           tier=?11, relation=?12, division_id=?13, survived=?14, {results_cols}, is_test_ship=?21, disconnected=?22, \
           is_stream_sniper=?23, sniper_twitch_login=?24"
    );
    let mut tx = pool.begin().await?;
    for v in rows {
        sqlx::query(AssertSqlSafe(sql.as_str()))
            .bind(v.arena_id.raw())
            .bind(v.account_id.raw())
            .bind(&v.player_name)
            .bind(&v.clan)
            .bind(v.realm.as_deref())
            .bind(v.ship_id.raw() as i64)
            .bind(&v.ship_index)
            .bind(&v.ship_name)
            .bind(&v.nation)
            .bind(&v.species)
            .bind(v.tier as i64)
            .bind(v.relation.as_db_str())
            .bind(v.division_id)
            .bind(v.survived)
            .bind(v.damage.map(|d| d as i64))
            .bind(v.kills)
            .bind(v.spotting.map(|d| d as i64))
            .bind(v.potential.map(|d| d as i64))
            .bind(v.received.map(|d| d as i64))
            .bind(v.pr)
            .bind(v.is_test_ship)
            .bind(v.disconnected)
            .bind(v.is_stream_sniper)
            .bind(&v.sniper_twitch_login)
            .bind(v.mc)
            .bind(v.mc_version.map(|version| i64::from(version.0)))
            .bind(v.mc_torpedoes_observed)
            .bind(v.planes_killed.map(|planes| planes as i64))
            .bind(v.anti_air_damage.map(|damage| damage as i64))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Clone)]
struct StoredVehicleFacts {
    damage: Option<u64>,
    kills: Option<i64>,
    spotting: Option<u64>,
    potential: Option<u64>,
    received: Option<u64>,
    planes_killed: Option<u64>,
    anti_air_damage: Option<u64>,
    pr: Option<f64>,
    mc: Option<f64>,
    mc_version: Option<MatchContributionVersion>,
    mc_torpedoes_observed: bool,
    is_stream_sniper: Option<bool>,
    sniper_twitch_login: Option<String>,
}

/// Replaces one replay's match, roster, and record rows in one transaction.
///
/// A parser revision can correct a ship identity, which changes the roster's
/// primary key. Each account's stored facts are read by account before its
/// rows are deleted, so retained facts move onto the corrected identity
/// instead of leaving a stale row behind. Retained ratings merge as
/// [`upsert_vehicles_with_mode`] describes, except that an `Unrated`
/// `rating_scope` clears every `mc` whatever the modes: the battle type alone
/// rules MC out, so no pass can be short of the facts to say so.
pub async fn write_indexed_replay(
    pool: &SqlitePool,
    objective: &ObjectiveMatch,
    vehicles: &[IndexedVehicleRow],
    record: &ReplayRecord,
    mode: IndexWriteMode,
    results: ResultsWrite,
    rating_scope: RatingScope,
) -> Result<(), IndexError> {
    let arena_id = record.arena_id;
    debug_assert_eq!(objective.arena_id, arena_id);
    debug_assert!(vehicles.iter().all(|row| row.arena_id == arena_id));

    let mut tx = pool.begin().await?;
    // A write first, so the transaction holds the write lock before it reads
    // the facts it carries over.
    upsert_match_with_mode(&mut *tx, objective, mode).await?;

    let old_rows = sqlx::query(
        "SELECT account_id, damage, kills, spotting, potential, received, planes_killed, anti_air_damage, pr, mc, \
         mc_version, mc_torpedoes_observed, is_stream_sniper, sniper_twitch_login \
         FROM indexed_vehicle WHERE arena_id = ?1",
    )
    .bind(arena_id.raw())
    .fetch_all(&mut *tx)
    .await?;
    let mut stored: HashMap<AccountId, StoredVehicleFacts> = HashMap::with_capacity(old_rows.len());
    for old in old_rows {
        let facts = StoredVehicleFacts {
            damage: old.try_get::<Option<i64>, _>("damage")?.and_then(|value| u64::try_from(value).ok()),
            kills: old.try_get("kills")?,
            spotting: old.try_get::<Option<i64>, _>("spotting")?.and_then(|value| u64::try_from(value).ok()),
            potential: old.try_get::<Option<i64>, _>("potential")?.and_then(|value| u64::try_from(value).ok()),
            received: old.try_get::<Option<i64>, _>("received")?.and_then(|value| u64::try_from(value).ok()),
            planes_killed: old.try_get::<Option<i64>, _>("planes_killed")?.and_then(|value| u64::try_from(value).ok()),
            anti_air_damage: old
                .try_get::<Option<i64>, _>("anti_air_damage")?
                .and_then(|value| u64::try_from(value).ok()),
            pr: old.try_get("pr")?,
            mc: old.try_get("mc")?,
            mc_version: old
                .try_get::<Option<i64>, _>("mc_version")?
                .and_then(|value| u32::try_from(value).ok())
                .map(MatchContributionVersion),
            mc_torpedoes_observed: old.try_get("mc_torpedoes_observed")?,
            is_stream_sniper: old.try_get("is_stream_sniper")?,
            sniper_twitch_login: old.try_get("sniper_twitch_login")?,
        };
        stored.insert(AccountId::from(old.try_get::<i64, _>("account_id")?), facts);
    }

    for vehicle in vehicles {
        let mut vehicle = vehicle.clone();
        if let Some(old) = stored.get(&vehicle.account_id) {
            match (results, mode) {
                (ResultsWrite::Keep, _) => {
                    vehicle.damage = old.damage.or(vehicle.damage);
                    vehicle.kills = old.kills.or(vehicle.kills);
                    vehicle.spotting = old.spotting.or(vehicle.spotting);
                    vehicle.potential = old.potential.or(vehicle.potential);
                    vehicle.received = old.received.or(vehicle.received);
                    vehicle.planes_killed = old.planes_killed.or(vehicle.planes_killed);
                    vehicle.anti_air_damage = old.anti_air_damage.or(vehicle.anti_air_damage);
                    vehicle.pr = old.pr.or(vehicle.pr);
                    if old.mc.is_some() {
                        vehicle.mc = old.mc;
                        vehicle.mc_torpedoes_observed = old.mc_torpedoes_observed;
                    }
                    vehicle.mc_version = vehicle.mc_version.or(old.mc_version);
                }
                (ResultsWrite::Store, IndexWriteMode::Incremental) => {
                    vehicle.pr = old.pr.or(vehicle.pr);
                    let new_mc_wins = vehicle.mc_version.is_some_and(|new| {
                        old.mc.is_none()
                            || old.mc_version.is_none_or(|stored| stored < new)
                            || (old.mc_version == Some(new)
                                && vehicle.mc.is_some()
                                && vehicle.mc_torpedoes_observed
                                && !old.mc_torpedoes_observed)
                    });
                    if !new_mc_wins {
                        vehicle.mc = old.mc;
                        vehicle.mc_version = old.mc_version;
                        vehicle.mc_torpedoes_observed = old.mc_torpedoes_observed;
                    }
                }
                (ResultsWrite::Store, IndexWriteMode::Replace) => {}
            }
            if vehicle.is_stream_sniper.is_none() {
                vehicle.is_stream_sniper = old.is_stream_sniper;
                vehicle.sniper_twitch_login.clone_from(&old.sniper_twitch_login);
            }
        }

        if !rating_scope.is_rated() {
            vehicle.mc = None;
            vehicle.mc_torpedoes_observed = false;
        }

        sqlx::query("DELETE FROM indexed_vehicle WHERE arena_id = ?1 AND account_id = ?2")
            .bind(arena_id.raw())
            .bind(vehicle.account_id.raw())
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO indexed_vehicle \
             (arena_id, account_id, player_name, clan, realm, ship_id, ship_index, ship_name, nation, species, \
              tier, relation, division_id, survived, damage, kills, spotting, potential, received, pr, is_test_ship, \
              disconnected, is_stream_sniper, sniper_twitch_login, mc, mc_version, mc_torpedoes_observed, \
              planes_killed, anti_air_damage) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,\
                     ?27,?28,?29)",
        )
        .bind(vehicle.arena_id.raw())
        .bind(vehicle.account_id.raw())
        .bind(&vehicle.player_name)
        .bind(&vehicle.clan)
        .bind(vehicle.realm.as_deref())
        .bind(vehicle.ship_id.raw() as i64)
        .bind(&vehicle.ship_index)
        .bind(&vehicle.ship_name)
        .bind(&vehicle.nation)
        .bind(&vehicle.species)
        .bind(vehicle.tier as i64)
        .bind(vehicle.relation.as_db_str())
        .bind(vehicle.division_id)
        .bind(vehicle.survived)
        .bind(vehicle.damage.map(|damage| damage as i64))
        .bind(vehicle.kills)
        .bind(vehicle.spotting.map(|damage| damage as i64))
        .bind(vehicle.potential.map(|damage| damage as i64))
        .bind(vehicle.received.map(|damage| damage as i64))
        .bind(vehicle.pr)
        .bind(vehicle.is_test_ship)
        .bind(vehicle.disconnected)
        .bind(vehicle.is_stream_sniper)
        .bind(&vehicle.sniper_twitch_login)
        .bind(vehicle.mc)
        .bind(vehicle.mc_version.map(|version| i64::from(version.0)))
        .bind(vehicle.mc_torpedoes_observed)
        .bind(vehicle.planes_killed.map(|planes| planes as i64))
        .bind(vehicle.anti_air_damage.map(|damage| damage as i64))
        .execute(&mut *tx)
        .await?;
    }

    upsert_record_with_mode(&mut *tx, record, mode, results).await?;
    tx.commit().await?;
    Ok(())
}

/// Record Twitch chat observations (login, seen_at unix seconds). Duplicate
/// (login, seen_at) pairs are silently ignored via the unique index.
pub async fn record_twitch_observations(pool: &SqlitePool, observations: &[(String, i64)]) -> Result<(), IndexError> {
    if observations.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (login, seen_at) in observations {
        sqlx::query("INSERT OR IGNORE INTO twitch_observation (login, seen_at) VALUES (?1, ?2)")
            .bind(login)
            .bind(seen_at)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Twitch observations with `seen_at` in `[start_unix, end_unix]`.
pub async fn observations_in_window(
    pool: &SqlitePool,
    start_unix: i64,
    end_unix: i64,
) -> Result<Vec<(String, i64)>, IndexError> {
    let rows: Vec<(String, i64)> =
        sqlx::query_as("SELECT login, seen_at FROM twitch_observation WHERE seen_at BETWEEN ?1 AND ?2")
            .bind(start_unix)
            .bind(end_unix)
            .fetch_all(pool)
            .await?;
    Ok(rows)
}

/// Delete Twitch observations older than `older_than_unix`. Returns the number of rows deleted.
pub async fn prune_twitch_observations(pool: &SqlitePool, older_than_unix: i64) -> Result<u64, IndexError> {
    let result =
        sqlx::query("DELETE FROM twitch_observation WHERE seen_at < ?1").bind(older_than_unix).execute(pool).await?;
    Ok(result.rows_affected())
}

/// Record the Twitch chat matches made while a battle was live. A match
/// already recorded for that account, battle and login is ignored.
pub async fn record_twitch_detections(pool: &SqlitePool, detections: &[TwitchDetection]) -> Result<(), IndexError> {
    if detections.is_empty() {
        return Ok(());
    }

    let mut tx = pool.begin().await?;
    for detection in detections {
        sqlx::query("INSERT OR IGNORE INTO twitch_detection (account_id, battle_at, login) VALUES (?1, ?2, ?3)")
            .bind(detection.account_id.raw())
            .bind(detection.battle_at.as_second())
            .bind(&detection.login.0)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    Ok(())
}

/// Incremental write with trusted results; see [`upsert_record_with_mode`].
pub async fn upsert_record(pool: &SqlitePool, r: &ReplayRecord) -> Result<(), IndexError> {
    upsert_record_with_mode(pool, r, IndexWriteMode::Incremental, ResultsWrite::Store).await
}

/// `self_pr` is old-wins under [`IndexWriteMode::Incremental`] with
/// [`ResultsWrite::Store`], for the same reason as `indexed_vehicle.pr`; see
/// [`upsert_vehicles_with_mode`]. [`IndexWriteMode::Replace`] rewrites it too,
/// for the same reason.
///
/// Under [`ResultsWrite::Keep`] the pass cannot vouch for `self_damage`,
/// `self_kills`, `self_pr`, or the credit and experience columns, so each only
/// fills a NULL a stored row already has, whatever `mode` says.
/// `results_available` is OR'd against its stored value rather than assigned,
/// so a row that already had results is never downgraded to results-absent,
/// while a row that did not can still be upgraded by a later trusted pass.
pub async fn upsert_record_with_mode<'e>(
    executor: impl sqlx::Executor<'e, Database = Sqlite>,
    r: &ReplayRecord,
    mode: IndexWriteMode,
    results: ResultsWrite,
) -> Result<(), IndexError> {
    let results_cols = match results {
        ResultsWrite::Store => {
            let self_pr = match mode {
                IndexWriteMode::Incremental => "self_pr=COALESCE(self_pr, ?11)",
                IndexWriteMode::Replace => "self_pr=?11",
            };
            format!(
                "self_damage=?9, self_kills=?10, {self_pr}, results_available=?12, \
                 self_base_credits=?15, self_gross_credits=?16, self_battle_cost=?17, self_net_credits=?18, \
                 self_ship_xp=?19, self_free_xp=?20"
            )
        }
        ResultsWrite::Keep => "self_damage=COALESCE(self_damage, ?9), self_kills=COALESCE(self_kills, ?10), \
             self_pr=COALESCE(self_pr, ?11), results_available=(results_available OR ?12), \
             self_base_credits=COALESCE(self_base_credits, ?15), \
             self_gross_credits=COALESCE(self_gross_credits, ?16), \
             self_battle_cost=COALESCE(self_battle_cost, ?17), \
             self_net_credits=COALESCE(self_net_credits, ?18), \
             self_ship_xp=COALESCE(self_ship_xp, ?19), self_free_xp=COALESCE(self_free_xp, ?20)"
            .to_string(),
    };
    let sql = format!(
        "INSERT INTO replay_record \
         (arena_id, source_id, replay_path, file_mtime, outcome, self_account_id, self_ship_id, self_survived, \
          self_damage, self_kills, self_pr, results_available, indexed_at, index_revision, \
          self_base_credits, self_gross_credits, self_battle_cost, self_net_credits, self_ship_xp, self_free_xp) \
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20) \
         ON CONFLICT(source_id, replay_path) DO UPDATE SET \
           arena_id=?1, file_mtime=?4, outcome=?5, self_account_id=?6, self_ship_id=?7, self_survived=?8, \
           {results_cols}, indexed_at=?13, index_revision=?14"
    );
    let credits = r.self_credits;
    let experience = r.self_experience;
    sqlx::query(AssertSqlSafe(sql.as_str()))
        .bind(r.arena_id.raw())
        .bind(r.source_id.0)
        .bind(r.replay_path.to_string_lossy().to_string())
        .bind(r.file_mtime)
        .bind(r.outcome.as_db_str())
        .bind(r.self_account_id.map(|a| a.raw()))
        .bind(r.self_ship_id.map(|s| s.raw() as i64))
        .bind(r.self_survived)
        .bind(r.self_damage.map(|d| d as i64))
        .bind(r.self_kills)
        .bind(r.self_pr)
        .bind(r.results_available)
        .bind(r.indexed_at.as_second())
        .bind(REPLAY_INDEX_REVISION.0)
        .bind(credits.and_then(|c| stored_amount(c.base.value())))
        .bind(credits.and_then(|c| stored_amount(c.gross.value())))
        .bind(credits.and_then(|c| stored_amount(c.battle_cost.value())))
        .bind(credits.map(|c| c.net.value()))
        .bind(experience.and_then(|e| stored_amount(e.ship.value())))
        .bind(experience.and_then(|e| e.free).and_then(|free| stored_amount(free.value())))
        .execute(executor)
        .await?;
    Ok(())
}

/// An unsigned amount as SQLite stores it. One past `i64::MAX` cannot be
/// stored, and is written as absent rather than wrapped negative.
fn stored_amount(value: u64) -> Option<i64> {
    i64::try_from(value).ok()
}

/// The stored credit columns as one group, `None` unless every column holds a
/// usable value. A negative stored amount is nonsense and reads as absent.
fn row_credits(row: &sqlx::sqlite::SqliteRow) -> Result<Option<RecordCredits>, IndexError> {
    let base: Option<i64> = row.try_get("self_base_credits")?;
    let gross: Option<i64> = row.try_get("self_gross_credits")?;
    let battle_cost: Option<i64> = row.try_get("self_battle_cost")?;
    let net: Option<i64> = row.try_get("self_net_credits")?;
    let (Some(base), Some(gross), Some(battle_cost), Some(net)) = (base, gross, battle_cost, net) else {
        return Ok(None);
    };

    let (Ok(base), Ok(gross), Ok(battle_cost)) =
        (u64::try_from(base), u64::try_from(gross), u64::try_from(battle_cost))
    else {
        return Ok(None);
    };

    Ok(Some(RecordCredits {
        base: Credits::new(base),
        gross: Credits::new(gross),
        battle_cost: Credits::new(battle_cost),
        net: NetCredits::new(net),
    }))
}

/// The stored experience columns as one group, `None` without a usable ship
/// experience. A negative stored amount is nonsense and reads as absent.
fn row_experience(row: &sqlx::sqlite::SqliteRow) -> Result<Option<RecordExperience>, IndexError> {
    let ship: Option<i64> = row.try_get("self_ship_xp")?;
    let free: Option<i64> = row.try_get("self_free_xp")?;
    let Some(Ok(ship)) = ship.map(u64::try_from) else {
        return Ok(None);
    };

    Ok(Some(RecordExperience {
        ship: Experience::new(ship),
        free: free.and_then(|free| u64::try_from(free).ok()).map(Experience::new),
    }))
}

pub async fn arena_ids_in_source(pool: &SqlitePool, source: SourceId) -> Result<HashSet<ArenaId>, IndexError> {
    let rows: Vec<(i64,)> = sqlx::query_as("SELECT DISTINCT arena_id FROM replay_record WHERE source_id = ?1")
        .bind(source.0)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(|(a,)| ArenaId::new(a)).collect())
}

/// Absolute replay paths current enough for the startup pass to skip.
///
/// A row that [`REPARSE_RULES`] marks stale, or whose arena lacks MC from
/// `rateable_mc` (see [`record_revisions`]), stays readable, but its replay
/// file, if still on disk, is parsed and upserted once.
pub async fn record_paths_in_source(
    pool: &SqlitePool,
    source: SourceId,
    rateable_mc: Option<MatchContributionVersion>,
) -> Result<HashSet<String>, IndexError> {
    Ok(record_revisions(pool, source, rateable_mc)
        .await?
        .into_iter()
        .filter(|record| !record.is_stale())
        .map(|record| record.path)
        .collect())
}

async fn stale_paths_under(
    pool: &SqlitePool,
    source: SourceId,
    root: &Path,
    rateable_mc: Option<MatchContributionVersion>,
) -> Result<Vec<String>, IndexError> {
    Ok(record_revisions(pool, source, rateable_mc)
        .await?
        .into_iter()
        .filter(RecordRevision::is_stale)
        .map(|record| record.path)
        .filter(|path| Path::new(path).parent() == Some(root))
        .collect())
}

/// Whether a live replay directly in `root` needs the current parser to refresh it.
pub async fn has_stale_replay_records(
    pool: &SqlitePool,
    root: &Path,
    rateable_mc: Option<MatchContributionVersion>,
) -> Result<bool, IndexError> {
    let Some(source) = live_source_id(pool).await? else { return Ok(false) };
    Ok(!stale_paths_under(pool, source, root, rateable_mc).await?.is_empty())
}

/// Clears the stored MC of the arena of record (`?1` source, `?2` path) when
/// the battle is one no rating applies to. The predicate mirrors
/// `RatingScope::of_battle` as migration `020_unrated_battle_mc.sql` does: a
/// `game_type` decides, and an empty one falls back to the match group. A test
/// in `tests/index_pr_repair.rs` checks it against the classifier.
const CLEAR_UNRATED_MC_OF_RECORD: &str = "UPDATE indexed_vehicle SET mc = NULL, mc_torpedoes_observed = 0 \
     WHERE arena_id = (SELECT arena_id FROM replay_record WHERE source_id = ?1 AND replay_path = ?2) \
       AND (mc IS NOT NULL OR mc_torpedoes_observed <> 0) \
       AND arena_id IN (SELECT arena_id FROM indexed_match \
         WHERE NOT (game_type IN ('RandomBattle', 'RankedBattle', 'OldRankedBattle') \
                    OR (game_type = '' AND match_group IN ('pvp', 'ranked'))))";

/// Marks the rows under a completely scanned `root` as handled by the current
/// parser, so a replay that could not be reparsed does not start the scan again.
///
/// Under `rateable_mc` the roster rows of those replays' arenas are stamped
/// with that MC revision too, keeping whatever `mc` they hold, except in a
/// battle MC does not apply to, whose `mc` is cleared whatever the revision.
pub async fn mark_replay_records_current(
    pool: &SqlitePool,
    source: SourceId,
    root: &Path,
    rateable_mc: Option<MatchContributionVersion>,
) -> Result<(), IndexError> {
    let stale = stale_paths_under(pool, source, root, rateable_mc).await?;
    let mut tx = pool.begin().await?;
    for path in stale {
        sqlx::query(CLEAR_UNRATED_MC_OF_RECORD).bind(source.0).bind(&path).execute(&mut *tx).await?;
        if let Some(version) = rateable_mc {
            sqlx::query(
                "UPDATE indexed_vehicle SET mc_version = ?1 \
                 WHERE arena_id = (SELECT arena_id FROM replay_record WHERE source_id = ?2 AND replay_path = ?3) \
                   AND (mc_version IS NULL OR mc_version < ?1)",
            )
            .bind(i64::from(version.0))
            .bind(source.0)
            .bind(&path)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE replay_record SET index_revision = ?1 WHERE source_id = ?2 AND replay_path = ?3")
            .bind(REPLAY_INDEX_REVISION.0)
            .bind(source.0)
            .bind(path)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Row summaries for every record in `source`, keyed by replay path.
///
/// `division_id` is read through a correlated subquery on the roster keyed by
/// `self_account_id` rather than by `relation = 'self'`. `indexed_vehicle` rows
/// are shared across perspectives, so `relation` reflects whichever perspective
/// was indexed last, while `self_account_id` on the record is perspective-correct
/// by construction. The subquery form also guarantees one output row per record,
/// which a join would not.
///
/// `division_mates` and `twitch_chatters` are each filled by one additional
/// source-wide query rather than one query per row: a listing can hold
/// thousands of replays, and a per-row roster lookup would be pathological at
/// that scale.
pub async fn row_summaries_for_source(
    pool: &SqlitePool,
    source: SourceId,
) -> Result<HashMap<PathBuf, RowSummary>, IndexError> {
    let rows = sqlx::query(
        "SELECT r.replay_path, r.outcome, r.self_damage, r.self_kills, r.self_survived, r.self_pr, \
                r.self_base_credits, r.self_gross_credits, r.self_battle_cost, r.self_net_credits, \
                r.results_available, r.file_mtime, m.game_type, m.match_group, \
                (SELECT v.division_id FROM indexed_vehicle v \
                   WHERE v.arena_id = r.arena_id AND v.account_id = r.self_account_id LIMIT 1) AS division_id, \
                (SELECT v.mc FROM indexed_vehicle v \
                   WHERE v.arena_id = r.arena_id AND v.account_id = r.self_account_id LIMIT 1) AS self_mc, \
                (SELECT v.is_test_ship FROM indexed_vehicle v \
                   WHERE v.arena_id = r.arena_id AND v.account_id = r.self_account_id LIMIT 1) AS self_is_test_ship \
         FROM replay_record r JOIN indexed_match m ON m.arena_id = r.arena_id WHERE r.source_id = ?1",
    )
    .bind(source.0)
    .fetch_all(pool)
    .await?;

    let mut out = HashMap::with_capacity(rows.len());
    for row in &rows {
        let (path, summary) = row_to_row_summary(row)?;
        out.insert(path, summary);
    }

    // `sv.account_id = r.self_account_id` already excludes a NULL self_account_id
    // (a spectator recording): SQL NULL never equals anything, including another
    // NULL, so that record joins to no roster row at all rather than to every
    // NULL-account row. `sv.division_id IS NOT NULL` then drops solo players,
    // whose stored division is NULL, before the mate join runs.
    let mate_rows = sqlx::query(
        "SELECT DISTINCT r.replay_path, mate.player_name, mate.clan \
         FROM replay_record r \
         JOIN indexed_vehicle sv ON sv.arena_id = r.arena_id AND sv.account_id = r.self_account_id \
         JOIN indexed_vehicle mate ON mate.arena_id = r.arena_id AND mate.division_id = sv.division_id \
         WHERE r.source_id = ?1 \
           AND sv.division_id IS NOT NULL \
           AND mate.account_id <> 0 \
           AND mate.account_id <> r.self_account_id \
         ORDER BY r.replay_path, mate.player_name",
    )
    .bind(source.0)
    .fetch_all(pool)
    .await?;

    for row in &mate_rows {
        let path = PathBuf::from(row.try_get::<String, _>("replay_path")?);
        let player_name: String = row.try_get("player_name")?;
        let clan: String = row.try_get("clan")?;
        if let Some(summary) = out.get_mut(&path) {
            summary.division_mates.push(DivisionMate { player_name, clan });
        }
    }

    // A Twitch channel's chatter list includes the broadcaster, so the recording
    // player can match their own chat and is excluded. `IS NOT` keeps every
    // player of a spectator recording, whose self_account_id is NULL.
    let chatter_rows = sqlx::query(
        "SELECT DISTINCT r.replay_path, v.player_name, v.sniper_twitch_login \
         FROM replay_record r \
         JOIN indexed_vehicle v ON v.arena_id = r.arena_id \
         WHERE r.source_id = ?1 \
           AND v.is_stream_sniper = 1 \
           AND v.sniper_twitch_login IS NOT NULL \
           AND v.account_id IS NOT r.self_account_id \
         ORDER BY r.replay_path, v.player_name, v.sniper_twitch_login",
    )
    .bind(source.0)
    .fetch_all(pool)
    .await?;

    for row in &chatter_rows {
        let path = PathBuf::from(row.try_get::<String, _>("replay_path")?);
        let player_name: String = row.try_get("player_name")?;
        let login = TwitchLogin(row.try_get("sniper_twitch_login")?);
        if let Some(summary) = out.get_mut(&path) {
            summary.twitch_chatters.push(TwitchChatter { player_name, login });
        }
    }

    Ok(out)
}

fn row_to_row_summary(row: &sqlx::sqlite::SqliteRow) -> Result<(PathBuf, RowSummary), IndexError> {
    let outcome_str: String = row.try_get("outcome")?;
    let self_damage: Option<i64> = row.try_get("self_damage")?;
    let path = PathBuf::from(row.try_get::<String, _>("replay_path")?);
    let summary = RowSummary {
        // An unrecognised stored string means the row predates a variant we
        // know; `Unknown` renders untinted, which is the honest fallback.
        outcome: MatchOutcome::from_db_str(&outcome_str).unwrap_or(MatchOutcome::Unknown),
        // A negative stored damage is nonsense; reading it as absent beats
        // wrapping it into ~1.8e19 on the row.
        self_damage: self_damage.and_then(|d| u64::try_from(d).ok()),
        self_kills: row.try_get("self_kills")?,
        self_survived: row.try_get::<Option<bool>, _>("self_survived")?,
        self_pr: row.try_get("self_pr")?,
        self_is_test_ship: row.try_get::<Option<bool>, _>("self_is_test_ship")?,
        rating_scope: row_rating_scope(row)?,
        self_mc: row.try_get("self_mc")?,
        self_credits: row_credits(row)?,
        division_id: row.try_get("division_id")?,
        division_mates: Vec::new(),
        twitch_chatters: Vec::new(),
        results_available: row.try_get("results_available")?,
        file_mtime: row.try_get("file_mtime")?,
    };
    Ok((path, summary))
}

/// One `MatchHit` per arena. The chosen record prefers `file_mtime IS NOT NULL`
/// then most-recently indexed, so the open target points at a present file when
/// possible. Applies both match/record-level predicates and roster EXISTS predicates.
pub async fn search_matches(pool: &SqlitePool, filter: &MatchFilter) -> Result<Vec<MatchHit>, IndexError> {
    run_match_query(pool, filter, None).await
}

pub async fn recent_matches(pool: &SqlitePool, filter: &MatchFilter, limit: i64) -> Result<Vec<MatchHit>, IndexError> {
    run_match_query(pool, filter, Some(limit)).await
}

async fn run_match_query(
    pool: &SqlitePool,
    filter: &MatchFilter,
    limit: Option<i64>,
) -> Result<Vec<MatchHit>, IndexError> {
    // Pick one record per arena: prefer a file that still has an mtime, then newest indexed.
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
        "SELECT {MATCH_HIT_COLUMNS} \
         FROM indexed_match m \
         JOIN replay_record r ON r.record_id = ( \
            SELECT rr.record_id FROM replay_record rr \
            WHERE rr.arena_id = m.arena_id"
    ));
    // source scope inside the per-arena record picker
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND rr.source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push(")");
    }
    qb.push(" ORDER BY (rr.file_mtime IS NOT NULL) DESC, rr.indexed_at DESC LIMIT 1 ) WHERE 1=1");

    // match-level + record-level predicates
    if let Some(o) = filter.outcome {
        qb.push(" AND r.outcome = ").push_bind(o.as_db_str());
    }
    if let Some(ship) = filter.self_ship {
        qb.push(" AND r.self_ship_id = ").push_bind(ship.raw() as i64);
    }
    if let Some(map) = &filter.map {
        qb.push(" AND m.map = ").push_bind(map.clone());
    }
    if let Some(gt) = &filter.game_type {
        qb.push(" AND m.game_type = ").push_bind(gt.clone());
    }
    if let Some(from) = filter.date_from {
        qb.push(" AND m.timestamp >= ").push_bind(from.as_second());
    }
    if let Some(to) = filter.date_to {
        qb.push(" AND m.timestamp <= ").push_bind(to.as_second());
    }
    if let Some(min) = filter.self_damage_min {
        qb.push(" AND r.self_damage >= ").push_bind(min as i64);
    }
    if let Some(max) = filter.self_damage_max {
        qb.push(" AND r.self_damage <= ").push_bind(max as i64);
    }
    if let Some(s) = filter.self_survived {
        qb.push(" AND r.self_survived = ").push_bind(s);
    }
    push_exists_predicates(&mut qb, filter);

    qb.push(" ORDER BY m.timestamp DESC");
    if let Some(limit) = limit {
        qb.push(" LIMIT ").push_bind(limit);
    }

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter().map(row_to_match_hit).collect()
}

fn row_to_match_hit(row: &sqlx::sqlite::SqliteRow) -> Result<MatchHit, IndexError> {
    let outcome_str: String = row.try_get("outcome")?;
    let self_account: Option<i64> = row.try_get("self_account_id")?;
    let self_ship: Option<i64> = row.try_get("self_ship_id")?;
    let version_build: Option<i64> = row.try_get("version_build")?;
    let self_damage: Option<i64> = row.try_get("self_damage")?;
    Ok(MatchHit {
        arena_id: wows_core::game_types::ArenaId::new(row.try_get::<i64, _>("arena_id")?),
        timestamp: jiff::Timestamp::from_second(row.try_get::<i64, _>("timestamp")?)
            .unwrap_or(jiff::Timestamp::UNIX_EPOCH),
        map: row.try_get("map")?,
        game_mode: row.try_get("game_mode")?,
        game_mode_id: row.try_get("game_mode_id")?,
        game_type: row.try_get("game_type")?,
        match_group: row.try_get("match_group")?,
        version_build: version_build.map(|v| v as u32),
        source_id: SourceId(row.try_get::<i64, _>("source_id")?),
        outcome: MatchOutcome::from_db_str(&outcome_str).unwrap_or(MatchOutcome::Unknown),
        self_account_id: self_account.map(AccountId::from),
        self_ship_id: self_ship.map(|s| GameParamId::from(s as u64)),
        self_ship_name: row.try_get("self_ship_name")?,
        self_survived: row.try_get::<Option<bool>, _>("self_survived")?,
        self_damage: self_damage.map(|d| d as u64),
        self_kills: row.try_get("self_kills")?,
        self_pr: row.try_get("self_pr")?,
        self_mc: row.try_get("self_mc")?,
        self_credits: row_credits(row)?,
        self_experience: row_experience(row)?,
        results_available: row.try_get("results_available")?,
        replay_path: std::path::PathBuf::from(row.try_get::<String, _>("replay_path")?),
        file_mtime: row.try_get("file_mtime")?,
    })
}

fn push_exists_predicates(qb: &mut QueryBuilder<Sqlite>, filter: &MatchFilter) {
    if let Some(species) = &filter.species {
        qb.push(" AND EXISTS (SELECT 1 FROM indexed_vehicle v WHERE v.arena_id = m.arena_id AND v.relation = ")
            .push_bind(VehicleRelation::SelfPlayer.as_db_str())
            .push(" AND v.species = ")
            .push_bind(species.clone())
            .push(")");
    }
    if let Some(tier) = filter.tier {
        qb.push(" AND EXISTS (SELECT 1 FROM indexed_vehicle v WHERE v.arena_id = m.arena_id AND v.relation = ")
            .push_bind(VehicleRelation::SelfPlayer.as_db_str())
            .push(" AND v.tier = ")
            .push_bind(tier as i64)
            .push(")");
    }
    if let Some(acct) = filter.player_present {
        qb.push(" AND EXISTS (SELECT 1 FROM indexed_vehicle v WHERE v.arena_id = m.arena_id AND v.account_id = ")
            .push_bind(acct.raw())
            .push(")");
    }
    if let Some(ship) = filter.enemy_ship {
        qb.push(" AND EXISTS (SELECT 1 FROM indexed_vehicle v WHERE v.arena_id = m.arena_id AND v.relation = ")
            .push_bind(VehicleRelation::Enemy.as_db_str())
            .push(" AND v.ship_id = ")
            .push_bind(ship.raw() as i64)
            .push(")");
    }
}

pub async fn matches_with_player(
    pool: &SqlitePool,
    account: AccountId,
    filter: &MatchFilter,
) -> Result<Vec<MatchHit>, IndexError> {
    let mut f = filter.clone();
    f.player_present = Some(account);
    search_matches(pool, &f).await
}

pub async fn matches_with_ship(
    pool: &SqlitePool,
    ship: GameParamId,
    relation: Option<super::rows::VehicleRelation>,
    filter: &MatchFilter,
) -> Result<Vec<MatchHit>, IndexError> {
    // Reuse search_matches for all shared predicates, then require the ship in the
    // requested relation (or any relation) via arena membership in the roster.
    let arenas: Vec<(i64,)> = {
        let mut qb: QueryBuilder<Sqlite> =
            QueryBuilder::new("SELECT DISTINCT arena_id FROM indexed_vehicle WHERE ship_id = ");
        qb.push_bind(ship.raw() as i64);
        if let Some(rel) = relation {
            qb.push(" AND relation = ").push_bind(rel.as_db_str());
        }
        qb.build_query_as().fetch_all(pool).await?
    };
    let allowed: std::collections::HashSet<i64> = arenas.into_iter().map(|(a,)| a).collect();
    let hits = search_matches(pool, filter).await?;
    Ok(hits.into_iter().filter(|h| allowed.contains(&h.arena_id.raw())).collect())
}

/// Distinct non-bot players across the index, most-encountered first.
/// `filter.source_ids` scopes to groups; other filter fields are ignored here.
/// Distinct players across the index, with how often each was met.
///
/// Honours `source_ids` and the `date_from`/`date_to` range; the remaining
/// filter fields are ignored here. The date range matters: without one this
/// walks every indexed battle, which on a large index is seconds of work and
/// hundreds of thousands of rows.
pub async fn distinct_players(pool: &SqlitePool, filter: &MatchFilter) -> Result<Vec<PlayerFacet>, IndexError> {
    // latest name = name from the vehicle row in the most recent match for that account.
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT v.account_id, \
                (SELECT v2.player_name FROM indexed_vehicle v2 JOIN indexed_match m2 ON m2.arena_id = v2.arena_id \
                   WHERE v2.account_id = v.account_id ORDER BY m2.timestamp DESC LIMIT 1) AS latest_name, \
                (SELECT v3.clan FROM indexed_vehicle v3 JOIN indexed_match m3 ON m3.arena_id = v3.arena_id \
                   WHERE v3.account_id = v.account_id ORDER BY m3.timestamp DESC LIMIT 1) AS clan, \
                COUNT(DISTINCT v.arena_id) AS match_count \
         FROM indexed_vehicle v WHERE v.account_id <> 0",
    );
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND v.arena_id IN (SELECT arena_id FROM replay_record WHERE source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push("))");
    }
    if filter.date_from.is_some() || filter.date_to.is_some() {
        qb.push(" AND v.arena_id IN (SELECT arena_id FROM indexed_match WHERE 1=1");
        if let Some(from) = filter.date_from {
            qb.push(" AND timestamp >= ").push_bind(from.as_second());
        }
        if let Some(to) = filter.date_to {
            qb.push(" AND timestamp <= ").push_bind(to.as_second());
        }
        qb.push(")");
    }
    qb.push(" GROUP BY v.account_id ORDER BY match_count DESC");

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| {
            Ok(PlayerFacet {
                account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
                latest_name: row.try_get::<Option<String>, _>("latest_name")?.unwrap_or_default(),
                clan: row.try_get::<Option<String>, _>("clan")?.unwrap_or_default(),
                match_count: row.try_get("match_count")?,
            })
        })
        .collect()
}

/// The accounts among `names` the index has ever seen, keyed by the name
/// matched, lower-cased.
///
/// Answers "have I met this player before" for a roster in hand. Scoped to
/// the names asked about rather than walking the whole index, which on a
/// large one is hundreds of thousands of rows for a question about two dozen
/// people. An empty `names` asks nothing and queries nothing.
pub async fn accounts_named(pool: &SqlitePool, names: &[String]) -> Result<HashMap<String, AccountId>, IndexError> {
    if names.is_empty() {
        return Ok(HashMap::new());
    }

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT DISTINCT v.account_id, v.player_name FROM indexed_vehicle v          WHERE v.account_id <> 0 AND v.player_name COLLATE NOCASE IN (",
    );
    let mut sep = qb.separated(", ");
    for name in names {
        sep.push_bind(name.clone());
    }
    qb.push(")");

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| {
            let name: String = row.try_get("player_name")?;
            Ok((name.to_lowercase(), AccountId::from(row.try_get::<i64, _>("account_id")?)))
        })
        .collect()
}

/// Distinct self-perspective account ids across the index (`replay_record.self_account_id`).
/// `filter.source_ids` scopes to groups; other filter fields are ignored here.
pub async fn self_account_ids(pool: &SqlitePool, filter: &MatchFilter) -> Result<HashSet<AccountId>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> =
        QueryBuilder::new("SELECT DISTINCT self_account_id FROM replay_record WHERE self_account_id IS NOT NULL");
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push(")");
    }

    let rows: Vec<(i64,)> = qb.build_query_as().fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(a,)| AccountId::from(a)).collect())
}

/// The battles in which each account was matched to a Twitch chat login
/// (`is_stream_sniper = 1`), keyed by account.
///
/// Honours `source_ids` and the `date_from`/`date_to` range the same way
/// [`distinct_players`] does; the remaining filter fields are ignored here.
/// The recording accounts are left out: chat lists include the broadcaster,
/// who is then matched against their own name. A flag stored without its
/// login is left out too, so every account returned has a login to name.
pub async fn twitch_sightings(
    pool: &SqlitePool,
    filter: &MatchFilter,
) -> Result<HashMap<AccountId, TwitchSightings>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("");
    push_twitch_sightings(&mut qb, filter);

    let rows = qb.build().fetch_all(pool).await?;
    let mut seen: HashMap<AccountId, (HashSet<ArenaId>, BTreeSet<TwitchLogin>)> = HashMap::new();
    for row in &rows {
        let account = AccountId::from(row.try_get::<i64, _>("account_id")?);
        let arena = ArenaId::new(row.try_get::<i64, _>("arena_id")?);
        let login = TwitchLogin(row.try_get("sniper_twitch_login")?);
        let (arenas, logins) = seen.entry(account).or_default();
        arenas.insert(arena);
        logins.insert(login);
    }

    Ok(seen
        .into_iter()
        .map(|(account, (arenas, logins))| {
            (account, TwitchSightings { battles: arenas.len(), logins: logins.into_iter().collect() })
        })
        .collect())
}

/// The [`twitch_sightings`] select. Its flag predicates are those of the
/// partial index `idx_vehicle_twitch`, which SQLite uses only while they match.
fn push_twitch_sightings(qb: &mut QueryBuilder<Sqlite>, filter: &MatchFilter) {
    qb.push(
        "SELECT DISTINCT v.account_id, v.arena_id, v.sniper_twitch_login FROM indexed_vehicle v \
          WHERE v.is_stream_sniper = 1 AND v.sniper_twitch_login IS NOT NULL AND v.account_id <> 0 \
            AND v.account_id NOT IN \
                (SELECT self_account_id FROM replay_record WHERE self_account_id IS NOT NULL)",
    );
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND v.arena_id IN (SELECT arena_id FROM replay_record WHERE source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push("))");
    }
    if filter.date_from.is_some() || filter.date_to.is_some() {
        qb.push(" AND v.arena_id IN (SELECT arena_id FROM indexed_match WHERE 1=1");
        if let Some(from) = filter.date_from {
            qb.push(" AND timestamp >= ").push_bind(from.as_second());
        }
        if let Some(to) = filter.date_to {
            qb.push(" AND timestamp <= ").push_bind(to.as_second());
        }
        qb.push(")");
    }
}

/// The battles other than the one that started at `excluding_battle_at` in
/// which each of `accounts` was matched to a Twitch chat login, all-time.
///
/// Reads the matches the index made from replays and the ones recorded while
/// a battle was live; a battle in both counts once, named by its start time.
/// A recording account is left out of the battles it recorded, where chat
/// lists the broadcaster and matches them against their own name, and kept
/// where it was another account's opponent. The live writer never records
/// the recording player. Account 0 and flags stored without a login are left
/// out. An empty `accounts` asks nothing and queries nothing.
pub async fn twitch_history(
    pool: &SqlitePool,
    accounts: &[AccountId],
    excluding_battle_at: Timestamp,
) -> Result<HashMap<AccountId, TwitchHistory>, IndexError> {
    if accounts.is_empty() {
        return Ok(HashMap::new());
    }

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("");
    push_twitch_history(&mut qb, accounts, excluding_battle_at);

    let rows = qb.build().fetch_all(pool).await?;
    let mut seen: HashMap<AccountId, (BTreeSet<Timestamp>, BTreeSet<TwitchLogin>)> = HashMap::new();
    for row in &rows {
        let second = row.try_get::<i64, _>("battle_at")?;
        let Ok(battle_at) = Timestamp::from_second(second) else {
            tracing::warn!("a Twitch match at second {second} is not a timestamp; skipping it");
            continue;
        };
        let account = AccountId::from(row.try_get::<i64, _>("account_id")?);
        let (battles, logins) = seen.entry(account).or_default();
        battles.insert(battle_at);
        logins.insert(TwitchLogin(row.try_get("login")?));
    }

    Ok(seen
        .into_iter()
        .filter_map(|(account, (battles, logins))| {
            let last_seen = *battles.last()?;
            Some((account, TwitchHistory { battles: battles.len(), logins: logins.into_iter().collect(), last_seen }))
        })
        .collect())
}

/// The [`twitch_history`] select. The roster side keeps the predicates of the
/// partial index `idx_vehicle_twitch`, as [`push_twitch_sightings`] does.
fn push_twitch_history(qb: &mut QueryBuilder<Sqlite>, accounts: &[AccountId], excluding_battle_at: Timestamp) {
    qb.push(
        "SELECT v.account_id, v.sniper_twitch_login AS login, m.timestamp AS battle_at \
           FROM indexed_vehicle v JOIN indexed_match m ON m.arena_id = v.arena_id \
          WHERE v.is_stream_sniper = 1 AND v.sniper_twitch_login IS NOT NULL AND v.account_id <> 0 \
            AND NOT EXISTS (SELECT 1 FROM replay_record r \
                             WHERE r.arena_id = v.arena_id AND r.self_account_id = v.account_id)",
    );
    push_account_list(qb, "v.account_id", accounts);
    qb.push(" AND m.timestamp <> ").push_bind(excluding_battle_at.as_second());

    qb.push(" UNION SELECT d.account_id, d.login, d.battle_at FROM twitch_detection d WHERE d.account_id <> 0");
    push_account_list(qb, "d.account_id", accounts);
    qb.push(" AND d.battle_at <> ").push_bind(excluding_battle_at.as_second());
}

/// ` AND <column> IN (<accounts>)`, each account bound.
fn push_account_list(qb: &mut QueryBuilder<Sqlite>, column: &str, accounts: &[AccountId]) {
    qb.push(format!(" AND {column} IN ("));
    let mut sep = qb.separated(", ");
    for account in accounts {
        sep.push_bind(account.raw());
    }
    qb.push(")");
}

/// The encounters in which an account shared a division with the replay's self
/// player, one row per (account, match).
///
/// Per encounter, not per account: an account that divisioned with you in one
/// match and fought you in another is only returned for the first.
/// `indexed_vehicle.division_id` is NULL for a player who is not in a division,
/// so a NULL on either side never pairs, and the writer stores NULL rather than
/// 0 for "no division". The self account of the record is never returned.
///
/// `filter.source_ids` scopes to groups; other filter fields are ignored here.
pub async fn division_mate_encounters(
    pool: &SqlitePool,
    filter: &MatchFilter,
) -> Result<Vec<DivisionMateEncounter>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT DISTINCT mate.account_id, r.arena_id, m.timestamp \
           FROM replay_record r \
           JOIN indexed_match m ON m.arena_id = r.arena_id \
           JOIN indexed_vehicle me ON me.arena_id = r.arena_id AND me.account_id = r.self_account_id \
           JOIN indexed_vehicle mate ON mate.arena_id = r.arena_id AND mate.division_id = me.division_id \
          WHERE r.self_account_id IS NOT NULL AND me.division_id IS NOT NULL \
            AND mate.account_id <> 0 AND mate.account_id <> r.self_account_id",
    );
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND r.source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push(")");
    }

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| {
            Ok(DivisionMateEncounter {
                account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
                arena_id: ArenaId::new(row.try_get::<i64, _>("arena_id")?),
                // Matches how `matches_with_player` degrades an unrepresentable
                // stored second; `IndexError` has no timestamp variant.
                timestamp: jiff::Timestamp::from_second(row.try_get::<i64, _>("timestamp")?)
                    .unwrap_or(jiff::Timestamp::UNIX_EPOCH),
            })
        })
        .collect()
}

/// Every battle the index holds a replay of, once per account met in it.
///
/// The recording accounts are left out: a replay's own player is in every battle
/// it recorded and is not someone that player met. A row whose stored second is
/// not a timestamp is skipped, since no key could record it.
pub async fn player_encounters(pool: &SqlitePool) -> Result<Vec<PlayerEncounter>, IndexError> {
    let rows = sqlx::query(
        "SELECT DISTINCT v.account_id, v.arena_id, m.timestamp, v.player_name, v.clan \
           FROM indexed_vehicle v \
           JOIN indexed_match m ON m.arena_id = v.arena_id \
          WHERE v.account_id <> 0 \
            AND EXISTS (SELECT 1 FROM replay_record r WHERE r.arena_id = v.arena_id) \
            AND v.account_id NOT IN \
                (SELECT self_account_id FROM replay_record WHERE self_account_id IS NOT NULL)",
    )
    .fetch_all(pool)
    .await?;

    let mut encounters = Vec::with_capacity(rows.len());
    for row in rows {
        let second = row.try_get::<i64, _>("timestamp")?;
        let Ok(timestamp) = Timestamp::from_second(second) else {
            tracing::warn!("an indexed match at second {second} is not a timestamp; skipping it");
            continue;
        };
        encounters.push(PlayerEncounter {
            account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
            arena_id: ArenaId::new(row.try_get::<i64, _>("arena_id")?),
            timestamp,
            name: row.try_get("player_name")?,
            clan: row.try_get("clan")?,
        });
    }

    Ok(encounters)
}

/// Encounters whose clan at the time differs from the account's latest clan.
/// Only the differences, so the result stays small on a large index: most
/// accounts never changed clan.
pub async fn clan_history_corrections(
    pool: &SqlitePool,
    filter: &MatchFilter,
) -> Result<Vec<ClanCorrection>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "WITH latest AS ( \
           SELECT v.account_id AS account_id, \
                  (SELECT v2.clan FROM indexed_vehicle v2 \
                     JOIN indexed_match m2 ON m2.arena_id = v2.arena_id \
                    WHERE v2.account_id = v.account_id \
                    ORDER BY m2.timestamp DESC LIMIT 1) AS clan \
             FROM indexed_vehicle v WHERE v.account_id <> 0 GROUP BY v.account_id \
         ) \
         SELECT v.account_id, v.arena_id, m.timestamp, v.clan \
           FROM indexed_vehicle v \
           JOIN indexed_match m ON m.arena_id = v.arena_id \
           JOIN latest l ON l.account_id = v.account_id \
          WHERE v.account_id <> 0 AND v.clan <> l.clan",
    );
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND v.arena_id IN (SELECT arena_id FROM replay_record WHERE source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push("))");
    }

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| {
            Ok(ClanCorrection {
                account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
                arena_id: ArenaId::new(row.try_get::<i64, _>("arena_id")?),
                // Matches how `matches_with_player` degrades an unrepresentable
                // stored second; `IndexError` has no timestamp variant.
                timestamp: jiff::Timestamp::from_second(row.try_get::<i64, _>("timestamp")?)
                    .unwrap_or(jiff::Timestamp::UNIX_EPOCH),
                // `indexed_vehicle.clan` is NOT NULL and selected directly, so
                // reading it as nullable would only map an impossible NULL onto
                // a clanless player.
                clan: row.try_get::<String, _>("clan")?,
            })
        })
        .collect()
}

/// Ships the user has played (from `replay_record.self_ship_id`), most-played first.
pub async fn distinct_self_ships(pool: &SqlitePool, filter: &MatchFilter) -> Result<Vec<ShipFacet>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT r.self_ship_id AS ship_id, \
                (SELECT v.ship_name FROM indexed_vehicle v WHERE v.ship_id = r.self_ship_id LIMIT 1) AS ship_name, \
                COUNT(DISTINCT r.arena_id) AS match_count \
         FROM replay_record r WHERE r.self_ship_id IS NOT NULL",
    );
    if let Some(sources) = &filter.source_ids {
        qb.push(" AND r.source_id IN (");
        let mut sep = qb.separated(", ");
        for s in sources {
            sep.push_bind(s.0);
        }
        qb.push(")");
    }
    qb.push(" GROUP BY r.self_ship_id ORDER BY match_count DESC");

    let rows = qb.build().fetch_all(pool).await?;
    rows.iter()
        .map(|row| {
            Ok(ShipFacet {
                ship_id: GameParamId::from(row.try_get::<i64, _>("ship_id")? as u64),
                ship_name: row.try_get::<Option<String>, _>("ship_name")?.unwrap_or_default(),
                match_count: row.try_get("match_count")?,
            })
        })
        .collect()
}

/// The account's most-recent `player_name`, or `None` if the account is unknown to the index.
pub async fn player_name(pool: &SqlitePool, account: AccountId) -> Result<Option<String>, IndexError> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT v.player_name FROM indexed_vehicle v JOIN indexed_match m ON m.arena_id = v.arena_id \
         WHERE v.account_id = ?1 ORDER BY m.timestamp DESC LIMIT 1",
    )
    .bind(account.raw())
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(name,)| name))
}

/// Any `indexed_vehicle.ship_name` recorded for `ship`, or `None` if the ship is unknown to the index.
pub async fn ship_name(pool: &SqlitePool, ship: GameParamId) -> Result<Option<String>, IndexError> {
    let row: Option<(String,)> = sqlx::query_as("SELECT ship_name FROM indexed_vehicle WHERE ship_id = ?1 LIMIT 1")
        .bind(ship.raw() as i64)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(|(name,)| name))
}

/// Every roster row of `arena`, allies before enemies and each side by ship index.
pub async fn roster(pool: &SqlitePool, arena: ArenaId) -> Result<Vec<IndexedVehicleRow>, IndexError> {
    let rows = sqlx::query(
        "SELECT arena_id, account_id, player_name, clan, realm, ship_id, ship_index, ship_name, nation, species, \
         tier, relation, division_id, survived, damage, kills, spotting, potential, received, pr, mc, mc_version, \
         mc_torpedoes_observed, planes_killed, anti_air_damage, is_test_ship, disconnected, is_stream_sniper, \
         sniper_twitch_login \
         FROM indexed_vehicle WHERE arena_id = ?1 \
         ORDER BY relation = 'enemy', ship_index, player_name",
    )
    .bind(arena.raw())
    .fetch_all(pool)
    .await?;

    rows.iter().map(row_to_vehicle).collect()
}

/// The replay file of `arena`'s record, chosen as the searches choose it: a record whose file was
/// seen on disk first, then the most recently indexed.
pub async fn replay_path_for_arena(pool: &SqlitePool, arena: ArenaId) -> Result<Option<PathBuf>, IndexError> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT replay_path FROM replay_record WHERE arena_id = ?1 \
         ORDER BY (file_mtime IS NOT NULL) DESC, indexed_at DESC LIMIT 1",
    )
    .bind(arena.raw())
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(path,)| PathBuf::from(path)))
}

/// `arena`'s match as the searches list it, its record chosen as they choose it. `None` when the
/// index holds no such match.
pub async fn match_hit(pool: &SqlitePool, arena: ArenaId) -> Result<Option<MatchHit>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
        "SELECT {MATCH_HIT_COLUMNS} \
         FROM indexed_match m \
         JOIN replay_record r ON r.record_id = ( \
            SELECT rr.record_id FROM replay_record rr \
            WHERE rr.arena_id = m.arena_id \
            ORDER BY (rr.file_mtime IS NOT NULL) DESC, rr.indexed_at DESC LIMIT 1 ) \
         WHERE m.arena_id = "
    ));
    qb.push_bind(arena.raw());
    let row = qb.build().fetch_optional(pool).await?;

    row.as_ref().map(row_to_match_hit).transpose()
}

fn row_to_vehicle(row: &sqlx::sqlite::SqliteRow) -> Result<IndexedVehicleRow, IndexError> {
    let relation: String = row.try_get("relation")?;
    let Some(relation) = VehicleRelation::from_db_str(&relation) else {
        return Err(IndexError::UnknownRelation { value: relation });
    };
    // Stored from u64 and u32 values, so a negative or oversized value is a corrupt row; read as
    // absent rather than wrapped.
    let unsigned = |column: &str| -> Result<Option<u64>, IndexError> {
        Ok(row.try_get::<Option<i64>, _>(column)?.and_then(|value| u64::try_from(value).ok()))
    };

    Ok(IndexedVehicleRow {
        arena_id: ArenaId::new(row.try_get::<i64, _>("arena_id")?),
        account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
        player_name: row.try_get("player_name")?,
        clan: row.try_get("clan")?,
        realm: row.try_get("realm")?,
        ship_id: GameParamId::from(row.try_get::<i64, _>("ship_id")? as u64),
        ship_index: row.try_get("ship_index")?,
        ship_name: row.try_get("ship_name")?,
        nation: row.try_get("nation")?,
        species: row.try_get("species")?,
        tier: row.try_get::<i64, _>("tier")? as u32,
        relation,
        division_id: row.try_get("division_id")?,
        survived: row.try_get("survived")?,
        damage: unsigned("damage")?,
        kills: row.try_get("kills")?,
        spotting: unsigned("spotting")?,
        potential: unsigned("potential")?,
        received: unsigned("received")?,
        planes_killed: unsigned("planes_killed")?,
        anti_air_damage: unsigned("anti_air_damage")?,
        pr: row.try_get("pr")?,
        mc: row.try_get("mc")?,
        mc_version: row
            .try_get::<Option<i64>, _>("mc_version")?
            .and_then(|value| u32::try_from(value).ok())
            .map(MatchContributionVersion),
        mc_torpedoes_observed: row.try_get("mc_torpedoes_observed")?,
        is_test_ship: row.try_get("is_test_ship")?,
        disconnected: row.try_get("disconnected")?,
        is_stream_sniper: row.try_get("is_stream_sniper")?,
        sniper_twitch_login: row.try_get("sniper_twitch_login")?,
    })
}

/// Bounded, case-insensitive player search for the cascading palette: non-bot accounts
/// whose latest name contains `needle`, ranked by match count, capped at `limit`.
/// An empty `needle` matches everything, so this also serves as "top players by count".
pub async fn search_players(pool: &SqlitePool, needle: &str, limit: i64) -> Result<Vec<PlayerFacet>, IndexError> {
    let rows: Vec<(i64, Option<String>, Option<String>, i64)> = sqlx::query_as(
        "SELECT v.account_id, \
                (SELECT v2.player_name FROM indexed_vehicle v2 JOIN indexed_match m2 ON m2.arena_id = v2.arena_id \
                   WHERE v2.account_id = v.account_id ORDER BY m2.timestamp DESC LIMIT 1) AS latest_name, \
                (SELECT v3.clan FROM indexed_vehicle v3 JOIN indexed_match m3 ON m3.arena_id = v3.arena_id \
                   WHERE v3.account_id = v.account_id ORDER BY m3.timestamp DESC LIMIT 1) AS clan, \
                COUNT(DISTINCT v.arena_id) AS match_count \
         FROM indexed_vehicle v \
         WHERE v.account_id <> 0 AND LOWER(v.player_name) LIKE '%' || LOWER(?1) || '%' \
         GROUP BY v.account_id ORDER BY match_count DESC LIMIT ?2",
    )
    .bind(needle)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, clan, count)| PlayerFacet {
            account_id: AccountId::from(id),
            latest_name: name.unwrap_or_default(),
            clan: clan.unwrap_or_default(),
            match_count: count,
        })
        .collect())
}

/// Bounded, case-insensitive ship search over the whole roster: every ship that
/// has appeared in an indexed match, whichever side played it, ranked by how
/// often it appears. Distinct from `search_self_ships`, which is scoped to the
/// ships the user played and so cannot answer an `enemy.ship:` lookup.
pub async fn search_ships(pool: &SqlitePool, needle: &str, limit: i64) -> Result<Vec<ShipFacet>, IndexError> {
    let rows: Vec<(i64, Option<String>, i64)> = sqlx::query_as(
        "SELECT v.ship_id, MAX(v.ship_name) AS ship_name, COUNT(DISTINCT v.arena_id) AS match_count \
         FROM indexed_vehicle v \
         WHERE LOWER(v.ship_name) LIKE '%' || LOWER(?1) || '%' \
         GROUP BY v.ship_id ORDER BY match_count DESC LIMIT ?2",
    )
    .bind(needle)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, count)| ShipFacet {
            ship_id: GameParamId::from(id as u64),
            ship_name: name.unwrap_or_default(),
            match_count: count,
        })
        .collect())
}

/// Every non-bot player the index has seen, most-met first, with each name
/// they were seen under.
///
/// Unfiltered so that the caller can rank names by its own matching before
/// it caps the list. One pass over the roster; sorting it in SQL as well
/// would cost more than the grouping below.
pub async fn named_players(pool: &SqlitePool) -> Result<Vec<NamedPlayer>, IndexError> {
    struct Seen {
        name: String,
        clan: String,
        match_count: i64,
        last_seen: i64,
    }

    let rows: Vec<(i64, String, String, i64, i64)> = sqlx::query_as(
        "SELECT v.account_id, v.player_name, v.clan, COUNT(DISTINCT v.arena_id), MAX(m.timestamp) \
         FROM indexed_vehicle v JOIN indexed_match m ON m.arena_id = v.arena_id \
         WHERE v.account_id <> 0 GROUP BY v.account_id, v.player_name, v.clan",
    )
    .fetch_all(pool)
    .await?;

    let mut by_account: HashMap<i64, Vec<Seen>> = HashMap::new();
    for (account, name, clan, match_count, last_seen) in rows {
        by_account.entry(account).or_default().push(Seen { name, clan, match_count, last_seen });
    }

    let mut players: Vec<NamedPlayer> = by_account
        .into_iter()
        .filter_map(|(account, mut seen)| {
            seen.sort_by_key(|seen| std::cmp::Reverse(seen.last_seen));
            // An account is in one row per battle, so the per-name counts are
            // disjoint and sum to the account's.
            let match_count = seen.iter().map(|seen| seen.match_count).sum();
            let mut names: Vec<String> = Vec::with_capacity(seen.len());
            for seen in &seen {
                if !names.contains(&seen.name) {
                    names.push(seen.name.clone());
                }
            }
            let latest = seen.into_iter().next()?;

            Some(NamedPlayer {
                facet: PlayerFacet {
                    account_id: AccountId::from(account),
                    latest_name: latest.name,
                    clan: latest.clan,
                    match_count,
                },
                names,
            })
        })
        .collect();
    players.sort_by_key(|player| (std::cmp::Reverse(player.facet.match_count), player.facet.account_id.raw()));

    Ok(players)
}

/// Every ship the index has seen on either side, most-played first.
pub async fn distinct_ships(pool: &SqlitePool) -> Result<Vec<ShipFacet>, IndexError> {
    let rows: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT v.ship_id, MAX(v.ship_name), COUNT(DISTINCT v.arena_id) AS match_count \
         FROM indexed_vehicle v GROUP BY v.ship_id ORDER BY match_count DESC, v.ship_id",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(id, ship_name, match_count)| ShipFacet { ship_id: GameParamId::from(id as u64), ship_name, match_count })
        .collect())
}

/// The map names the index has seen, most-played first, capped at `limit`.
///
/// `indexed_match.map` holds the localized display name the replay reported, so
/// these are already the names the user reads.
pub async fn distinct_maps(pool: &SqlitePool, limit: i64) -> Result<Vec<String>, IndexError> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT map, COUNT(*) AS match_count FROM indexed_match WHERE map <> '' \
         GROUP BY map ORDER BY match_count DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(map, _)| map).collect())
}

/// How many indexed matches have no numeric game mode recorded.
///
/// `game_mode_id` is only ever filled at index time (see [`upsert_match`]), and
/// the column has no backfill: a match indexed before it existed keeps
/// `game_mode_id` NULL until that arena is re-indexed. The count exists so the
/// search UI can tell a user why a `game-mode` filter is missing rows their
/// old free-text search used to find, rather than let it look like the filter
/// simply does not work.
pub async fn matches_missing_game_mode_count(pool: &SqlitePool) -> Result<i64, IndexError> {
    let row: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM indexed_match WHERE game_mode_id IS NULL").fetch_one(pool).await?;
    Ok(row.0)
}

/// Bounded, case-insensitive self-ship search for the cascading palette: ships the
/// user has played whose name contains `needle`, ranked by match count, capped at `limit`.
pub async fn search_self_ships(pool: &SqlitePool, needle: &str, limit: i64) -> Result<Vec<ShipFacet>, IndexError> {
    let rows: Vec<(i64, Option<String>, i64)> = sqlx::query_as(
        "SELECT r.self_ship_id AS ship_id, \
                (SELECT v.ship_name FROM indexed_vehicle v WHERE v.ship_id = r.self_ship_id LIMIT 1) AS ship_name, \
                COUNT(DISTINCT r.arena_id) AS match_count \
         FROM replay_record r \
         WHERE r.self_ship_id IS NOT NULL AND LOWER( \
                (SELECT v.ship_name FROM indexed_vehicle v WHERE v.ship_id = r.self_ship_id LIMIT 1) \
              ) LIKE '%' || LOWER(?1) || '%' \
         GROUP BY r.self_ship_id ORDER BY match_count DESC LIMIT ?2",
    )
    .bind(needle)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, count)| ShipFacet {
            ship_id: GameParamId::from(id as u64),
            ship_name: name.unwrap_or_default(),
            match_count: count,
        })
        .collect())
}

/// A results-table column a search can be ordered by.
///
/// Every variant names a stored column, or a `CASE` over one, so an ordering
/// built from it runs inside the query. A displayed column the table composes
/// in Rust has no variant here, because no expression over this schema
/// reproduces the order its cells read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortColumn {
    Date,
    Map,
    Mode,
    Outcome,
    Damage,
    Kills,
    Pr,
    /// The perspective player's match contribution, read off their roster row.
    Mc,
}

impl SortColumn {
    /// Every column a header may offer.
    pub const ALL: [SortColumn; 8] = [
        SortColumn::Date,
        SortColumn::Map,
        SortColumn::Mode,
        SortColumn::Outcome,
        SortColumn::Damage,
        SortColumn::Kills,
        SortColumn::Pr,
        SortColumn::Mc,
    ];

    /// The expression the rows are ordered on, qualified by the aliases the
    /// search query uses (`m` for `indexed_match`, `r` for `replay_record`).
    /// Picked by a closed match on the enum, never built from user text.
    fn order_key(self) -> &'static str {
        match self {
            SortColumn::Date => "m.timestamp",
            SortColumn::Map => "m.map",
            SortColumn::Mode => "m.game_mode",
            // `outcome` stores a word, so ordering the column itself would run
            // draw, loss, unknown, win. Ranking it makes descending read
            // best-first, the direction damage and PR already read in.
            SortColumn::Outcome => "CASE r.outcome WHEN 'win' THEN 3 WHEN 'draw' THEN 2 WHEN 'loss' THEN 1 ELSE 0 END",
            SortColumn::Damage => "r.self_damage",
            SortColumn::Kills => "r.self_kills",
            SortColumn::Pr => "r.self_pr",
            SortColumn::Mc => {
                "(SELECT v.mc FROM indexed_vehicle v \
                  WHERE v.arena_id = m.arena_id AND v.account_id = r.self_account_id LIMIT 1)"
            }
        }
    }

    /// Whether the underlying column is nullable, so the ordering has to say
    /// where a NULL goes rather than take SQLite's default.
    fn is_nullable(self) -> bool {
        match self {
            SortColumn::Damage | SortColumn::Kills | SortColumn::Pr | SortColumn::Mc => true,
            SortColumn::Date | SortColumn::Map | SortColumn::Mode | SortColumn::Outcome => false,
        }
    }

    /// Which way a first click on this column sorts. Text reads A to Z; a
    /// date, a count, or a rating reads newest or largest first, which is what
    /// someone clicking "Damage" is looking for.
    pub fn default_direction(self) -> SortDirection {
        match self {
            SortColumn::Map | SortColumn::Mode => SortDirection::Ascending,
            SortColumn::Date
            | SortColumn::Outcome
            | SortColumn::Damage
            | SortColumn::Kills
            | SortColumn::Pr
            | SortColumn::Mc => SortDirection::Descending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn reversed(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }

    fn keyword(self) -> &'static str {
        match self {
            SortDirection::Ascending => "ASC",
            SortDirection::Descending => "DESC",
        }
    }
}

/// The order a search returns its rows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    pub column: SortColumn,
    pub direction: SortDirection,
}

/// Newest match first, which is what the results table opens on.
impl Default for SortSpec {
    fn default() -> Self {
        SortSpec { column: SortColumn::Date, direction: SortDirection::Descending }
    }
}

impl SortSpec {
    /// The sort a click on `column`'s header produces: a click on any other
    /// column starts it at its own natural direction, a second click reverses
    /// it, and a third puts the results back in the order they opened in.
    ///
    /// The third state is what lets a reader undo a sort without having to know
    /// which column the results are sorted by to begin with.
    pub fn after_click(self, column: SortColumn) -> Self {
        if self.column != column {
            return SortSpec { column, direction: column.default_direction() };
        }
        if self.direction == column.default_direction() {
            SortSpec { column, direction: self.direction.reversed() }
        } else {
            SortSpec::default()
        }
    }
}

/// The `ORDER BY` clause a search appends, leading space included.
///
/// A NULL sorts last whichever way the user sorted: an unrecorded damage or
/// rating is not the best result ascending and the worst descending, it is
/// simply absent, and a leaderboard that put it at the top would be read as the
/// answer to the question. That is spelled out as a leading `IS NULL` key
/// rather than with a `NULLS LAST` keyword so the clause does not depend on the
/// bundled SQLite being 3.30 or newer.
///
/// `m.arena_id` closes every ordering, so rows tied on the chosen key keep one
/// fixed order between two runs of the same query instead of shuffling.
pub fn sql_for_sort(column: SortColumn, direction: SortDirection) -> String {
    let key = column.order_key();
    let mut sql = String::from(" ORDER BY ");
    if column.is_nullable() {
        sql.push_str(&format!("({key} IS NULL) ASC, "));
    }
    sql.push_str(key);
    sql.push(' ');
    sql.push_str(direction.keyword());
    if column != SortColumn::Date {
        sql.push_str(", m.timestamp DESC");
    }
    sql.push_str(", m.arena_id DESC");
    sql
}

/// Each match with the one record that speaks for it: of the records of an
/// arena, one with a modification time before one without, then the newest
/// indexed.
const MATCH_WITH_RECORD: &str = "FROM indexed_match m \
     JOIN replay_record r ON r.record_id = ( \
        SELECT rr.record_id FROM replay_record rr WHERE rr.arena_id = m.arena_id \
        ORDER BY (rr.file_mtime IS NOT NULL) DESC, rr.indexed_at DESC LIMIT 1 )";

/// Run a query built from the AST. Uses the same per-arena record picker and
/// the same row mapping as `run_match_query`.
///
/// `sort` is applied as the query's own `ORDER BY`, not to the rows that came
/// back. The two are not the same answer: this fetches `limit + 1` rows so the
/// caller can distinguish "exactly `limit` results" from "at least `limit`",
/// and re-ordering that page would give the first `limit` rows by the query's
/// order re-arranged, rather than the first `limit` by the column the user
/// picked.
pub async fn search_by_ast(
    pool: &SqlitePool,
    expr: &MatchExpr,
    ctx: &CompileCtx<'_>,
    limit: i64,
    sort: SortSpec,
) -> Result<Vec<MatchHit>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> =
        QueryBuilder::new(format!("SELECT {MATCH_HIT_COLUMNS} {MATCH_WITH_RECORD} WHERE "));
    push_match_expr(&mut qb, expr, ctx);
    qb.push(sql_for_sort(sort.column, sort.direction));
    qb.push(" LIMIT ").push_bind(limit + 1);
    let rows = qb.build().fetch_all(pool).await?;
    rows.iter().map(row_to_match_hit).collect()
}

/// The replay of every match `expr` finds, in no particular order: the replays
/// [`search_by_ast`] answers with, without its limit.
pub async fn replay_paths_by_ast(
    pool: &SqlitePool,
    expr: &MatchExpr,
    ctx: &CompileCtx<'_>,
) -> Result<Vec<PathBuf>, IndexError> {
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(format!("SELECT r.replay_path {MATCH_WITH_RECORD} WHERE "));
    push_match_expr(&mut qb, expr, ctx);
    let paths: Vec<String> = qb.build_query_scalar().fetch_all(pool).await?;

    Ok(paths.into_iter().map(PathBuf::from).collect())
}

/// Rows whose stored PR is NULL because the expected values had not loaded when
/// they were written, together with the inputs a single-battle PR calculation
/// needs. The calculation itself belongs to the crate that owns the
/// expected-values data, so this only reads.
///
/// A row with no damage recorded is not a gap: the indexing path skips those
/// too, and a rating computed from an absent damage figure would be a fiction.
/// Nor is a row of a battle no rating applies to.
/// `is_win` comes from the record's own outcome for a record gap. A roster row
/// is per-arena and has no record of its own, so it takes the outcome of the
/// arena's record under this query's own picker: `file_mtime IS NOT NULL` then
/// newest indexed, with no source scope. A scoped search applies that scope
/// inside its picker as well, so the two agree only for an unscoped search --
/// which is what a repair over the whole index is. A roster row rated under one
/// perspective and read under another can disagree about which side won.
pub async fn pr_gaps(pool: &SqlitePool) -> Result<Vec<PrGap>, IndexError> {
    let mut gaps = Vec::new();

    let record_rows = sqlx::query(
        "SELECT r.record_id, r.self_ship_id, r.self_damage, r.self_kills, r.outcome, m.game_type, m.match_group \
         FROM replay_record r JOIN indexed_match m ON m.arena_id = r.arena_id \
         WHERE r.self_pr IS NULL AND r.self_ship_id IS NOT NULL AND r.self_damage IS NOT NULL",
    )
    .fetch_all(pool)
    .await?;
    for row in &record_rows {
        if !row_rating_scope(row)?.is_rated() {
            continue;
        }
        let damage: i64 = row.try_get("self_damage")?;
        let Ok(damage) = u64::try_from(damage) else {
            continue;
        };
        let outcome: String = row.try_get("outcome")?;
        gaps.push(PrGap {
            target: PrTarget::Record(RecordId(row.try_get::<i64, _>("record_id")?)),
            inputs: PrInputs {
                ship_id: GameParamId::from(row.try_get::<i64, _>("self_ship_id")? as u64),
                damage,
                kills: row.try_get::<Option<i64>, _>("self_kills")?.unwrap_or(0),
                is_win: MatchOutcome::from_db_str(&outcome) == Some(MatchOutcome::Win),
            },
        });
    }

    let vehicle_rows = sqlx::query(
        "SELECT v.arena_id, v.account_id, v.ship_id, v.damage, v.kills, m.game_type, m.match_group, \
                (SELECT rr.outcome FROM replay_record rr WHERE rr.arena_id = v.arena_id \
                   ORDER BY (rr.file_mtime IS NOT NULL) DESC, rr.indexed_at DESC LIMIT 1) AS outcome \
         FROM indexed_vehicle v JOIN indexed_match m ON m.arena_id = v.arena_id \
         WHERE v.pr IS NULL AND v.damage IS NOT NULL",
    )
    .fetch_all(pool)
    .await?;
    for row in &vehicle_rows {
        if !row_rating_scope(row)?.is_rated() {
            continue;
        }
        let damage: i64 = row.try_get("damage")?;
        let Ok(damage) = u64::try_from(damage) else {
            continue;
        };
        let outcome: Option<String> = row.try_get("outcome")?;
        let ship_id = GameParamId::from(row.try_get::<i64, _>("ship_id")? as u64);
        gaps.push(PrGap {
            target: PrTarget::Vehicle {
                arena_id: ArenaId::new(row.try_get::<i64, _>("arena_id")?),
                account_id: AccountId::from(row.try_get::<i64, _>("account_id")?),
                ship_id,
            },
            inputs: PrInputs {
                ship_id,
                damage,
                kills: row.try_get::<Option<i64>, _>("kills")?.unwrap_or(0),
                is_win: outcome.as_deref().and_then(MatchOutcome::from_db_str) == Some(MatchOutcome::Win),
            },
        });
    }

    Ok(gaps)
}

/// The rating scope of a row that selects `m.game_type` and `m.match_group`.
fn row_rating_scope(row: &sqlx::sqlite::SqliteRow) -> Result<RatingScope, IndexError> {
    let game_type: String = row.try_get("game_type")?;
    let match_group: String = row.try_get("match_group")?;

    Ok(stored_rating_scope(&game_type, &match_group))
}

/// Write computed ratings into the rows they were computed for, returning how
/// many rows actually changed.
///
/// Every statement carries its own `IS NULL` guard, so a row that acquired a
/// rating between [`pr_gaps`] reading it and this writing is left alone. That
/// guard is what makes a stored rating permanent: nothing here can replace one.
pub async fn apply_pr_repairs(pool: &SqlitePool, repairs: &[PrRepair]) -> Result<u64, IndexError> {
    if repairs.is_empty() {
        return Ok(0);
    }
    let mut tx = pool.begin().await?;
    let mut changed = 0u64;
    for repair in repairs {
        let result = match repair.target {
            PrTarget::Record(record) => {
                sqlx::query("UPDATE replay_record SET self_pr = ?1 WHERE record_id = ?2 AND self_pr IS NULL")
                    .bind(repair.pr)
                    .bind(record.0)
                    .execute(&mut *tx)
                    .await?
            }
            PrTarget::Vehicle { arena_id, account_id, ship_id } => {
                sqlx::query(
                    "UPDATE indexed_vehicle SET pr = ?1 \
                 WHERE arena_id = ?2 AND account_id = ?3 AND ship_id = ?4 AND pr IS NULL",
                )
                .bind(repair.pr)
                .bind(arena_id.raw())
                .bind(account_id.raw())
                .bind(ship_id.raw() as i64)
                .execute(&mut *tx)
                .await?
            }
        };
        changed += result.rows_affected();
    }
    tx.commit().await?;
    Ok(changed)
}

#[cfg(test)]
mod sort_cycle_tests {
    use super::SortColumn;
    use super::SortSpec;

    #[test]
    fn a_third_click_on_one_column_returns_the_results_to_their_default() {
        let default = SortSpec::default();
        let first = default.after_click(SortColumn::Map);
        assert_eq!(first.direction, SortColumn::Map.default_direction());
        let second = first.after_click(SortColumn::Map);
        assert_eq!(second.direction, SortColumn::Map.default_direction().reversed());
        assert_eq!(second.after_click(SortColumn::Map), default, "the third click resets");
    }

    #[test]
    fn moving_to_another_column_does_not_reset() {
        let sorted = SortSpec::default().after_click(SortColumn::Map).after_click(SortColumn::Map);
        let moved = sorted.after_click(SortColumn::Date);
        assert_eq!(moved.column, SortColumn::Date);
        assert_eq!(moved.direction, SortColumn::Date.default_direction());
    }
}

#[cfg(all(test, feature = "test-support"))]
mod twitch_plan_tests {
    use super::*;

    async fn plan(filter: &MatchFilter) -> Vec<String> {
        let pool = crate::test_pool().await;
        let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("EXPLAIN QUERY PLAN ");
        push_twitch_sightings(&mut qb, filter);
        let rows = qb.build().fetch_all(&pool).await.expect("the plan reads");
        rows.iter().map(|row| row.get::<String, _>("detail")).collect()
    }

    /// Without a period the roster table is read through the partial index
    /// alone; a predicate edited out of step with the index's `WHERE` would
    /// scan every row. A period reaches the rows by arena instead.
    #[tokio::test]
    async fn the_roster_table_is_never_scanned_whole() {
        let all_time = plan(&MatchFilter::default()).await;
        assert!(all_time.iter().any(|step| step.contains("USING COVERING INDEX idx_vehicle_twitch")), "{all_time:?}");

        let since = MatchFilter { date_from: Some(Timestamp::from_second(1000).unwrap()), ..Default::default() };
        let bounded = plan(&since).await;
        assert!(
            !bounded.iter().any(|step| step.starts_with("SCAN v") && !step.contains("idx_vehicle_twitch")),
            "a bounded period must not scan the roster table: {bounded:?}"
        );
    }

    /// The history read reaches the roster rows of the accounts asked about
    /// through the partial index, and the live matches through their key.
    #[tokio::test]
    async fn the_history_read_scans_neither_table() {
        let pool = crate::test_pool().await;
        let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new("EXPLAIN QUERY PLAN ");
        push_twitch_history(&mut qb, &[AccountId(501), AccountId(502)], Timestamp::from_second(1000).unwrap());
        let rows = qb.build().fetch_all(&pool).await.expect("the plan reads");
        let plan: Vec<String> = rows.iter().map(|row| row.get::<String, _>("detail")).collect();

        assert!(plan.iter().any(|step| step.contains("idx_vehicle_twitch")), "{plan:?}");
        assert!(!plan.iter().any(|step| step.starts_with("SCAN v") || step.starts_with("SCAN d")), "{plan:?}");
    }
}
