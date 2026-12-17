//! The settings the desktop settings drawers list, the sections they group them in, and the
//! search over their names and descriptions.

use std::borrow::Cow;

use wows_toolkit_config::ListingRowElement;
use wows_toolkit_config::ReplayExportFormat;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_config::StatsCardSection;
use wt_translations::t;

use crate::stats::card::sections::section_heading;
use crate::text_filter::FilterQuery;

/// The formats a battle can be auto-exported in, in the order the combo lists them.
pub const EXPORT_FORMATS: [ReplayExportFormat; 3] =
    [ReplayExportFormat::Json, ReplayExportFormat::Csv, ReplayExportFormat::Cbor];

/// The optional elements of a replay listing row, in the order the listing options list them.
pub const LISTING_ROW_ELEMENTS: [ListingRowElement; 7] = [
    ListingRowElement::PersonalRating,
    ListingRowElement::MatchContribution,
    ListingRowElement::Division,
    ListingRowElement::Twitch,
    ListingRowElement::Damage,
    ListingRowElement::Kills,
    ListingRowElement::Time,
];

/// The ways the replay listing groups its replays, in the order the listing options list them.
pub const REPLAY_GROUPINGS: [ReplayGrouping; 3] = [ReplayGrouping::Date, ReplayGrouping::Ship, ReplayGrouping::None];

/// A group of settings, in the order the drawer lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    General,
    Appearance,
    Game,
    GameDataCache,
    ReplayIndex,
    Replays,
    Stats,
    Renderer,
    PlayerTracker,
    Collaboration,
    Twitch,
    Mcp,
    LocalApi,
    ArmorViewer,
    Unpacker,
}

impl SettingsSection {
    pub const ALL: [Self; 15] = [
        Self::General,
        Self::Appearance,
        Self::Game,
        Self::GameDataCache,
        Self::ReplayIndex,
        Self::Replays,
        Self::Stats,
        Self::Renderer,
        Self::PlayerTracker,
        Self::Collaboration,
        Self::Twitch,
        Self::Mcp,
        Self::LocalApi,
        Self::ArmorViewer,
        Self::Unpacker,
    ];

    pub fn name(self) -> String {
        match self {
            Self::General => t!("ui-settings-panel-general"),
            Self::Appearance => t!("ui-settings-panel-appearance"),
            Self::Game => t!("ui-settings-panel-game"),
            Self::GameDataCache => t!("ui-settings-wows-cache-heading"),
            Self::ReplayIndex => t!("ui-settings-index-heading"),
            Self::Replays => t!("ui-settings-panel-replays"),
            // The Stats tab's own name.
            Self::Stats => t!("ui-tabs-stats"),
            Self::Renderer => t!("ui-settings-panel-renderer"),
            // The Player Tracker tab's own name.
            Self::PlayerTracker => t!("ui-tabs-player_tracker"),
            Self::Collaboration => t!("ui-settings-panel-collaboration"),
            Self::Twitch => t!("ui-settings-panel-twitch"),
            Self::Mcp => t!("ui-settings-panel-mcp"),
            Self::LocalApi => t!("ui-settings-panel-local_api"),
            // The Armor Viewer tab's own name.
            Self::ArmorViewer => t!("ui-tabs-armor_viewer"),
            // The Resource Unpacker tab's own name.
            Self::Unpacker => t!("ui-tabs-unpacker"),
        }
        .into_owned()
    }
}

/// One setting, as a row of the drawer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    Language,
    DataSharing,
    CodeIntegrity,
    Proxy,
    CheckForUpdates,
    EnableLogging,
    DataFolder,
    Theme,
    Zoom,
    WowsDirectory,
    /// The opt-in that turns the game launcher on. Linux only.
    GameLauncher,
    GameInstalls,
    GameRunner,
    GameLaunchArgs,
    GameEnvironment,
    GameSafeModeArgs,
    AutoDump,
    CacheDirectory,
    CachedBuilds,
    ReplayIndex,
    CurrentReplayPath,
    ReplayColumns,
    ShowEntityId,
    ShowDamageDealtBar,
    ShowDamageReceivedBar,
    ShowNationFlags,
    ReplayPreviews,
    AutoExport,
    AutoLoadLatestReplay,
    AnonymizeNames,
    ShowReplaysWithoutGameData,
    HideTestShipStats,
    ReplayGrouping,
    GroupWinRateAllModes,
    ListingRowElements,
    SessionScope,
    StatsCardSections,
    /// The display toggles a new renderer viewport opens with.
    RendererLayers,
    RendererOwnShipRanges,
    RendererPreferCpu,
    RendererIncludePreBattle,
    RendererVideoTiming,
    RendererCodec,
    SuppressSoftwareEncodeWarning,
    TrackerViewMode,
    TrackerWinRateMode,
    TrackerShowDivisionMates,
    DisplayName,
    SuppressIpWarning,
    DisableAutoOpen,
    TwitchGetToken,
    TwitchToken,
    TwitchChannel,
    McpEnabled,
    McpStartOnLaunch,
    McpBindAddress,
    McpPort,
    LocalApiEnabled,
    LocalApiPort,
    /// Opens the API's documentation.
    LocalApiDocs,
    ArmorShowArmorByDefault,
    ArmorXrayHighlight,
    /// The saved display toggles a new Model Viewer pane opens with.
    ArmorDisplayDefaults,
    ArmorOpacityDefaults,
    ArmorLightingDefaults,
    /// Stands in for the three above while nothing has been saved.
    ArmorNoDefaults,
    UnpackerOutputDir,
}

impl Setting {
    /// Every setting, in the order the drawer lists them.
    pub const ALL: [Self; 67] = [
        Self::Language,
        Self::DataSharing,
        Self::CodeIntegrity,
        Self::Proxy,
        Self::CheckForUpdates,
        Self::EnableLogging,
        Self::DataFolder,
        Self::Theme,
        Self::Zoom,
        Self::WowsDirectory,
        Self::GameLauncher,
        Self::GameInstalls,
        Self::GameRunner,
        Self::GameLaunchArgs,
        Self::GameEnvironment,
        Self::GameSafeModeArgs,
        Self::AutoDump,
        Self::CacheDirectory,
        Self::CachedBuilds,
        Self::ReplayIndex,
        Self::CurrentReplayPath,
        Self::ReplayColumns,
        Self::ShowEntityId,
        Self::ShowDamageDealtBar,
        Self::ShowDamageReceivedBar,
        Self::ShowNationFlags,
        Self::ReplayPreviews,
        Self::AutoExport,
        Self::AutoLoadLatestReplay,
        Self::AnonymizeNames,
        Self::ShowReplaysWithoutGameData,
        Self::HideTestShipStats,
        Self::ReplayGrouping,
        Self::GroupWinRateAllModes,
        Self::ListingRowElements,
        Self::SessionScope,
        Self::StatsCardSections,
        Self::RendererLayers,
        Self::RendererOwnShipRanges,
        Self::RendererPreferCpu,
        Self::RendererIncludePreBattle,
        Self::RendererVideoTiming,
        Self::RendererCodec,
        Self::SuppressSoftwareEncodeWarning,
        Self::TrackerViewMode,
        Self::TrackerWinRateMode,
        Self::TrackerShowDivisionMates,
        Self::DisplayName,
        Self::SuppressIpWarning,
        Self::DisableAutoOpen,
        Self::TwitchGetToken,
        Self::TwitchToken,
        Self::TwitchChannel,
        Self::McpEnabled,
        Self::McpStartOnLaunch,
        Self::McpBindAddress,
        Self::McpPort,
        Self::LocalApiEnabled,
        Self::LocalApiPort,
        Self::LocalApiDocs,
        Self::ArmorShowArmorByDefault,
        Self::ArmorXrayHighlight,
        Self::ArmorDisplayDefaults,
        Self::ArmorOpacityDefaults,
        Self::ArmorLightingDefaults,
        Self::ArmorNoDefaults,
        Self::UnpackerOutputDir,
    ];

    pub const fn section(self) -> SettingsSection {
        match self {
            Self::Language
            | Self::DataSharing
            | Self::CodeIntegrity
            | Self::Proxy
            | Self::CheckForUpdates
            | Self::EnableLogging
            | Self::DataFolder => SettingsSection::General,
            Self::Theme | Self::Zoom => SettingsSection::Appearance,
            Self::WowsDirectory
            | Self::GameLauncher
            | Self::GameInstalls
            | Self::GameRunner
            | Self::GameLaunchArgs
            | Self::GameEnvironment
            | Self::GameSafeModeArgs => SettingsSection::Game,
            Self::AutoDump | Self::CacheDirectory | Self::CachedBuilds => SettingsSection::GameDataCache,
            Self::ReplayIndex => SettingsSection::ReplayIndex,
            Self::CurrentReplayPath
            | Self::ReplayColumns
            | Self::ShowEntityId
            | Self::ShowDamageDealtBar
            | Self::ShowDamageReceivedBar
            | Self::ShowNationFlags
            | Self::ReplayPreviews
            | Self::AutoExport
            | Self::AutoLoadLatestReplay
            | Self::AnonymizeNames
            | Self::ShowReplaysWithoutGameData
            | Self::HideTestShipStats
            | Self::ReplayGrouping
            | Self::GroupWinRateAllModes
            | Self::ListingRowElements => SettingsSection::Replays,
            Self::SessionScope | Self::StatsCardSections => SettingsSection::Stats,
            Self::RendererLayers
            | Self::RendererOwnShipRanges
            | Self::RendererPreferCpu
            | Self::RendererIncludePreBattle
            | Self::RendererVideoTiming
            | Self::RendererCodec
            | Self::SuppressSoftwareEncodeWarning => SettingsSection::Renderer,
            Self::TrackerViewMode | Self::TrackerWinRateMode | Self::TrackerShowDivisionMates => {
                SettingsSection::PlayerTracker
            }
            Self::DisplayName | Self::SuppressIpWarning | Self::DisableAutoOpen => SettingsSection::Collaboration,
            Self::TwitchGetToken | Self::TwitchToken | Self::TwitchChannel => SettingsSection::Twitch,
            Self::McpEnabled | Self::McpStartOnLaunch | Self::McpBindAddress | Self::McpPort => SettingsSection::Mcp,
            Self::LocalApiEnabled | Self::LocalApiPort | Self::LocalApiDocs => SettingsSection::LocalApi,
            Self::ArmorShowArmorByDefault
            | Self::ArmorXrayHighlight
            | Self::ArmorDisplayDefaults
            | Self::ArmorOpacityDefaults
            | Self::ArmorLightingDefaults
            | Self::ArmorNoDefaults => SettingsSection::ArmorViewer,
            Self::UnpackerOutputDir => SettingsSection::Unpacker,
        }
    }

    pub fn title(self) -> Cow<'static, str> {
        match self {
            Self::Language => t!("ui-settings-app-language"),
            Self::DataSharing => t!("ui-settings-app-data_sharing_mode"),
            Self::CodeIntegrity => t!("ui-settings-app-code_integrity"),
            Self::Proxy => t!("ui-settings-app-proxy_url"),
            Self::CheckForUpdates => t!("ui-settings-app-check_for_updates"),
            Self::EnableLogging => t!("ui-settings-app-enable_logging"),
            Self::DataFolder => t!("ui-settings-panel-data_folder"),
            Self::Theme => t!("ui-settings-app-theme"),
            Self::Zoom => t!("ui-settings-panel-zoom"),
            Self::WowsDirectory => t!("ui-settings-wows-directory_hint"),
            Self::GameLauncher => t!("ui-launcher-opt_in-setting"),
            Self::GameInstalls => t!("ui-settings-launcher-installs"),
            Self::GameRunner => t!("ui-settings-launcher-runner"),
            Self::GameLaunchArgs => t!("ui-settings-launcher-launch_args"),
            Self::GameEnvironment => t!("ui-settings-launcher-environment"),
            Self::GameSafeModeArgs => t!("ui-settings-launcher-safe_mode_args"),
            Self::AutoDump => t!("ui-settings-wows-cache-auto_dump"),
            Self::CacheDirectory => t!("ui-settings-panel-cache_directory"),
            Self::CachedBuilds => t!("ui-settings-panel-cached_builds"),
            Self::ReplayIndex => t!("ui-settings-index-build"),
            Self::CurrentReplayPath => t!("ui-settings-replay-current_path"),
            Self::ReplayColumns => t!("ui-replay-column-visibility"),
            Self::ShowEntityId => t!("ui-settings-replay-show_entity_id"),
            Self::ShowDamageDealtBar => t!("ui-settings-replay-show_damage_dealt_bar"),
            Self::ShowDamageReceivedBar => t!("ui-settings-replay-show_damage_received_bar"),
            Self::ShowNationFlags => t!("ui-settings-replay-show_nation_flags"),
            Self::ReplayPreviews => t!("ui-settings-replay-enable_previews"),
            Self::AutoExport => t!("ui-settings-replay-auto_export_data"),
            Self::AutoLoadLatestReplay => t!("ui-replay-autoload_latest"),
            Self::AnonymizeNames => t!("ui-replay-anonymize_names"),
            Self::ShowReplaysWithoutGameData => t!("ui-replay-show_without_game_data"),
            Self::HideTestShipStats => t!("ui-settings-replay-hide_test_ship_stats"),
            Self::ReplayGrouping => t!("ui-replay-group_label"),
            Self::GroupWinRateAllModes => t!("ui-replay-group_win_rate_all_modes"),
            Self::ListingRowElements => t!("ui-replay-row_elements"),
            Self::SessionScope => t!("ui-stats-session_title"),
            Self::StatsCardSections => t!("ui-settings-stats-card_sections"),
            Self::RendererLayers => t!("ui-settings-renderer-layers"),
            Self::RendererOwnShipRanges => t!("ui-settings-renderer-own_ship_ranges"),
            Self::RendererPreferCpu => t!("ui-renderer-settings-prefer_cpu"),
            Self::RendererIncludePreBattle => t!("ui-renderer-settings-include_pre_battle"),
            Self::RendererVideoTiming => t!("ui-renderer-settings-export_timing"),
            Self::RendererCodec => t!("ui-renderer-settings-codec"),
            Self::SuppressSoftwareEncodeWarning => t!("ui-settings-renderer-suppress_software_encode"),
            Self::TrackerViewMode => t!("ui-settings-tracker-view_mode"),
            Self::TrackerWinRateMode => t!("ui-settings-tracker-win_rate_mode"),
            Self::TrackerShowDivisionMates => t!("ui-player_tracker-show_division_mates"),
            Self::DisplayName => t!("ui-settings-session-display_name"),
            Self::SuppressIpWarning => t!("ui-settings-session-suppress_ip_warning"),
            Self::DisableAutoOpen => t!("ui-settings-session-disable_auto_open"),
            Self::TwitchGetToken => t!("ui-settings-twitch-get_token"),
            Self::TwitchToken => t!("ui-settings-panel-token"),
            Self::TwitchChannel => t!("ui-settings-twitch-monitored_channel"),
            Self::McpEnabled => t!("ui-settings-mcp-enabled"),
            Self::McpStartOnLaunch => t!("ui-settings-mcp-start_on_launch"),
            Self::McpBindAddress => t!("ui-settings-mcp-bind_address"),
            Self::McpPort => t!("ui-settings-mcp-port"),
            Self::LocalApiEnabled => t!("ui-settings-local_api-enabled"),
            Self::LocalApiPort => t!("ui-settings-local_api-port"),
            Self::LocalApiDocs => t!("ui-settings-local_api-docs"),
            Self::ArmorShowArmorByDefault => t!("ui-armor-show_armor_by_default"),
            Self::ArmorXrayHighlight => t!("ui-armor-xray_highlight"),
            Self::ArmorDisplayDefaults => t!("ui-settings-armor-display_defaults"),
            Self::ArmorOpacityDefaults => t!("ui-settings-armor-opacity_defaults"),
            Self::ArmorLightingDefaults => t!("ui-armor-lighting"),
            Self::ArmorNoDefaults => t!("ui-settings-panel-armor_defaults"),
            Self::UnpackerOutputDir => t!("ui-settings-unpacker-output_dir"),
        }
    }

    pub fn description(self) -> Cow<'static, str> {
        match self {
            Self::Language => t!("ui-settings-panel-language_description"),
            Self::DataSharing => t!("ui-settings-panel-data_sharing_description"),
            Self::CodeIntegrity => t!("ui-settings-panel-code_integrity_description"),
            // The proxy applies to the next request, and the Twitch poll restarts with it.
            Self::Proxy => t!("ui-settings-app-proxy_url_hint_live"),
            Self::CheckForUpdates => t!("ui-settings-panel-check_for_updates_description"),
            Self::EnableLogging => t!("ui-settings-app-enable_logging_tooltip"),
            Self::DataFolder => t!("ui-settings-app-open_data_dir_tooltip"),
            Self::Theme => t!("ui-settings-panel-theme_description"),
            Self::Zoom => t!("ui-settings-panel-zoom_description"),
            Self::WowsDirectory => t!("ui-settings-wows-description"),
            Self::GameLauncher => t!("ui-launcher-opt_in-description"),
            Self::GameInstalls => t!("ui-settings-launcher-installs_description"),
            Self::GameRunner => t!("ui-settings-launcher-runner_description"),
            Self::GameLaunchArgs => t!("ui-settings-launcher-launch_args_description"),
            Self::GameEnvironment => t!("ui-settings-launcher-environment_description"),
            Self::GameSafeModeArgs => t!("ui-settings-launcher-safe_mode_args_description"),
            Self::AutoDump => t!("ui-settings-wows-cache-description"),
            Self::CacheDirectory => t!("ui-settings-panel-cache_directory_description"),
            Self::CachedBuilds => t!("ui-settings-wows-cache-actions_tooltip"),
            Self::ReplayIndex => t!("ui-settings-index-description"),
            Self::CurrentReplayPath => t!("ui-settings-panel-current_path_description"),
            Self::ReplayColumns => t!("ui-settings-replay-column_visibility_description"),
            Self::ShowEntityId => t!("ui-settings-panel-show_entity_id_description"),
            Self::ShowDamageDealtBar => t!("ui-settings-panel-show_damage_dealt_bar_description"),
            Self::ShowDamageReceivedBar => t!("ui-settings-panel-show_damage_received_bar_description"),
            Self::ShowNationFlags => t!("ui-settings-panel-show_nation_flags_description"),
            Self::ReplayPreviews => t!("ui-settings-replay-enable_previews_tooltip"),
            Self::AutoExport => t!("ui-settings-panel-auto_export_description"),
            Self::AutoLoadLatestReplay => t!("ui-replay-autoload_latest_tooltip"),
            Self::AnonymizeNames => t!("ui-replay-anonymize_names_tooltip"),
            Self::ShowReplaysWithoutGameData => t!("ui-replay-show_without_game_data_tooltip"),
            Self::HideTestShipStats => t!("ui-settings-replay-hide_test_ship_stats_description"),
            Self::ReplayGrouping => t!("ui-settings-replay-grouping_description"),
            Self::GroupWinRateAllModes => t!("ui-replay-group_win_rate_all_modes_tooltip"),
            Self::ListingRowElements => t!("ui-settings-replay-row_elements_description"),
            Self::SessionScope => t!("ui-settings-stats-session_scope_description"),
            Self::StatsCardSections => t!("ui-settings-stats-card_sections_description"),
            Self::RendererLayers => t!("ui-settings-renderer-layers_description"),
            Self::RendererOwnShipRanges => t!("ui-settings-renderer-own_ship_ranges_description"),
            Self::RendererPreferCpu => t!("ui-renderer-settings-prefer_cpu_tooltip"),
            Self::RendererIncludePreBattle => t!("ui-renderer-settings-include_pre_battle_tooltip"),
            Self::RendererVideoTiming => t!("ui-settings-renderer-export_timing_description"),
            Self::RendererCodec => t!("ui-settings-renderer-codec_description"),
            Self::SuppressSoftwareEncodeWarning => t!("ui-settings-renderer-suppress_software_encode_description"),
            Self::TrackerViewMode => t!("ui-settings-tracker-view_mode_description"),
            Self::TrackerWinRateMode => t!("ui-settings-tracker-win_rate_mode_description"),
            Self::TrackerShowDivisionMates => t!("ui-player_tracker-show_division_mates_hover"),
            Self::DisplayName => t!("ui-settings-panel-display_name_description"),
            Self::SuppressIpWarning => t!("ui-settings-session-ip_warning_tooltip"),
            Self::DisableAutoOpen => t!("ui-settings-session-auto_open_tooltip"),
            Self::TwitchGetToken => t!("ui-settings-panel-get_token_description"),
            Self::TwitchToken => t!("ui-settings-twitch-paste_token_tooltip"),
            Self::TwitchChannel => t!("ui-settings-panel-monitored_channel_description"),
            Self::McpEnabled => t!("ui-settings-mcp-enabled_description"),
            Self::McpStartOnLaunch => t!("ui-settings-mcp-start_on_launch_description"),
            Self::McpBindAddress => t!("ui-settings-mcp-bind_address_description"),
            Self::McpPort => t!("ui-settings-mcp-port_description"),
            Self::LocalApiEnabled => t!("ui-settings-local_api-enabled_description"),
            Self::LocalApiPort => t!("ui-settings-local_api-port_description"),
            Self::LocalApiDocs => t!("ui-settings-local_api-docs_description"),
            Self::ArmorShowArmorByDefault => t!("ui-armor-show_armor_by_default_tooltip"),
            Self::ArmorXrayHighlight => t!("ui-settings-armor-xray_highlight_description"),
            Self::ArmorDisplayDefaults => t!("ui-settings-armor-display_defaults_description"),
            Self::ArmorOpacityDefaults => t!("ui-settings-armor-opacity_defaults_description"),
            Self::ArmorLightingDefaults => t!("ui-settings-armor-lighting_defaults_description"),
            Self::ArmorNoDefaults => t!("ui-settings-armor-no_defaults"),
            Self::UnpackerOutputDir => t!("ui-settings-unpacker-output_dir_description"),
        }
    }

    /// Whether the control sits under the text rather than beside it: the fields and button rows
    /// are wider than the space beside a title.
    pub const fn stacked(self) -> bool {
        matches!(
            self,
            Self::DataSharing
                | Self::CodeIntegrity
                | Self::Proxy
                | Self::Theme
                | Self::Zoom
                | Self::WowsDirectory
                | Self::GameInstalls
                | Self::GameRunner
                | Self::GameLaunchArgs
                | Self::GameEnvironment
                | Self::GameSafeModeArgs
                | Self::CacheDirectory
                | Self::CachedBuilds
                | Self::ReplayIndex
                | Self::CurrentReplayPath
                | Self::ReplayColumns
                | Self::AutoExport
                | Self::ReplayGrouping
                | Self::ListingRowElements
                | Self::SessionScope
                | Self::StatsCardSections
                | Self::RendererLayers
                | Self::RendererOwnShipRanges
                | Self::RendererVideoTiming
                | Self::RendererCodec
                | Self::TrackerWinRateMode
                | Self::DisplayName
                | Self::TwitchToken
                | Self::TwitchChannel
                | Self::McpBindAddress
                | Self::McpPort
                | Self::LocalApiPort
                | Self::ArmorXrayHighlight
                | Self::ArmorDisplayDefaults
                | Self::ArmorOpacityDefaults
                | Self::ArmorLightingDefaults
                | Self::UnpackerOutputDir
        )
    }

    /// Whether the row belongs to the game launcher, which exists on Linux only.
    pub const fn is_launcher(self) -> bool {
        matches!(
            self,
            Self::GameLauncher
                | Self::GameInstalls
                | Self::GameRunner
                | Self::GameLaunchArgs
                | Self::GameEnvironment
                | Self::GameSafeModeArgs
        )
    }

    /// Whether the name, the description or the name of one of the row's checkboxes matches
    /// `query`. An inactive query matches everything.
    pub fn matches(self, query: &FilterQuery) -> bool {
        query.keeps(&self.title()) || query.keeps(&self.description()) || self.matches_a_choice(query)
    }

    fn matches_a_choice(self, query: &FilterQuery) -> bool {
        match self {
            Self::ListingRowElements => {
                LISTING_ROW_ELEMENTS.into_iter().any(|element| query.keeps(&listing_row_element_label(element)))
            }
            Self::StatsCardSections => {
                StatsCardSection::ALL.into_iter().any(|section| query.keeps(&section_heading(section)))
            }
            _ => false,
        }
    }
}

/// The name of a listing row element, as its checkbox is labelled.
pub fn listing_row_element_label(element: ListingRowElement) -> Cow<'static, str> {
    match element {
        ListingRowElement::PersonalRating => t!("ui-replay-row_element_personal_rating"),
        ListingRowElement::MatchContribution => t!("ui-replay-row_element_match_contribution"),
        ListingRowElement::Division => t!("ui-replay-row_element_division"),
        ListingRowElement::Twitch => t!("ui-replay-row_element_twitch"),
        ListingRowElement::Damage => t!("ui-replay-row_element_damage"),
        ListingRowElement::Kills => t!("ui-replay-row_element_kills"),
        ListingRowElement::Time => t!("ui-replay-row_element_time"),
    }
}

/// The name of a replay grouping, as its choice is labelled.
pub fn replay_grouping_label(grouping: ReplayGrouping) -> Cow<'static, str> {
    match grouping {
        ReplayGrouping::Date => t!("ui-replay-group-date"),
        ReplayGrouping::Ship => t!("ui-replay-group-ship"),
        ReplayGrouping::None => t!("ui-replay-group-none"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(typed: &str) -> Vec<Setting> {
        let query = FilterQuery::new(typed);
        Setting::ALL.into_iter().filter(|setting| setting.matches(&query)).collect()
    }

    #[test]
    fn an_empty_or_blank_query_keeps_every_setting() {
        assert_eq!(kept(""), Setting::ALL);
        assert_eq!(kept("   "), Setting::ALL);
        assert!(!FilterQuery::new("  ").is_active());
    }

    #[test]
    fn a_query_reads_descriptions_in_any_case() {
        assert_eq!(kept("results table"), [Setting::ReplayColumns, Setting::ShowEntityId]);
        assert_eq!(kept("  VISIBLE COLUMNS "), [Setting::ReplayColumns]);
        assert!(kept("zzz").is_empty());
    }

    #[test]
    fn a_query_reads_the_names_of_a_rows_checkboxes() {
        assert_eq!(kept("\"battle time\""), [Setting::ListingRowElements]);
        assert_eq!(kept("\"opposing clans\""), [Setting::StatsCardSections]);
    }

    #[test]
    fn every_setting_belongs_to_a_listed_section() {
        for setting in Setting::ALL {
            assert!(SettingsSection::ALL.contains(&setting.section()), "{setting:?}");
        }
    }
}
