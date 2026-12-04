//! Typed read/write functions for each database table.

use serde::Deserialize;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::Decode;
use sqlx::Encode;
use sqlx::Sqlite;
use sqlx::SqlitePool;
use sqlx::Type;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::sqlite::SqliteArgumentValue;
use sqlx::sqlite::SqliteTypeInfo;
use sqlx::sqlite::SqliteValueRef;

/// Why a setting could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SettingError {
    #[error("the settings table could not be read")]
    Query(#[source] sqlx::Error),
    #[error("the stored value is not the shape this setting holds")]
    Decode(#[source] serde_json::Error),
}

/// A JSON-encoded setting, distinguishing "not set" from "could not be read".
///
/// [`get_setting`] collapses the two, which is right for a setting whose
/// absence means a default. A caller that rewrites what it reads needs the
/// difference: treating a failed read as "nothing stored" would write its own
/// value over whatever is really there.
pub async fn try_get_setting<T: DeserializeOwned>(pool: &SqlitePool, key: &str) -> Result<Option<T>, SettingError> {
    let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?1")
        .bind(key)
        .fetch_optional(pool)
        .await
        .map_err(SettingError::Query)?;

    row.map(|(json,)| serde_json::from_str(&json).map_err(SettingError::Decode)).transpose()
}

/// Get a JSON-encoded setting by key.
pub async fn get_setting<T: DeserializeOwned>(pool: &SqlitePool, key: &str) -> Option<T> {
    let row: Option<(String,)> =
        match sqlx::query_as("SELECT value FROM settings WHERE key = ?1").bind(key).fetch_optional(pool).await {
            Ok(row) => row,
            Err(e) => {
                tracing::warn!("Failed to read setting '{key}' from DB: {e}");
                return None;
            }
        };
    row.and_then(|(json,)| match serde_json::from_str(&json) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("Failed to deserialize setting '{key}': {e}");
            None
        }
    })
}

/// Set a JSON-encoded setting by key (upsert).
pub async fn set_setting<T: Serialize>(pool: &SqlitePool, key: &str, value: &T) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(value).map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    set_setting_raw(pool, key, &json).await
}

/// Write a pre-serialized JSON string to the settings table.
pub async fn set_setting_raw(pool: &SqlitePool, key: &str, json: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2")
        .bind(key)
        .bind(json)
        .execute(pool)
        .await?;
    Ok(())
}

/// Writes a JSON-encoded setting only when `key` holds nothing, so a value written meanwhile
/// wins. `true` when this write landed.
pub async fn insert_setting_if_absent<T: Serialize>(
    pool: &SqlitePool,
    key: &str,
    value: &T,
) -> Result<bool, sqlx::Error> {
    let json = serde_json::to_string(value).map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    let result = sqlx::query("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO NOTHING")
        .bind(key)
        .bind(json)
        .execute(pool)
        .await?;

    Ok(result.rows_affected() == 1)
}

/// Removes a setting, if it is there.
pub async fn delete_setting(pool: &SqlitePool, key: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM settings WHERE key = ?1").bind(key).execute(pool).await?;
    Ok(())
}

/// Puts the app's persisted state back to its defaults: every setting but
/// those named in `kept`, the session stats and their charts, the armor viewer defaults, the render
/// options, the dock layouts and the mod manager's record. The recovery the crash window offers.
///
/// Tracked players, sent replays and the replay index are kept. So is
/// the migration flag, without which the next start would migrate `app.ron` over the cleared state.
pub async fn clear_settings(pool: &SqlitePool, kept: &[&str]) -> Result<(), sqlx::Error> {
    const CLEARED_TABLES: [&str; 6] = [
        "DELETE FROM session_stats",
        "DELETE FROM chart_configs",
        "DELETE FROM armor_viewer_defaults",
        "DELETE FROM render_options",
        "DELETE FROM dock_layouts",
        "DELETE FROM mod_manager",
    ];

    let kept: Vec<&str> = kept.iter().copied().chain([crate::db::MIGRATION_COMPLETED]).collect();
    let kept = serde_json::to_string(&kept).expect("a list of strings serializes");

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM settings WHERE key NOT IN (SELECT value FROM json_each(?1))")
        .bind(kept)
        .execute(&mut *tx)
        .await?;
    for statement in CLEARED_TABLES {
        sqlx::query(statement).execute(&mut *tx).await?;
    }

    tx.commit().await
}

/// A row from the session_stats table.
#[derive(Debug, sqlx::FromRow)]
pub struct SessionStatRow {
    #[allow(dead_code)]
    pub id: i64,
    pub sort_key: String,
    pub ship_name: String,
    pub ship_id: i64,
    pub player_id: i64,
    pub game_time: String,
    pub match_group: String,
    pub damage: i64,
    pub spotting_damage: i64,
    pub frags: i64,
    pub raw_xp: i64,
    pub base_xp: i64,
    pub is_win: bool,
    pub is_loss: bool,
    pub is_draw: bool,
    pub is_div: bool,
    pub achievements: String,
    /// The recording player's match contribution. `None` when the game was not
    /// rated: no expected values, a recording that ended early, or a row
    /// written before the column existed.
    pub match_contribution: Option<f64>,
    /// The formula revision `match_contribution` was computed with.
    pub match_contribution_version: Option<i64>,

    /// Figures beyond the core columns. `None` when the battle did not record one, or the row
    /// was written before the column existed.
    pub potential_damage: Option<i64>,
    pub received_damage: Option<i64>,
    pub hits: Option<i64>,
    pub fires: Option<i64>,
    pub floods: Option<i64>,
    pub citadels: Option<i64>,
    pub crits: Option<i64>,
    pub distance_km: Option<f64>,
    pub capture_points: Option<i64>,
    pub planes_killed: Option<i64>,
    pub anti_air_damage: Option<i64>,
    pub time_lived_secs: Option<i64>,
    pub survived: Option<bool>,
    pub torpedoes_spotted: Option<i64>,
    pub heals: Option<i64>,

    /// The battle's free experience and credits. `None` when the results did not carry them, or
    /// the row was written before the columns existed.
    pub free_xp: Option<i64>,
    pub gross_credits: Option<i64>,
    /// Signed: a battle can cost more than it earns.
    pub net_credits: Option<i64>,
}

/// What identifies one recorded game, the rule [`add_session_stat`] dedupes on: the moment the
/// battle was played and the account that played it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, sqlx::FromRow)]
pub struct SessionStatKey {
    pub game_time: String,
    pub player_id: i64,
}

/// The battle detail columns of one recorded game.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionStatDetails {
    pub key: SessionStatKey,

    pub potential_damage: Option<i64>,
    pub received_damage: Option<i64>,
    pub hits: Option<i64>,
    pub fires: Option<i64>,
    pub floods: Option<i64>,
    pub citadels: Option<i64>,
    pub crits: Option<i64>,
    pub distance_km: Option<f64>,
    pub capture_points: Option<i64>,
    pub planes_killed: Option<i64>,
    pub anti_air_damage: Option<i64>,
    pub time_lived_secs: Option<i64>,
    pub survived: Option<bool>,
    pub torpedoes_spotted: Option<i64>,
    pub heals: Option<i64>,

    pub free_xp: Option<i64>,
    pub gross_credits: Option<i64>,
    pub net_credits: Option<i64>,
}

/// Load all session stats ordered by sort_key.
pub async fn get_all_session_stats(pool: &SqlitePool) -> Result<Vec<SessionStatRow>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM session_stats ORDER BY sort_key ASC").fetch_all(pool).await
}

/// The key of every recorded game.
pub async fn session_stat_keys(pool: &SqlitePool) -> Result<Vec<SessionStatKey>, sqlx::Error> {
    sqlx::query_as("SELECT game_time, player_id FROM session_stats").fetch_all(pool).await
}

/// Records one game, replacing an earlier record of the same battle.
///
/// A battle is the same battle when it was played at the same moment by the
/// same account: re-adding a replay refreshes its row rather than counting
/// the battle twice.
pub async fn add_session_stat(pool: &SqlitePool, row: &SessionStatRow) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM session_stats WHERE game_time = ?1 AND player_id = ?2")
        .bind(&row.game_time)
        .bind(row.player_id)
        .execute(&mut *tx)
        .await?;
    insert_session_stat(&mut *tx, row).await?;
    tx.commit().await
}

/// Writes `row` as a new game, every column included. The caller decides what it replaces.
pub async fn insert_session_stat<'e, E>(executor: E, row: &SessionStatRow) -> Result<(), sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    sqlx::query(
        "INSERT INTO session_stats (sort_key, ship_name, ship_id, player_id, game_time, match_group, \
         damage, spotting_damage, frags, raw_xp, base_xp, is_win, is_loss, is_draw, is_div, achievements, \
         match_contribution, match_contribution_version, potential_damage, received_damage, hits, fires, \
         floods, citadels, crits, distance_km, capture_points, planes_killed, anti_air_damage, \
         time_lived_secs, survived, torpedoes_spotted, heals, free_xp, gross_credits, net_credits) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, \
         ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36)",
    )
    .bind(&row.sort_key)
    .bind(&row.ship_name)
    .bind(row.ship_id)
    .bind(row.player_id)
    .bind(&row.game_time)
    .bind(&row.match_group)
    .bind(row.damage)
    .bind(row.spotting_damage)
    .bind(row.frags)
    .bind(row.raw_xp)
    .bind(row.base_xp)
    .bind(row.is_win)
    .bind(row.is_loss)
    .bind(row.is_draw)
    .bind(row.is_div)
    .bind(&row.achievements)
    .bind(row.match_contribution)
    .bind(row.match_contribution_version)
    .bind(row.potential_damage)
    .bind(row.received_damage)
    .bind(row.hits)
    .bind(row.fires)
    .bind(row.floods)
    .bind(row.citadels)
    .bind(row.crits)
    .bind(row.distance_km)
    .bind(row.capture_points)
    .bind(row.planes_killed)
    .bind(row.anti_air_damage)
    .bind(row.time_lived_secs)
    .bind(row.survived)
    .bind(row.torpedoes_spotted)
    .bind(row.heals)
    .bind(row.free_xp)
    .bind(row.gross_credits)
    .bind(row.net_credits)
    .execute(executor)
    .await?;
    Ok(())
}

/// Writes `details` over the battle details of the recorded game played at the same moment by the
/// same account, returning whether that game held other details. Never adds a game: the session
/// holds only the battles added to it.
pub async fn update_session_stat_details<'e, E>(executor: E, details: &SessionStatDetails) -> Result<bool, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = Sqlite>,
{
    let result = sqlx::query(
        "UPDATE session_stats SET potential_damage = ?3, received_damage = ?4, hits = ?5, fires = ?6, \
         floods = ?7, citadels = ?8, crits = ?9, distance_km = ?10, capture_points = ?11, planes_killed = ?12, \
         anti_air_damage = ?13, time_lived_secs = ?14, survived = ?15, torpedoes_spotted = ?16, heals = ?17, \
         free_xp = ?18, gross_credits = ?19, net_credits = ?20 \
         WHERE game_time = ?1 AND player_id = ?2 AND (potential_damage IS NOT ?3 OR received_damage IS NOT ?4 \
         OR hits IS NOT ?5 OR fires IS NOT ?6 OR floods IS NOT ?7 OR citadels IS NOT ?8 OR crits IS NOT ?9 \
         OR distance_km IS NOT ?10 OR capture_points IS NOT ?11 OR planes_killed IS NOT ?12 \
         OR anti_air_damage IS NOT ?13 OR time_lived_secs IS NOT ?14 OR survived IS NOT ?15 \
         OR torpedoes_spotted IS NOT ?16 OR heals IS NOT ?17 OR free_xp IS NOT ?18 OR gross_credits IS NOT ?19 \
         OR net_credits IS NOT ?20)",
    )
    .bind(&details.key.game_time)
    .bind(details.key.player_id)
    .bind(details.potential_damage)
    .bind(details.received_damage)
    .bind(details.hits)
    .bind(details.fires)
    .bind(details.floods)
    .bind(details.citadels)
    .bind(details.crits)
    .bind(details.distance_km)
    .bind(details.capture_points)
    .bind(details.planes_killed)
    .bind(details.anti_air_damage)
    .bind(details.time_lived_secs)
    .bind(details.survived)
    .bind(details.torpedoes_spotted)
    .bind(details.heals)
    .bind(details.free_xp)
    .bind(details.gross_credits)
    .bind(details.net_credits)
    .execute(executor)
    .await?;

    Ok(result.rows_affected() > 0)
}

/// Forgets every recorded game.
///
/// What the Stats tab's own clear does: the table is the session, so there is
/// nothing else to unwind.
pub async fn clear_session_stats(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM session_stats").execute(pool).await?;
    Ok(result.rows_affected())
}

/// Forgets the games recorded in one ship.
pub async fn clear_session_stats_for_ship(pool: &SqlitePool, ship_id: i64) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM session_stats WHERE ship_id = ?1").bind(ship_id).execute(pool).await?;
    Ok(result.rows_affected())
}

/// Insert a sent replay path (no-op if already exists).
pub async fn insert_sent_replay(pool: &SqlitePool, path: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT OR IGNORE INTO sent_replays (replay_path) VALUES (?1)").bind(path).execute(pool).await?;
    Ok(())
}

/// Load all sent replay paths.
pub async fn get_all_sent_replays(pool: &SqlitePool) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as("SELECT replay_path FROM sent_replays").fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(p,)| p).collect())
}

/// Whether this replay has already been contributed.
///
/// Asked per replay rather than by reading the whole ledger: a directory of
/// thousands sends one at a time, and the set would be stale by the time the
/// second was decided.
pub async fn sent_replay_exists(pool: &SqlitePool, path: &str) -> Result<bool, sqlx::Error> {
    let row: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sent_replays WHERE replay_path = ?1").bind(path).fetch_optional(pool).await?;
    Ok(row.is_some())
}

/// When this replay was first seen by whichever app saw it first, recording
/// `sighted` if this is its first sight or earlier than the stored anchor.
///
/// The grace a raw upload waits for results through anchors here rather than on
/// the file's own timestamp: an archived replay carries one from months ago and
/// would be past due the moment it is first read, so the window would never hold
/// anything but a battle still being played.
pub async fn raw_upload_first_seen(
    pool: &SqlitePool,
    path: &str,
    sighted: jiff::Timestamp,
) -> Result<jiff::Timestamp, sqlx::Error> {
    // Insert and read in one statement: a conflicting insert returns no row, so
    // the update keeps the earlier anchor and hands it back rather than leaving
    // the caller to work out whether it won the race.
    let seconds: i64 = sqlx::query_scalar(
        "INSERT INTO raw_upload_first_seen (replay_path, first_seen) VALUES (?1, ?2) \
         ON CONFLICT(replay_path) DO UPDATE SET first_seen = MIN(first_seen, excluded.first_seen) \
         RETURNING first_seen",
    )
    .bind(path)
    .bind(sighted.as_second())
    .fetch_one(pool)
    .await?;

    // A stored value outside the range can only come from a damaged row; starting
    // the window again is the conservative reading of it.
    Ok(jiff::Timestamp::from_second(seconds).unwrap_or(sighted))
}

/// The anchor [`raw_upload_first_seen`] recorded for `path`, without recording one.
pub async fn raw_upload_anchor(pool: &SqlitePool, path: &str) -> Result<Option<jiff::Timestamp>, sqlx::Error> {
    let seconds: Option<i64> =
        sqlx::query_scalar("SELECT first_seen FROM raw_upload_first_seen WHERE replay_path = ?1")
            .bind(path)
            .fetch_optional(pool)
            .await?;

    // A damaged row anchors nothing, as in `raw_upload_first_seen`.
    Ok(seconds.and_then(|seconds| jiff::Timestamp::from_second(seconds).ok()))
}

/// Delete sent replays not in the given set.
pub async fn delete_stale_sent_replays(pool: &SqlitePool, current: &[String]) -> Result<(), sqlx::Error> {
    // Build a comma-separated list of placeholders.
    if current.is_empty() {
        sqlx::query("DELETE FROM sent_replays").execute(pool).await?;
        return Ok(());
    }
    // SQLite doesn't support array binds, so use a temp approach:
    // delete where NOT IN (select from json_each).
    let json_array = serde_json::to_string(current).unwrap_or_else(|_| "[]".to_string());
    sqlx::query("DELETE FROM sent_replays WHERE replay_path NOT IN (SELECT value FROM json_each(?1))")
        .bind(&json_array)
        .execute(pool)
        .await?;
    Ok(())
}

/// Upsert a chart configuration (JSON blob).
pub async fn upsert_chart_config(pool: &SqlitePool, chart_id: i64, config_json: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO chart_configs (chart_id, config) VALUES (?1, ?2) \
         ON CONFLICT(chart_id) DO UPDATE SET config = ?2",
    )
    .bind(chart_id)
    .bind(config_json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load all chart configs.
pub async fn get_all_chart_configs(pool: &SqlitePool) -> Result<Vec<(i64, String)>, sqlx::Error> {
    sqlx::query_as("SELECT chart_id, config FROM chart_configs").fetch_all(pool).await
}

/// Delete chart configs not in the given set of IDs.
pub async fn delete_stale_chart_configs(pool: &SqlitePool, current_ids: &[i64]) -> Result<(), sqlx::Error> {
    if current_ids.is_empty() {
        sqlx::query("DELETE FROM chart_configs").execute(pool).await?;
        return Ok(());
    }
    let json_array = serde_json::to_string(current_ids).unwrap_or_else(|_| "[]".to_string());
    sqlx::query("DELETE FROM chart_configs WHERE chart_id NOT IN (SELECT value FROM json_each(?1))")
        .bind(&json_array)
        .execute(pool)
        .await?;
    Ok(())
}

/// A row from the armor_viewer_defaults table.
#[derive(Clone, Debug, sqlx::FromRow)]
pub struct ArmorViewerDefaultsRow {
    pub show_plate_edges: bool,
    pub show_waterline: bool,
    pub show_zero_mm: bool,
    pub armor_opacity: f64,
    pub waterline_opacity: f64,
    pub hull_opaque: bool,
    pub hull_all_visible: bool,
    pub armor_all_visible: bool,
    pub show_splash_boxes: bool,
    pub show_legend: bool,
    pub legend_collapsed: bool,
    pub legend_pos_x: Option<f64>,
    pub legend_pos_y: Option<f64>,
    /// `None` for a row with no lighting column set, which has no lighting to restore.
    pub lighting: Option<SavedLighting>,
}

/// The armor viewer's hull lighting as the defaults row stores it, a JSON object in one column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedLighting {
    pub enabled: bool,
    pub flat_intensity: f32,
    pub flat_color: [f32; 3],
    pub key_intensity: f32,
    pub key_color: [f32; 3],
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub rim_strength: f32,
    pub rim_power: f32,
    pub specular_strength: f32,
    pub shininess: f32,
}

impl Type<Sqlite> for SavedLighting {
    fn type_info() -> SqliteTypeInfo {
        <str as Type<Sqlite>>::type_info()
    }

    fn compatible(ty: &SqliteTypeInfo) -> bool {
        <str as Type<Sqlite>>::compatible(ty)
    }
}

impl<'q> Encode<'q, Sqlite> for SavedLighting {
    fn encode_by_ref(&self, args: &mut Vec<SqliteArgumentValue<'q>>) -> Result<IsNull, BoxDynError> {
        <String as Encode<'q, Sqlite>>::encode(serde_json::to_string(self)?, args)
    }
}

impl<'r> Decode<'r, Sqlite> for SavedLighting {
    fn decode(value: SqliteValueRef<'r>) -> Result<Self, BoxDynError> {
        Ok(serde_json::from_str(<&str as Decode<'r, Sqlite>>::decode(value)?)?)
    }
}

/// Save armor viewer defaults (upsert single row).
pub async fn save_armor_viewer_defaults(pool: &SqlitePool, d: &ArmorViewerDefaultsRow) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO armor_viewer_defaults \
         (id, show_plate_edges, show_waterline, show_zero_mm, armor_opacity, waterline_opacity, \
          hull_opaque, hull_all_visible, armor_all_visible, show_splash_boxes, \
          show_legend, legend_collapsed, legend_pos_x, legend_pos_y, lighting) \
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) \
         ON CONFLICT(id) DO UPDATE SET \
         show_plate_edges=?1, show_waterline=?2, show_zero_mm=?3, armor_opacity=?4, \
         waterline_opacity=?5, hull_opaque=?6, hull_all_visible=?7, armor_all_visible=?8, \
         show_splash_boxes=?9, show_legend=?10, legend_collapsed=?11, legend_pos_x=?12, legend_pos_y=?13, \
         lighting=?14",
    )
    .bind(d.show_plate_edges)
    .bind(d.show_waterline)
    .bind(d.show_zero_mm)
    .bind(d.armor_opacity)
    .bind(d.waterline_opacity)
    .bind(d.hull_opaque)
    .bind(d.hull_all_visible)
    .bind(d.armor_all_visible)
    .bind(d.show_splash_boxes)
    .bind(d.show_legend)
    .bind(d.legend_collapsed)
    .bind(d.legend_pos_x)
    .bind(d.legend_pos_y)
    .bind(&d.lighting)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load armor viewer defaults.
pub async fn get_armor_viewer_defaults(pool: &SqlitePool) -> Result<Option<ArmorViewerDefaultsRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT show_plate_edges, show_waterline, show_zero_mm, armor_opacity, waterline_opacity, \
                    hull_opaque, hull_all_visible, armor_all_visible, show_splash_boxes, \
                    show_legend, legend_collapsed, legend_pos_x, legend_pos_y, lighting \
                    FROM armor_viewer_defaults WHERE id = 1",
    )
    .fetch_optional(pool)
    .await
}

/// Save render options as JSON blob.
pub async fn save_render_options(pool: &SqlitePool, json: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO render_options (id, data) VALUES (1, ?1) \
         ON CONFLICT(id) DO UPDATE SET data = ?1",
    )
    .bind(json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load render options JSON blob.
pub async fn get_render_options(pool: &SqlitePool) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT data FROM render_options WHERE id = 1").fetch_optional(pool).await?;
    Ok(row.map(|(d,)| d))
}

/// Save a dock layout by name.
pub async fn save_dock_layout(pool: &SqlitePool, name: &str, layout_json: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO dock_layouts (name, layout) VALUES (?1, ?2) \
         ON CONFLICT(name) DO UPDATE SET layout = ?2",
    )
    .bind(name)
    .bind(layout_json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load a dock layout by name.
pub async fn get_dock_layout(pool: &SqlitePool, name: &str) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT layout FROM dock_layouts WHERE name = ?1").bind(name).fetch_optional(pool).await?;
    Ok(row.map(|(l,)| l))
}

/// Save mod manager state as JSON blob.
pub async fn save_mod_manager(pool: &SqlitePool, json: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO mod_manager (id, data) VALUES (1, ?1) \
         ON CONFLICT(id) DO UPDATE SET data = ?1",
    )
    .bind(json)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load mod manager state JSON blob.
pub async fn get_mod_manager(pool: &SqlitePool) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT data FROM mod_manager WHERE id = 1").fetch_optional(pool).await?;
    Ok(row.map(|(d,)| d))
}

/// Upsert a single cap layout (rkyv blob).
pub async fn upsert_cap_layout(
    pool: &SqlitePool,
    map_id: i64,
    scenario_config_id: i64,
    layout_data: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO cap_layouts (map_id, scenario_config_id, layout_data) VALUES (?1, ?2, ?3) \
         ON CONFLICT(map_id, scenario_config_id) DO UPDATE SET layout_data = ?3",
    )
    .bind(map_id)
    .bind(scenario_config_id)
    .bind(layout_data)
    .execute(pool)
    .await?;
    Ok(())
}

/// Load all cap layout rows as (map_id, scenario_config_id, rkyv_blob).
pub async fn get_all_cap_layouts(pool: &SqlitePool) -> Result<Vec<(i64, i64, Vec<u8>)>, sqlx::Error> {
    sqlx::query_as("SELECT map_id, scenario_config_id, layout_data FROM cap_layouts").fetch_all(pool).await
}
