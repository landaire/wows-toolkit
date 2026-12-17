//! Settings snapshot loaded from the shared SQLite config DB at startup.
//!
//! An edit is written back through [`crate::settings_writer`].

use std::path::PathBuf;

use sqlx::sqlite::SqlitePool;
use wows_minimap_renderer::SavedRenderOptions;
use wows_toolkit_config::ReplaySettings;
use wows_toolkit_config::queries;
use wows_toolkit_config::queries::ArmorViewerDefaultsRow;
use wows_toolkit_viewmodel::armor::options_panel::OptionsLayout;
use wows_toolkit_viewmodel::local_api::LocalApiSettings;
use wows_toolkit_viewmodel::mcp::McpSettings;
use wows_toolkit_viewmodel::player_tracker::store as tracker_store;
use wows_toolkit_viewmodel::player_tracker::tracked::ViewModes as TrackerViewModes;
use wows_toolkit_viewmodel::replay_sort::SortOrder;
use wows_toolkit_viewmodel::settings::DataSharingMode;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wows_toolkit_viewmodel::settings::XrayHighlight;
use wows_toolkit_viewmodel::settings::ZoomFactor;
use wows_toolkit_viewmodel::settings::keys;
use wows_toolkit_viewmodel::stats::session::SessionScope;
use wows_toolkit_viewmodel::stats::setting_keys as stats_keys;
use wows_toolkit_viewmodel::twitch::Token as TwitchToken;
use wows_toolkit_viewmodel::twitch::keys as twitch_keys;

/// Settings read from the shared config DB, applied once at startup.
pub struct StartupSettings {
    pub zoom: ZoomFactor,
    /// Which palette to render in.
    pub theme: ThemeChoice,
    /// The Twitch credential the chat poll runs under, and the channel it
    /// watches. An empty channel watches the credential's own.
    pub twitch_token: Option<TwitchToken>,
    pub twitch_channel: String,
    pub wows_dir: String,
    /// The locale the app reads numbers and dates in. `None` until one is
    /// chosen, which formats as `en-US` (see `formatting::separate_number`).
    pub locale: Option<String>,
    pub current_replay_path: PathBuf,
    pub replay: ReplaySettings,
    /// The player table's sort, shared by every table.
    pub replay_sort: SortOrder,
    /// Unhides NDA-hidden stats
    /// in the Replay Inspector and reveals its raw-metadata/raw-results
    /// viewers. Seed for the inspector's session debug toggle.
    pub debug_mode: bool,
    /// `check_for_updates` in the shared database: whether the app looks for a
    /// new release at startup. Defaults on.
    pub check_for_updates: bool,
    /// `enable_logging`: whether the session is written to the rotated log file
    /// beside the executable. Defaults on.
    pub enable_logging: bool,
    pub data_sharing: DataSharingMode,
    /// Empty means no proxy, which is the absence this setting has always
    /// used rather than a separate enabled flag.
    pub proxy_url: String,
    /// `auto_load_latest_replay`: a
    /// top-level setting, not part of `ReplaySettings`. Backs the
    /// inspector header's "Autoload Latest Replay" checkbox.
    pub auto_load_latest_replay: bool,
    /// Which battles make up the session stats. The app-run start a session
    /// since the app opened counts from is not saved: each run has its own.
    pub session_scope: SessionScope,
    /// Where the unpacker writes extracted files. Empty until the user picks
    /// one, which is the absence this setting has always used; the Extract
    /// control stays disabled while it is.
    pub output_dir: String,
    /// `None` when the `armor_viewer_defaults` table has no row yet (fresh DB),
    /// or when the read failed (logged via `tracing::warn!` in `load`).
    pub armor_defaults: Option<ArmorViewerDefaultsRow>,
    /// Whether a model opens showing its armor in the Model Viewer.
    pub model_show_armor: bool,
    /// When a hovered part's highlight in the Model Viewer shows through what
    /// is in front of it.
    pub model_xray_highlight: XrayHighlight,
    /// The armor viewer's options panel tab and open sections.
    pub armor_options_layout: OptionsLayout,
    /// Whether game data is cached on load so old replays still open after a
    /// game update.
    pub auto_dump_game_data: bool,
    /// Where the game-data cache is kept. Empty means the default location,
    /// which is the absence this setting has always used.
    pub game_data_cache_dir: String,
    /// The repository commit the cache was last checked against. `None` until
    /// a check has run, which is what makes the first check a full one.
    pub game_data_repo_commit: Option<String>,
    /// The name this app appears under to the peers in a session. Empty until
    /// one is chosen, which is what refuses hosting and joining.
    pub collab_display_name: String,
    /// Whether the warning that hosting reveals an address is suppressed.
    pub suppress_p2p_ip_warning: bool,
    /// Whether windows a session opens are left for the reader to open.
    pub disable_auto_open_session_windows: bool,
    /// Whether the reader has been asked what battle data to share, and whether
    /// they have been offered sharing whole replays since.
    pub build_consent_shown: bool,
    pub replay_consent_shown: bool,
    /// Whether the reader has been asked which language to read in.
    pub language_selection_shown: bool,
    /// Whether the notice that an export encoded in software is suppressed.
    pub suppress_gpu_encoder_warning: bool,
    /// The commit the cached result mappings were last read at. `None` until one
    /// has been read, which makes the first check a full one.
    pub constants_commit: Option<String>,
    /// Whether Code Integrity Guard is applied. Read at startup before any window
    /// exists; the settings control writes it for the next launch.
    pub code_integrity: wows_toolkit_hardening::CodeIntegrityPreference,
    /// Whether the MCP server runs and where it listens.
    pub mcp: McpSettings,
    /// Whether the local API runs and the port it listens on.
    pub local_api: LocalApiSettings,
    /// What a replay renderer viewport opens showing, and what an export is encoded with.
    pub render_defaults: SavedRenderOptions,
    /// How the player tracker's Current Match roster is shown.
    pub tracker_view_modes: TrackerViewModes,
}

impl StartupSettings {
    /// Load all leaf settings the settings tab displays. Each `get_setting` miss falls
    /// back to that field's documented default rather than a sentinel value.
    pub async fn load(pool: &SqlitePool) -> Self {
        // Clamped: the slider and the shortcuts only offer this range.
        let zoom =
            queries::get_setting::<f32>(pool, keys::ZOOM_FACTOR).await.map_or(ZoomFactor::DEFAULT, ZoomFactor::new);
        // Never chosen means follow the desktop.
        let theme = queries::get_setting::<ThemeChoice>(pool, keys::THEME).await.unwrap_or_default();
        let twitch_token = queries::get_setting::<TwitchToken>(pool, twitch_keys::TOKEN).await;
        let twitch_channel =
            queries::get_setting::<String>(pool, twitch_keys::MONITORED_CHANNEL).await.unwrap_or_default();
        let wows_dir = queries::get_setting::<String>(pool, keys::WOWS_DIR).await.unwrap_or_default();
        let locale = queries::get_setting::<Option<String>>(pool, keys::LOCALE).await.flatten();
        let current_replay_path =
            queries::get_setting::<PathBuf>(pool, keys::CURRENT_REPLAY_PATH).await.unwrap_or_default();
        let replay = queries::get_setting::<ReplaySettings>(pool, keys::REPLAY_SETTINGS).await.unwrap_or_default();
        // Never sorted is the default order.
        let replay_sort = queries::get_setting::<SortOrder>(pool, keys::REPLAY_SORT).await.unwrap_or_default();
        let debug_mode = queries::get_setting::<bool>(pool, keys::DEBUG_MODE).await.unwrap_or(false);
        let check_for_updates = queries::get_setting::<bool>(pool, keys::CHECK_FOR_UPDATES).await.unwrap_or(true);
        // On by default: the log file is what a bug report is
        // copied from, and a reader who has never touched the setting still gets one.
        let enable_logging = queries::get_setting::<bool>(pool, keys::ENABLE_LOGGING).await.unwrap_or(true);
        // Two rows: the mode, and the older bool that
        // says only whether anything is shared. A build that knows only the bool
        // writes just that, so a disagreement means the bool is the newer word on
        // it; reading the mode alone would report a consent the reader has since
        // withdrawn, or miss one they gave.
        let data_sharing = match queries::get_setting::<DataSharingMode>(pool, keys::DATA_SHARING_MODE).await {
            Some(mode) => match queries::get_setting::<bool>(pool, keys::SEND_REPLAY_DATA).await {
                Some(shared) => mode.reconcile_with_compat_bool(shared),
                None => mode,
            },
            None => queries::get_setting::<bool>(pool, keys::SEND_REPLAY_DATA)
                .await
                .map(DataSharingMode::from_send_replay_data_bool)
                .unwrap_or_default(),
        };
        // Stored as a nullable string: absent and empty both mean no proxy.
        let proxy_url =
            queries::get_setting::<Option<String>>(pool, keys::PROXY_URL).await.flatten().unwrap_or_default();
        let auto_load_latest_replay =
            queries::get_setting::<bool>(pool, keys::AUTO_LOAD_LATEST_REPLAY).await.unwrap_or(true);
        // Absent until the reader chooses a scope, and the saved session is the default.
        let session_scope =
            queries::get_setting::<SessionScope>(pool, stats_keys::SESSION_SCOPE).await.unwrap_or_default();
        let output_dir = queries::get_setting::<String>(pool, keys::OUTPUT_DIR).await.unwrap_or_default();
        let armor_defaults = match queries::get_armor_viewer_defaults(pool).await {
            Ok(defaults) => defaults,
            Err(e) => {
                tracing::warn!("Failed to read armor viewer defaults from DB: {e}");
                None
            }
        };
        // Absent until the reader turns it off, and armor is the default.
        let model_show_armor = queries::get_setting::<bool>(pool, keys::MODEL_VIEWER_SHOW_ARMOR).await.unwrap_or(true);
        // Absent until the reader chooses a mode, and always is the default.
        let model_xray_highlight =
            queries::get_setting::<XrayHighlight>(pool, keys::MODEL_VIEWER_XRAY_HIGHLIGHT).await.unwrap_or_default();
        // Absent until the reader moves a tab or section, and the default layout is what they saw.
        let armor_options_layout =
            queries::get_setting::<OptionsLayout>(pool, keys::ARMOR_OPTIONS_LAYOUT).await.unwrap_or_default();

        let auto_dump_game_data = queries::get_setting::<bool>(pool, keys::AUTO_DUMP_GAME_DATA).await.unwrap_or(false);
        let game_data_cache_dir =
            queries::get_setting::<String>(pool, keys::GAME_DATA_CACHE_DIR).await.unwrap_or_default();
        let game_data_repo_commit =
            queries::get_setting::<Option<String>>(pool, keys::GAME_DATA_REPO_COMMIT).await.flatten();

        let collab_display_name =
            queries::get_setting::<String>(pool, keys::COLLAB_DISPLAY_NAME).await.unwrap_or_default();
        let suppress_p2p_ip_warning =
            queries::get_setting::<bool>(pool, keys::SUPPRESS_P2P_IP_WARNING).await.unwrap_or(false);
        let disable_auto_open_session_windows =
            queries::get_setting::<bool>(pool, keys::DISABLE_AUTO_OPEN_SESSION_WINDOWS).await.unwrap_or(false);
        // Never asked is what a first run is, so all three default to not shown.
        let build_consent_shown = queries::get_setting::<bool>(pool, keys::BUILD_CONSENT_SHOWN).await.unwrap_or(false);
        let replay_consent_shown =
            queries::get_setting::<bool>(pool, keys::REPLAY_CONSENT_SHOWN).await.unwrap_or(false);
        let language_selection_shown =
            queries::get_setting::<bool>(pool, keys::LANGUAGE_SELECTION_SHOWN).await.unwrap_or(false);
        let suppress_gpu_encoder_warning =
            queries::get_setting::<bool>(pool, keys::SUPPRESS_GPU_ENCODER_WARNING).await.unwrap_or(false);
        let constants_commit =
            queries::get_setting::<Option<String>>(pool, keys::CONSTANTS_FILE_COMMIT).await.flatten();
        let code_integrity =
            queries::get_setting::<wows_toolkit_hardening::CodeIntegrityPreference>(pool, keys::CODE_INTEGRITY)
                .await
                .unwrap_or_default();
        // Never enabled, on loopback, until the reader turns the server on.
        let mcp = queries::get_setting::<McpSettings>(pool, keys::MCP_SERVER).await.unwrap_or_default();
        // Off, on the default port, until the reader turns the API on.
        let local_api = queries::get_setting::<LocalApiSettings>(pool, keys::LOCAL_API).await.unwrap_or_default();
        let render_defaults = load_render_defaults(pool).await;
        // The legacy tracker blob carries the view modes, so it is imported before they are read:
        // imported later, it would overwrite a mode changed from the settings drawer meanwhile.
        if let Err(err) = tracker_store::import_blob_once(pool).await {
            tracing::warn!("player tracker: the stored blob was not imported: {err}");
        }
        let tracker_view_modes = tracker_store::load_view_modes(pool).await;

        Self {
            zoom,
            theme,
            twitch_token,
            twitch_channel,
            wows_dir,
            locale,
            current_replay_path,
            replay,
            replay_sort,
            debug_mode,
            check_for_updates,
            enable_logging,
            data_sharing,
            proxy_url,
            auto_load_latest_replay,
            session_scope,
            output_dir,
            armor_defaults,
            model_show_armor,
            model_xray_highlight,
            armor_options_layout,
            auto_dump_game_data,
            game_data_cache_dir,
            game_data_repo_commit,
            collab_display_name,
            suppress_p2p_ip_warning,
            disable_auto_open_session_windows,
            build_consent_shown,
            replay_consent_shown,
            language_selection_shown,
            suppress_gpu_encoder_warning,
            constants_commit,
            code_integrity,
            mcp,
            local_api,
            render_defaults,
            tracker_view_modes,
        }
    }
}

/// Reads the renderer defaults row that Save Defaults and the settings drawer write.
///
/// A row that is absent has never been written, and one that cannot be read is worth no more than
/// that: either way a viewport opens with what the renderer itself defaults to.
pub async fn load_render_defaults(pool: &SqlitePool) -> SavedRenderOptions {
    let stored = match queries::get_render_options(pool).await {
        Ok(stored) => stored,
        Err(err) => {
            tracing::warn!("render defaults: the stored options could not be read: {err}");
            return SavedRenderOptions::default();
        }
    };

    let Some(json) = stored else { return SavedRenderOptions::default() };
    match serde_json::from_str(&json) {
        Ok(defaults) => defaults,
        Err(err) => {
            tracing::warn!("render defaults: the stored options could not be parsed: {err}");
            SavedRenderOptions::default()
        }
    }
}
