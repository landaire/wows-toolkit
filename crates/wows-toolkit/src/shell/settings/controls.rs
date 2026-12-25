//! The control each setting is changed with, and the line under it that reports on it.
//!
//! A control writes through `Services::settings`, which changes the snapshot every view reads and
//! saves the persisted row, so a change takes effect at once and holds across restarts. There is no apply step to forget.

use landaire_ui::MarkedTextProps;
use landaire_ui::TABULAR_CLASS;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_config::ReplaySettings;
use wows_toolkit_config::StatsCardSection;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::columns::reset_column_visibility;
use wows_toolkit_replay_data::replay_index::IndexMode;
use wows_toolkit_services::settings::StartupSettings;
use wows_toolkit_viewmodel::local_api;
use wows_toolkit_viewmodel::local_api::LocalApiSettings;
use wows_toolkit_viewmodel::settings::DataSharingMode;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wows_toolkit_viewmodel::settings::XrayHighlight;
use wows_toolkit_viewmodel::settings::ZoomFactor;
use wows_toolkit_viewmodel::settings::keys;
use wows_toolkit_viewmodel::settings_drawer::EXPORT_FORMATS;
use wows_toolkit_viewmodel::settings_drawer::LISTING_ROW_ELEMENTS;
use wows_toolkit_viewmodel::settings_drawer::REPLAY_GROUPINGS;
use wows_toolkit_viewmodel::settings_drawer::listing_row_element_label;
use wows_toolkit_viewmodel::settings_drawer::replay_grouping_label;
use wows_toolkit_viewmodel::stats::card::sections::section_heading;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::platform::ColorScheme;
use zgui::prelude::try_use_window;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::With;
use zgui::reactive::use_local_context;
use zgui::task::spawn_detached;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::focused_node;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::CheckboxProps;
use zgui_ui::Checked;
use zgui_ui::InputProps;
use zgui_ui::LabelProps;
use zgui_ui::SelectContentProps;
use zgui_ui::SelectItemProps;
use zgui_ui::SelectProps;
use zgui_ui::SelectTriggerProps;
use zgui_ui::SelectTriggerSize;
use zgui_ui::SelectValueProps;
use zgui_ui::SliderProps;
use zgui_ui::SpinnerProps;
use zgui_ui::SwitchProps;
use zgui_ui::SwitchSize;
use zgui_ui::prelude::Binding;

use crate::desktop;
use crate::i18n::LanguageCode;
use crate::icons::AppIconProps;
use crate::shell::Shell;
use crate::shell::settings::Setting;
use crate::shell::settings::cache::CachedBuildsProps;
use crate::shell::settings::defaults;
use crate::shell::settings::defaults::ArmorLightingDefaultsProps;
use crate::shell::settings::defaults::RendererCodecChoicesProps;
use crate::shell::settings::defaults::RendererTimingChoicesProps;
use crate::shell::settings::defaults::TrackerViewModeChoicesProps;
use crate::shell::settings::defaults::TrackerWinRateModeChoicesProps;
use crate::shell::settings::faults::SettingFault;
use crate::shell::settings::faults::setting_faults;
use crate::shell::settings::zoom_anchor::ZoomAnchor;
use crate::shell::twitch::TwitchPaste;
use crate::shell::twitch::TwitchStatus;
use crate::shell::update;
use crate::tabs::armor_viewer::viewport::XRAY_KEY;
use crate::tabs::stats::session::SessionScopeChoiceProps;
use crate::tabs::stats::session::scope_hint;
use crate::text_marks::marks;
use crate::theme::palette_choice;

const SHEET: &str = "wt-settings-controls";

const CSS: &str = css!(
    ".wt-settings__control-row {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        align-items: center;
        gap: 8px;
    }
    .wt-settings__control-stack {
        display: flex;
        flex-direction: column;
        gap: 8px;
    }
    .wt-settings__checks {
        display: grid;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        gap: 6px 12px;
    }
    .wt-settings__check {
        display: flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
    }
    .wt-settings__check .zui-checkbox { flex: none; }
    .wt-settings__choices {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        gap: 4px;
    }
    .wt-settings__choice[data-selected] {
        background-color: var(--lui-color-selection);
        border-color: var(--lui-color-accent);
        color: var(--lui-color-text-bright);
    }
    .wt-settings__language { width: 170px; }
    .wt-settings__field { width: 100%; }
    .wt-settings__path-tip {
        display: flex;
        flex: 1 1 160px;
        min-width: 160px;
    }
    .wt-settings__path {
        position: relative;
        flex: 1 1 auto;
        min-width: 0;
    }
    .wt-settings__path[data-shortened] .zui-input { color: transparent; }
    .wt-settings__path-shown {
        position: absolute;
        top: 0;
        right: 0;
        bottom: 0;
        left: 0;
        display: flex;
        flex-direction: row;
        align-items: center;
        padding: 0 9px;
        pointer-events: none;
        overflow: hidden;
        white-space: nowrap;
        font-size: 13px;
    }
    /* A path cut in the middle: its start gives way, and its last part only once nothing of the
       start is left. */
    .wt-settings__ends { display: flex; flex-direction: row; }
    .wt-settings__path-start, .wt-settings__path-end {
        min-width: 0;
        overflow: hidden;
        white-space: nowrap;
        text-overflow: ellipsis;
    }
    .wt-settings__path-start { flex: 0 1 auto; }
    .wt-settings__path-end { flex: none; max-width: 100%; }
    .wt-settings__path[data-invalid] .wt-settings__path-shown,
    .wt-settings__path[data-invalid] .zui-input { color: var(--wt-color-error); }
    .wt-settings__themes {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        gap: 6px;
    }
    /* Over the button's own size rules, which set a fixed height and centre one line. */
    .wt-settings__theme.zui-button[data-size] {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        justify-content: center;
        gap: 3px;
        width: 118px;
        height: auto;
        padding: 5px 6px;
    }
    .wt-settings__theme-name {
        flex: none;
        font-size: 11px;
        line-height: 14px;
        white-space: nowrap;
        overflow: hidden;
        text-overflow: ellipsis;
        max-width: 100%;
    }
    .wt-settings__swatches {
        display: flex;
        flex-direction: row;
        gap: 4px;
    }
    .wt-settings__swatch {
        width: 20px;
        height: 9px;
        border-radius: 1px;
    }
    .wt-settings__zoom-slider {
        width: 160px;
        padding: 0 8px;
    }
    .wt-settings__zoom-value {
        flex: none;
        min-width: 2.5em;
        font-size: 13px;
    }
    .wt-settings__line {
        min-width: 0;
        font-size: 13px;
    }
    .wt-settings__line--dim {
        font-size: 11px;
        color: var(--lui-color-text-dim);
    }
    .wt-settings__clip[data-error] { color: var(--wt-color-error); }
    .wt-settings__selectable { user-select: text; }
    .wt-settings__clip {
        flex: 1 1 0;
        min-width: 0;
        overflow: hidden;
        white-space: nowrap;
        text-overflow: ellipsis;
        font-size: 13px;
    }
    .wt-settings__twitch-status[data-tone=\"ok\"] { color: var(--wt-color-ok); }
    .wt-settings__twitch-status[data-tone=\"warn\"] { color: var(--wt-color-warn); }
    .wt-settings__twitch-status[data-tone=\"dim\"] { color: var(--lui-color-text-dim); }
    .wt-settings__twitch-status[data-tone=\"error\"] { color: var(--wt-color-error); }
    .wt-settings__note {
        font-size: 11px;
        color: var(--lui-color-text-dim);
    }
    .wt-settings__note[data-error] { color: var(--wt-color-error); }
    .wt-settings__row-control .zui-spinner {
        width: 14px;
        height: 14px;
    }"
);

/// Chatterino's login page: it mints a chat-scoped token, so the
/// toolkit does not host a login of its own.
const TWITCH_TOKEN_URL: &str = "https://chatterino.com/client_login";

/// The control a setting is changed with, beside or under its name. Nothing for a setting that is
/// only reported on.
#[component]
pub fn SettingControl(shell: Shell, setting: Setting, query: Signal<FilterQuery, LocalStorage>) -> impl IntoView {
    install_stylesheet(SHEET, CSS);

    let control = match setting {
        Setting::Language => AnyView::new(view! { LanguageSelect(shell = shell) }),
        Setting::DataSharing => AnyView::new(view! { DataSharingChoices(shell = shell) }),
        Setting::CodeIntegrity => code_integrity_choices(shell),
        Setting::Proxy => AnyView::new(view! {
            CommittedField(
                shell = shell,
                setting = setting,
                test_id = "proxy-url",
                placeholder = "http://host:port".to_owned(),
                read = |settings: &StartupSettings| settings.proxy_url.clone(),
                commit = UnsyncCallback::new(move |url: String| {
                    let unchanged = shell.services().settings.read_untracked(|settings| settings.proxy_url == url);
                    if unchanged == Some(false) {
                        shell.services().settings.edit(keys::PROXY_URL, |settings| {
                            settings.proxy_url = url.clone();
                            url
                        });
                        // Each request builds its client with the proxy, except the running poll.
                        shell.restart_twitch_poll();
                    }
                })
            )
        }),
        Setting::CheckForUpdates => setting_switch(
            shell,
            setting,
            "check-for-updates",
            |settings| settings.check_for_updates,
            |shell, on| {
                shell.services().settings.edit(keys::CHECK_FOR_UPDATES, |settings| {
                    settings.check_for_updates = on;
                    on
                });
                // Asked at once rather than at the next launch.
                if on {
                    update::check_unasked(shell.services(), shell);
                }
            },
        ),
        Setting::EnableLogging => setting_switch(
            shell,
            setting,
            "enable-logging",
            |settings| settings.enable_logging,
            |shell, on| {
                shell.services().settings.edit(keys::ENABLE_LOGGING, |settings| {
                    settings.enable_logging = on;
                    on
                });
            },
        ),
        Setting::DataFolder => AnyView::new(view! {
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Sm,
                attr:data-testid = "open-data-dir",
                on:click = move |_| desktop::open_data_directory()
            ) {
                AppIcon(glyph = Glyph::FolderOpen)
                text {{t!("ui-settings-wows-cache-open_folder").into_owned()}}
            }
        }),
        Setting::Theme => AnyView::new(view! { ThemeTiles(shell = shell) }),
        Setting::Zoom => AnyView::new(view! { ZoomRow(shell = shell) }),
        Setting::WowsDirectory => AnyView::new(view! { WowsDirectory(shell = shell) }),
        Setting::AutoDump => setting_switch(
            shell,
            setting,
            "cache-auto-dump",
            |settings| settings.auto_dump_game_data,
            |shell, on| {
                shell.services().settings.edit(keys::AUTO_DUMP_GAME_DATA, |settings| {
                    settings.auto_dump_game_data = on;
                    on
                });
                shell.services().game_data.set_auto_dump(on);
            },
        ),
        Setting::CacheDirectory => AnyView::new(view! { CacheDirectory(shell = shell) }),
        Setting::CachedBuilds => AnyView::new(view! { CachedBuilds(shell = shell) }),
        Setting::ReplayIndex => AnyView::new(view! { ReplayIndexControl(shell = shell) }),
        Setting::CurrentReplayPath => {
            let settings = shell.services().settings;
            let shown = move || {
                let path = settings.read(|settings| settings.current_replay_path.display().to_string());
                match path {
                    Some(path) if !path.is_empty() => path,
                    _ => t!("ui-settings-not_set").into_owned(),
                }
            };
            AnyView::new(view! {
                text(class = "wt-settings__line wt-settings__selectable", attr:data-testid = "settings-current-replay-path") {{shown}}
            })
        }
        Setting::ReplayColumns => replay_columns(shell, query),
        Setting::ShowEntityId => replay_switch(
            shell,
            setting,
            "show-entity-id",
            |replay| replay.show_entity_id,
            |replay, on| replay.show_entity_id = on,
        ),
        Setting::ShowDamageDealtBar => replay_switch(
            shell,
            setting,
            "show-damage-dealt-bar",
            |replay| replay.show_damage_dealt_bar,
            |replay, on| replay.show_damage_dealt_bar = on,
        ),
        Setting::ShowDamageReceivedBar => replay_switch(
            shell,
            setting,
            "show-damage-received-bar",
            |replay| replay.show_damage_received_bar,
            |replay, on| replay.show_damage_received_bar = on,
        ),
        Setting::ShowNationFlags => replay_switch(
            shell,
            setting,
            "show-nation-flags",
            |replay| replay.show_nation_flags,
            |replay, on| replay.show_nation_flags = on,
        ),
        Setting::ReplayPreviews => replay_switch(
            shell,
            setting,
            "enable-replay-previews",
            |replay| replay.enable_replay_previews,
            |replay, on| replay.enable_replay_previews = on,
        ),
        Setting::AutoExport => AnyView::new(view! { AutoExport(shell = shell) }),
        Setting::AutoLoadLatestReplay => setting_switch(
            shell,
            setting,
            "replay-auto-load-latest",
            |settings| settings.auto_load_latest_replay,
            |shell, on| {
                shell.services().settings.edit(keys::AUTO_LOAD_LATEST_REPLAY, |settings| {
                    settings.auto_load_latest_replay = on;
                    on
                });
            },
        ),
        Setting::AnonymizeNames => replay_switch(
            shell,
            setting,
            "replay-anonymize-names",
            |replay| replay.anonymize_player_names,
            |replay, on| replay.anonymize_player_names = on,
        ),
        Setting::ShowReplaysWithoutGameData => replay_switch(
            shell,
            setting,
            "replay-show-without-game-data",
            |replay| replay.show_replays_without_game_data,
            |replay, on| replay.show_replays_without_game_data = on,
        ),
        Setting::HideTestShipStats => replay_switch(
            shell,
            setting,
            "replay-hide-test-ship-stats",
            |replay| replay.hide_test_ship_stats_in_listing,
            |replay, on| replay.hide_test_ship_stats_in_listing = on,
        ),
        Setting::ReplayGrouping => AnyView::new(view! { ReplayGroupingChoices(shell = shell) }),
        Setting::GroupWinRateAllModes => replay_switch(
            shell,
            setting,
            "replay-group-win-rate-all-modes",
            |replay| replay.group_win_rate_all_modes,
            |replay, on| replay.group_win_rate_all_modes = on,
        ),
        Setting::ListingRowElements => listing_row_elements(shell, query),
        Setting::SessionScope => AnyView::new(view! { SessionScopeChoice(test_id = "settings-session-scope") }),
        Setting::StatsCardSections => stats_card_sections(shell, query),
        Setting::RendererLayers => defaults::renderer_layers(shell, query),
        Setting::RendererOwnShipRanges => defaults::own_ship_ranges(shell, query),
        Setting::RendererPreferCpu => defaults::render_switch(
            shell,
            setting,
            "settings-renderer-prefer-cpu",
            |saved| saved.prefer_cpu_encoder,
            |saved, on| saved.prefer_cpu_encoder = on,
        ),
        Setting::RendererIncludePreBattle => defaults::render_switch(
            shell,
            setting,
            "settings-renderer-include-pre-battle",
            |saved| saved.include_pre_battle,
            |saved, on| saved.include_pre_battle = on,
        ),
        Setting::RendererVideoTiming => AnyView::new(view! { RendererTimingChoices(shell = shell) }),
        Setting::RendererCodec => AnyView::new(view! { RendererCodecChoices(shell = shell) }),
        Setting::SuppressSoftwareEncodeWarning => setting_switch(
            shell,
            setting,
            "renderer-suppress-software-encode",
            |settings| settings.suppress_gpu_encoder_warning,
            |shell, on| {
                shell.services().settings.edit(keys::SUPPRESS_GPU_ENCODER_WARNING, |settings| {
                    settings.suppress_gpu_encoder_warning = on;
                    on
                });
            },
        ),
        Setting::TrackerViewMode => AnyView::new(view! { TrackerViewModeChoices(shell = shell) }),
        Setting::TrackerWinRateMode => AnyView::new(view! { TrackerWinRateModeChoices(shell = shell) }),
        Setting::TrackerShowDivisionMates => defaults::tracker_division_mates(shell, setting),
        Setting::DisplayName => AnyView::new(view! {
            CommittedField(
                shell = shell,
                setting = setting,
                test_id = "session-display-name",
                placeholder = t!("ui-collab-display_name_hint").into_owned(),
                read = |settings: &StartupSettings| settings.collab_display_name.clone(),
                commit = UnsyncCallback::new(move |name: String| {
                    let unchanged =
                        shell.services().settings.read_untracked(|settings| settings.collab_display_name == name);
                    if unchanged == Some(false) {
                        shell.services().settings.edit(keys::COLLAB_DISPLAY_NAME, |settings| {
                            settings.collab_display_name = name.clone();
                            name
                        });
                    }
                })
            )
        }),
        Setting::SuppressIpWarning => setting_switch(
            shell,
            setting,
            "session-suppress-ip-warning",
            |settings| settings.suppress_p2p_ip_warning,
            |shell, on| {
                shell.services().settings.edit(keys::SUPPRESS_P2P_IP_WARNING, |settings| {
                    settings.suppress_p2p_ip_warning = on;
                    on
                });
            },
        ),
        Setting::DisableAutoOpen => setting_switch(
            shell,
            setting,
            "session-disable-auto-open",
            |settings| settings.disable_auto_open_session_windows,
            |shell, on| {
                shell.services().settings.edit(keys::DISABLE_AUTO_OPEN_SESSION_WINDOWS, |settings| {
                    settings.disable_auto_open_session_windows = on;
                    on
                });
            },
        ),
        Setting::TwitchGetToken => AnyView::new(view! {
            Tooltip {
                TooltipTrigger {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::IconSm,
                        attr:data-testid = "twitch-get-token",
                        a11y:label = setting.title().into_owned(),
                        on:click = move |_| desktop::open_url(TWITCH_TOKEN_URL)
                    ) {
                        AppIcon(glyph = Glyph::AppWindow)
                    }
                }
                TooltipContent {{t!("ui-settings-twitch-get_token_tooltip").into_owned()}}
            }
        }),
        Setting::TwitchToken => AnyView::new(view! { TwitchTokenButton(shell = shell) }),
        Setting::TwitchChannel => AnyView::new(view! {
            CommittedField(
                shell = shell,
                setting = setting,
                test_id = "twitch-channel",
                placeholder = t!("ui-settings-twitch-monitored_channel").into_owned(),
                read = |settings: &StartupSettings| settings.twitch_channel.clone(),
                commit = UnsyncCallback::new(move |channel: String| shell.set_twitch_channel(channel))
            )
        }),
        Setting::McpEnabled => setting_switch(
            shell,
            setting,
            "mcp-enabled",
            |settings| settings.mcp.enabled,
            |shell, on| shell.set_mcp_enabled(on),
        ),
        Setting::McpStartOnLaunch => setting_switch(
            shell,
            setting,
            "mcp-start-on-launch",
            |settings| settings.mcp.start_on_launch,
            |shell, on| shell.set_mcp_start_on_launch(on),
        ),
        Setting::McpBindAddress => AnyView::new(view! {
            FollowingField(
                shell = shell,
                setting = setting,
                test_id = "mcp-bind-address",
                placeholder = "127.0.0.1".to_owned(),
                read = |settings: &StartupSettings| settings.mcp.bind_address.to_string(),
                commit = UnsyncCallback::new(move |text: String| shell.commit_mcp_address(text))
            )
        }),
        Setting::McpPort => AnyView::new(view! {
            FollowingField(
                shell = shell,
                setting = setting,
                test_id = "mcp-port",
                placeholder = t!("ui-settings-mcp-port_unset").into_owned(),
                read = |settings: &StartupSettings| settings.mcp.port.map(|port| port.to_string()).unwrap_or_default(),
                commit = UnsyncCallback::new(move |text: String| shell.commit_mcp_port(text))
            )
        }),
        Setting::LocalApiEnabled => setting_switch(
            shell,
            setting,
            "local-api-enabled",
            |settings| settings.local_api.enabled,
            |shell, on| shell.set_local_api_enabled(on),
        ),
        Setting::LocalApiPort => AnyView::new(view! {
            FollowingField(
                shell = shell,
                setting = setting,
                test_id = "local-api-port",
                placeholder = LocalApiSettings::DEFAULT_PORT.to_string(),
                read = |settings: &StartupSettings| settings.local_api.port.to_string(),
                commit = UnsyncCallback::new(move |text: String| shell.commit_local_api_port(text))
            )
        }),
        Setting::LocalApiDocs => AnyView::new(view! {
            Tooltip {
                TooltipTrigger {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::IconSm,
                        attr:data-testid = "local-api-docs",
                        a11y:label = setting.title().into_owned(),
                        on:click = move |_| desktop::open_url(local_api::DOCS_URL)
                    ) {
                        AppIcon(glyph = Glyph::SquareArrowOutUpRight)
                    }
                }
                TooltipContent {{local_api::DOCS_URL.to_owned()}}
            }
        }),
        Setting::ArmorShowArmorByDefault => setting_switch(
            shell,
            setting,
            "armor-show-armor-by-default",
            |settings| settings.model_show_armor,
            |shell, on| {
                shell.services().settings.edit(keys::MODEL_VIEWER_SHOW_ARMOR, |settings| {
                    settings.model_show_armor = on;
                    on
                });
            },
        ),
        Setting::ArmorXrayHighlight => AnyView::new(view! { XrayHighlightChoices(shell = shell) }),
        Setting::ArmorDisplayDefaults => defaults::armor_display_defaults(shell, query),
        Setting::ArmorOpacityDefaults => defaults::armor_opacity_defaults(shell),
        Setting::ArmorLightingDefaults => AnyView::new(view! { ArmorLightingDefaults(shell = shell) }),
        Setting::ArmorNoDefaults => return AnyView::new(()),
        Setting::UnpackerOutputDir => AnyView::new(view! { UnpackerOutputDir(shell = shell) }),
        Setting::GameLauncher
        | Setting::GameInstalls
        | Setting::GameRunner
        | Setting::GameLaunchArgs
        | Setting::GameEnvironment
        | Setting::GameSafeModeArgs => launcher_control(shell, setting),
    };

    AnyView::new(view! {
        box(class = "wt-settings__row-control") {
            {control}
        }
    })
}

/// The lines under a setting that report on it: each of its faults, or else a remark when there is
/// one.
#[component]
pub fn SettingNote(shell: Shell, setting: Setting, faults: Memo<Vec<SettingFault>>) -> impl IntoView {
    let services = shell.services();
    let locale = services.locale;
    let remark = move || -> Option<String> {
        locale.track();
        match setting {
            Setting::DataSharing => services.settings.read(|settings| settings.data_sharing.description().to_owned()),
            Setting::CodeIntegrity => Some(t!("ui-settings-app-code_integrity_tooltip").into_owned()),
            Setting::Zoom => Some(crate::zoom::shortcuts_hint()),
            Setting::SessionScope => Some(scope_hint(services.session)),
            Setting::TwitchToken => match shell.twitch.paste()? {
                TwitchPaste::Stored { who } => Some(t!("ui-settings-twitch-signed_in_as", who = who).into_owned()),
                // The fault says it.
                TwitchPaste::Refused { .. } => None,
            },
            _ => None,
        }
    };

    view! {
        for fault in move || faults.get(), key = |fault: &SettingFault| fault.clone() {
            text(class = "wt-settings__note", attr:data-testid = "settings-row-note", attr:data-error = "") {{move || {
                locale.track();
                fault.message()
            }}}
        }
        {move || faults.with(Vec::is_empty).then(remark).flatten().map(|remark| view! {
            text(class = "wt-settings__note", attr:data-testid = "settings-row-note") {{remark}}
        }.into_view())}
    }
}

/// The control of a launcher row. The launcher exists on Linux only, and its rows are never listed
/// elsewhere.
fn launcher_control(shell: Shell, setting: Setting) -> AnyView {
    #[cfg(target_os = "linux")]
    return crate::launcher::drawer::control(shell, setting);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (shell, setting);
        AnyView::new(())
    }
}

/// A switch for an on/off setting, named for a reader by the setting's title, which is the label
/// beside it.
fn setting_switch(
    shell: Shell,
    setting: Setting,
    test_id: &'static str,
    read: fn(&StartupSettings) -> bool,
    write: fn(Shell, bool),
) -> AnyView {
    let settings = shell.services().settings;
    // The drawer lists the settings only once they are loaded, so `None` is never read here.
    let on = Signal::derive_local(move || settings.read(read) == Some(true));

    AnyView::new(view! {
        Switch(
            checked = Binding::controlled(on, move |on: bool| write(shell, on)),
            size = SwitchSize::Sm,
            attr:data-testid = test_id,
            a11y:label = setting.title().into_owned()
        )
    })
}

/// A switch over one field of the replay settings, which are stored as one row.
fn replay_switch(
    shell: Shell,
    setting: Setting,
    test_id: &'static str,
    read: fn(&ReplaySettings) -> bool,
    write: fn(&mut ReplaySettings, bool),
) -> AnyView {
    let settings = shell.services().settings;
    let on = Signal::derive_local(move || settings.read(|settings| read(&settings.replay)) == Some(true));

    AnyView::new(view! {
        Switch(
            checked = Binding::controlled(on, move |on: bool| settings.edit_replay(|replay| write(replay, on))),
            size = SwitchSize::Sm,
            attr:data-testid = test_id,
            a11y:label = setting.title().into_owned()
        )
    })
}

fn replay_columns(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    let columns = ReplayColumn::ALL
        .into_iter()
        .map(|column| {
            let checked = Signal::derive_local(move || {
                Checked::from(settings.read(|settings| column.is_visible(&settings.replay)) == Some(true))
            });
            let set = UnsyncCallback::new(move |shown: bool| {
                settings.edit_replay(|replay| column.set_visible(replay, shown));
            });
            AnyView::new(view! {
                MarkedCheckbox(
                    label = column.visibility_label(),
                    test_id = format!("settings-replay-column-{}", column.storage_key()),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        column(class = "wt-settings__control-stack") {
            box(class = "wt-settings__checks") {
                {columns}
            }
            row(class = "wt-settings__control-row") {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    attr:data-testid = "settings-replay-reset-columns",
                    on:click = move |_| settings.edit_replay(reset_column_visibility)
                ) {
                    {t!("ui-replay-column-reset_visibility").into_owned()}
                }
            }
        }
    })
}

/// A checkbox per optional element of a replay listing row.
fn listing_row_elements(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    let elements = LISTING_ROW_ELEMENTS
        .into_iter()
        .map(|element| {
            let checked = Signal::derive_local(move || {
                Checked::from(
                    settings.read(|settings| settings.replay.listing_row_elements.shows(element)) == Some(true),
                )
            });
            let set = UnsyncCallback::new(move |shown: bool| {
                settings.edit_replay(|replay| replay.listing_row_elements.set(element, shown));
            });
            AnyView::new(view! {
                MarkedCheckbox(
                    label = listing_row_element_label(element).into_owned(),
                    test_id = format!("settings-row-element-{element:?}"),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        box(class = "wt-settings__checks") {
            {elements}
        }
    })
}

/// A checkbox per section of the stats card.
fn stats_card_sections(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    let sections = StatsCardSection::ALL
        .into_iter()
        .map(|section| {
            let checked = Signal::derive_local(move || {
                Checked::from(
                    settings.read(|settings| settings.replay.stats_card_sections.shows(section)) == Some(true),
                )
            });
            let set = UnsyncCallback::new(move |shown: bool| {
                settings.edit_replay(|replay| replay.stats_card_sections.set(section, shown));
            });
            AnyView::new(view! {
                MarkedCheckbox(
                    label = section_heading(section),
                    test_id = format!("settings-stats-card-section-{section:?}"),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        box(class = "wt-settings__checks") {
            {sections}
        }
    })
}

/// One of the checkboxes a row holds several of, with its label marked where the search matched it.
#[component]
pub(super) fn MarkedCheckbox(
    label: String,
    test_id: String,
    checked: Signal<Checked, LocalStorage>,
    set: UnsyncCallback<bool>,
    query: Signal<FilterQuery, LocalStorage>,
) -> impl IntoView {
    let control = NodeRef::new();
    let name = NodeRef::new();

    view! {
        row(class = "wt-settings__check") {
            Checkbox(
                checked = Binding::controlled(checked, move |checked: Checked| set.run(checked == Checked::Yes)),
                node_ref = control,
                labelled_by = name,
                attr:data-testid = test_id
            )
            Label(node_ref = name, control = control) {
                {move || {
                    let ranges = query.with(|query| marks(query, &label));
                    view! { MarkedText(text = label.clone(), ranges = ranges) }
                }}
            }
        }
    }
}

/// How the replay listing groups its replays, as three choices.
#[component]
fn ReplayGroupingChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.replay.grouping);

    view! {
        row(class = "wt-settings__choices") {
            for grouping in move || REPLAY_GROUPINGS.to_vec(), key = |grouping: &ReplayGrouping| *grouping as usize {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = format!("replay-grouping-{grouping:?}"),
                    attr:data-selected = move || (chosen() == Some(grouping)).then(String::new),
                    a11y:selected = move || chosen() == Some(grouping),
                    on:click = move |_| settings.edit_replay(|replay| replay.grouping = grouping)
                ) {
                    {replay_grouping_label(grouping).into_owned()}
                }
            }
        }
    }
}

/// When a hovered part's highlight in the Model Viewer shows through, as three choices.
#[component]
fn XrayHighlightChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.model_xray_highlight);

    view! {
        row(class = "wt-settings__choices") {
            for mode in move || XrayHighlight::ALL.to_vec(), key = |mode: &XrayHighlight| *mode as usize {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = format!("armor-xray-highlight-{mode:?}"),
                    attr:data-selected = move || (chosen() == Some(mode)).then(String::new),
                    a11y:selected = move || chosen() == Some(mode),
                    on:click = move |_| {
                        settings.edit(keys::MODEL_VIEWER_XRAY_HIGHLIGHT, |settings| {
                            settings.model_xray_highlight = mode;
                            mode
                        });
                    }
                ) {
                    {xray_label(mode)}
                }
            }
        }
    }
}

fn xray_label(mode: XrayHighlight) -> String {
    match mode {
        XrayHighlight::Always => t!("ui-armor-xray_always").into_owned(),
        XrayHighlight::WhileHeld => t!("ui-armor-xray_while_held", key = XRAY_KEY.label()).into_owned(),
        XrayHighlight::Off => t!("ui-armor-xray_off").into_owned(),
    }
}

/// The language the interface reads in.
#[component]
fn LanguageSelect(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    // No language chosen reads as English.
    let chosen = Signal::derive_local(move || {
        settings.read(|settings| settings.locale.clone()).flatten().unwrap_or_else(|| "en".to_owned())
    });

    view! {
        Select(value = Binding::controlled(chosen, move |code: String| shell.set_locale(LanguageCode::new(code)))) {
            SelectTrigger(
                size = SelectTriggerSize::Sm,
                label = Setting::Language.title().into_owned(),
                class = "wt-settings__language",
                attr:data-testid = "settings-language"
            ) {
                SelectValue()
            }
            SelectContent {
                for language in move || wt_translations::SUPPORTED_LANGUAGES.iter().collect::<Vec<_>>(), key = |language: &&wt_translations::LanguageInfo| language.code {
                    SelectItem(value = language.code, text = language.native_name) {
                        {language.native_name}
                    }
                }
            }
        }
    }
}

/// What may be shared, as three choices.
#[component]
fn DataSharingChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.data_sharing);

    view! {
        row(class = "wt-settings__choices") {
            for mode in move || DataSharingMode::ALL.to_vec(), key = |mode: &DataSharingMode| *mode as usize {
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            class = "wt-settings__choice",
                            attr:data-testid = format!("data-sharing-{mode:?}"),
                            attr:data-selected = move || (chosen() == Some(mode)).then(String::new),
                            a11y:selected = move || chosen() == Some(mode),
                            on:click = move |_| shell.adopt_data_sharing(mode)
                        ) {
                            {mode.label()}
                        }
                    }
                    TooltipContent {{mode.description()}}
                }
            }
        }
    }
}

/// Whether unsigned code may load into this process, which is the one mitigation with a
/// compatibility cost worth a choice.
///
/// Windows only: the policy does not exist elsewhere, and a control for one that cannot be applied
/// would be a control that does nothing. The change lands at the next launch, because the policy
/// cannot be lifted once a process has started, which is what the note says.
#[cfg(windows)]
fn code_integrity_choices(shell: Shell) -> AnyView {
    use wows_toolkit_hardening::CodeIntegrityPreference;

    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.code_integrity);

    AnyView::new(view! {
        row(class = "wt-settings__choices") {
            for choice in move || CodeIntegrityPreference::ALL.to_vec(), key = |choice: &CodeIntegrityPreference| *choice as usize {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = format!("code-integrity-{choice:?}"),
                    attr:data-selected = move || (chosen() == Some(choice)).then(String::new),
                    a11y:selected = move || chosen() == Some(choice),
                    on:click = move |_| {
                        shell.services().settings.edit(keys::CODE_INTEGRITY, |settings| {
                            settings.code_integrity = choice;
                            choice
                        });
                    }
                ) {
                    {t!(choice.key()).into_owned()}
                }
            }
        }
    })
}

/// Nothing, where the policy does not exist; the row is not listed there either.
#[cfg(not(windows))]
fn code_integrity_choices(_shell: Shell) -> AnyView {
    AnyView::new(())
}

/// A text field whose value is adopted when it is left or Enter is pressed, so a half-typed value
/// never reaches the database.
#[component]
fn CommittedField(
    shell: Shell,
    setting: Setting,
    test_id: &'static str,
    #[prop(into)] placeholder: String,
    read: fn(&StartupSettings) -> String,
    commit: UnsyncCallback<String>,
) -> impl IntoView {
    let value = RwSignal::new_local(shell.services().settings.read_untracked(read).unwrap_or_default());
    let adopt = move || commit.run(value.get_untracked().trim().to_owned());

    view! {
        Input(
            value = value,
            placeholder = placeholder,
            label = setting.title().into_owned(),
            class = "wt-settings__field",
            attr:data-testid = test_id,
            on:key_down = move |ev| {
                if ev.key == Key::Named(NamedKey::Enter) {
                    adopt();
                }
            },
            on:focus_out = move |_| adopt()
        )
    }
}

/// [`CommittedField`] for a setting the app also changes, such as a port chosen on first use: the
/// text follows the saved value whenever that changes.
#[component]
fn FollowingField(
    shell: Shell,
    setting: Setting,
    test_id: &'static str,
    #[prop(into)] placeholder: String,
    read: fn(&StartupSettings) -> String,
    commit: UnsyncCallback<String>,
) -> impl IntoView {
    let settings = shell.services().settings;
    let value = RwSignal::new_local(settings.read_untracked(read).unwrap_or_default());
    let following = RenderEffect::new(move |_| {
        if let Some(saved) = settings.read(read) {
            value.set(saved);
        }
    });
    on_cleanup_local(move || drop(following));
    let adopt = move || commit.run(value.get_untracked().trim().to_owned());

    view! {
        Input(
            value = value,
            placeholder = placeholder,
            label = setting.title().into_owned(),
            class = "wt-settings__field",
            attr:data-testid = test_id,
            on:key_down = move |ev| {
                if ev.key == Key::Named(NamedKey::Enter) {
                    adopt();
                }
            },
            on:focus_out = move |_| adopt()
        )
    }
}

/// A field for a directory. While it is not focused the path is drawn over it cut short, with the
/// whole path in a tooltip; the field stays under the drawing, its own text hidden rather than the
/// field, so a click still places the caret and Tab still reaches it.
#[component]
fn PathField(
    setting: Setting,
    test_id: &'static str,
    value: RwSignal<String, LocalStorage>,
    #[prop(into)] placeholder: String,
    #[prop(into)] invalid: Signal<bool, LocalStorage>,
    commit: UnsyncCallback<String>,
) -> impl IntoView {
    let field = NodeRef::new();
    let focused = focused_node();
    let editing = move || focused.get().is_some_and(|node| field.get() == Some(node));
    let adopt = move || commit.run(value.get_untracked().trim().to_owned());
    let placeholder_tip = placeholder.clone();
    let shortened = move || !editing() && !value.with(String::is_empty);
    let whole = move || {
        let path = value.get();
        if path.is_empty() { placeholder_tip.clone() } else { path }
    };

    view! {
        Tooltip {
            TooltipTrigger(class = "wt-settings__path-tip") {
                box(
                    class = "wt-settings__path",
                    attr:data-shortened = move || shortened().then(String::new),
                    attr:data-invalid = move || invalid.get().then(String::new)
                ) {
                    Input(
                        value = value,
                        placeholder = placeholder,
                        label = setting.title().into_owned(),
                        node_ref = field,
                        class = "wt-settings__field",
                        attr:data-testid = test_id,
                        on:key_down = move |ev| {
                            if ev.key == Key::Named(NamedKey::Enter) {
                                adopt();
                            }
                        },
                        on:focus_out = move |_| adopt()
                    )
                    // An empty field shows its own placeholder, which the overlay would draw a
                    // second time.
                    if move || !editing() && !value.with(String::is_empty) {
                        box(
                            class = "wt-settings__path-shown",
                            attr:data-testid = format!("settings-path-{setting:?}"),
                            a11y:hidden = true
                        ) {{path_ends(move || value.get())}}
                    } else {}
                }
            }
            TooltipContent {{whole.clone()}}
        }
    }
}

/// `path` cut in the middle where it does not fit, so both its start and its last part, which
/// names the directory, stay in view.
fn path_ends(path: impl Fn() -> String + Copy + 'static) -> impl IntoView {
    let start = move || split_last_part(&path()).0.to_owned();
    let end = move || split_last_part(&path()).1.to_owned();

    view! {
        text(class = "wt-settings__path-start") {{start}}
        text(class = "wt-settings__path-end") {{end}}
    }
}

/// `path` split before its last part. All of it is the last part when it has no separator.
fn split_last_part(path: &str) -> (&str, &str) {
    match path.trim_end_matches(['/', '\\']).rfind(['/', '\\']) {
        Some(at) => path.split_at(at),
        None => ("", path),
    }
}

/// The game directory, typed or browsed for.
#[component]
fn WowsDirectory(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let value = RwSignal::new_local(settings.read_untracked(|settings| settings.wows_dir.clone()).unwrap_or_default());
    let commit = UnsyncCallback::new(move |path: String| shell.apply_wows_dir(path));
    let browse = move |_: &mut zgui::view::EventCx<'_, zgui::view::events::Click>| {
        let asked = wows_toolkit_services::dialog::pick_folder("World of Warships directory");
        spawn_detached(async move {
            let Some(picked) = shell.chosen_path(asked).await else { return };
            if shell.is_unmounted() {
                return;
            }
            let path = picked.to_string_lossy().into_owned();
            value.try_set(path.clone());
            shell.apply_wows_dir(path);
        });
    };

    view! {
        row(class = "wt-settings__control-row") {
            PathField(
                setting = Setting::WowsDirectory,
                test_id = "wows-dir",
                value = value,
                placeholder = t!("ui-settings-wows-directory_hint").into_owned(),
                invalid = Signal::derive_local(move || !setting_faults(shell, Setting::WowsDirectory).is_empty()),
                commit = commit
            )
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, attr:data-testid = "wows-dir-browse", on:click = browse) {
                AppIcon(glyph = Glyph::FolderOpen)
                text {{t!("ui-settings-wows-browse").into_owned()}}
            }
        }
    }
}

/// Where the game-data cache is kept. Empty shows the default location as its placeholder, which
/// is what an empty setting means.
#[component]
fn CacheDirectory(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let value = RwSignal::new_local(
        settings.read_untracked(|settings| settings.game_data_cache_dir.clone()).unwrap_or_default(),
    );
    let placeholder =
        wows_toolkit_config::game_data_dump_base().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    // The measurement and the findings belong to the old directory, so they are dropped rather
    // than shown against the new one.
    let adopt = move |dir: String| {
        let unchanged = settings.read_untracked(|settings| settings.game_data_cache_dir == dir);
        if unchanged != Some(false) {
            return;
        }
        shell.services().game_data.set_cache_dir(&dir);
        settings.edit(keys::GAME_DATA_CACHE_DIR, |settings| {
            settings.game_data_cache_dir = dir.clone();
            dir
        });
        shell.cache.forget_findings();
    };
    let commit = UnsyncCallback::new(adopt);
    let browse = move |_: &mut zgui::view::EventCx<'_, zgui::view::events::Click>| {
        let asked = wows_toolkit_services::dialog::pick_folder("Game data cache directory");
        spawn_detached(async move {
            let Some(picked) = shell.chosen_path(asked).await else { return };
            if shell.is_unmounted() {
                return;
            }
            let path = picked.to_string_lossy().into_owned();
            value.try_set(path.clone());
            adopt(path);
        });
    };

    view! {
        row(class = "wt-settings__control-row") {
            PathField(
                setting = Setting::CacheDirectory,
                test_id = "cache-dir",
                value = value,
                placeholder = placeholder,
                invalid = false,
                commit = commit
            )
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, attr:data-testid = "cache-dir-browse", on:click = browse) {
                AppIcon(glyph = Glyph::FolderOpen)
                text {{t!("ui-settings-wows-cache-browse").into_owned()}}
            }
        }
    }
}

/// Where the Resource Unpacker writes extracted files. The unpacker sets it too, so the field
/// follows the saved value.
#[component]
fn UnpackerOutputDir(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let value =
        RwSignal::new_local(settings.read_untracked(|settings| settings.output_dir.clone()).unwrap_or_default());
    let following = RenderEffect::new(move |_| {
        if let Some(saved) = settings.read(|settings| settings.output_dir.clone()) {
            value.set(saved);
        }
    });
    on_cleanup_local(move || drop(following));
    let adopt = move |dir: String| {
        let unchanged = settings.read_untracked(|settings| settings.output_dir == dir);
        if unchanged != Some(false) {
            return;
        }
        settings.edit(keys::OUTPUT_DIR, |settings| {
            settings.output_dir = dir.clone();
            dir
        });
    };
    let commit = UnsyncCallback::new(adopt);
    let browse = move |_: &mut zgui::view::EventCx<'_, zgui::view::events::Click>| {
        let asked = wows_toolkit_services::dialog::pick_folder(&t!("ui-unpacker-extraction_output"));
        spawn_detached(async move {
            let Some(picked) = shell.chosen_path(asked).await else { return };
            if shell.is_unmounted() {
                return;
            }
            adopt(picked.to_string_lossy().into_owned());
        });
    };

    view! {
        row(class = "wt-settings__control-row") {
            PathField(
                setting = Setting::UnpackerOutputDir,
                test_id = "unpacker-output-dir",
                value = value,
                placeholder = t!("ui-unpacker-output_dir_hint").into_owned(),
                invalid = false,
                commit = commit
            )
            Button(variant = ButtonVariant::Outline, size = ButtonSize::Sm, attr:data-testid = "unpacker-output-dir-browse", on:click = browse) {
                AppIcon(glyph = Glyph::FolderOpen)
                text {{t!("ui-settings-wows-browse").into_owned()}}
            }
        }
    }
}

/// The palettes, three tiles to a row. A tile under the pointer previews its palette on the whole
/// window until the pointer leaves it.
#[component]
fn ThemeTiles(shell: Shell) -> impl IntoView {
    let appearance = shell.appearance;
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.theme);
    let desktop = try_use_window().map(|window| window.color_scheme());
    let desktop_appearance = move || match desktop.as_ref().map(|scheme| scheme.get()) {
        Some(ColorScheme::Dark) => landaire_ui::Appearance::Dark,
        _ => landaire_ui::Appearance::Light,
    };

    // A tile the search takes away, or the drawer closing over, never reports the pointer leaving.
    on_cleanup_local(move || {
        if appearance.theme_preview.try_get_untracked().flatten().is_some() {
            appearance.theme_preview.set(None);
        }
    });

    view! {
        row(class = "wt-settings__themes") {
            for choice in move || ThemeChoice::ALL.to_vec(), key = |choice: &ThemeChoice| *choice as usize {
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            class = "wt-settings__choice wt-settings__theme",
                            attr:data-testid = format!("theme-choice-{choice:?}"),
                            attr:data-selected = move || (chosen() == Some(choice)).then(String::new),
                            a11y:selected = move || chosen() == Some(choice),
                            a11y:label = choice.label(),
                            // On a pointer move rather than on entry: a zoom change rescales the
                            // page under a still pointer, and a tile that lands under it was not
                            // pointed at.
                            on:pointer_move = move |_| {
                                if appearance.theme_preview.get_untracked() != Some(choice) {
                                    appearance.theme_preview.set(Some(choice));
                                }
                            },
                            on:pointer_leave = move |_| {
                                if appearance.theme_preview.get_untracked() == Some(choice) {
                                    appearance.theme_preview.set(None);
                                }
                            },
                            on:click = move |_| shell.set_theme(choice)
                        ) {
                            text(class = "wt-settings__theme-name", attr:data-testid = format!("theme-name-{choice:?}")) {{choice.label()}}
                            row(class = "wt-settings__swatches") {
                                for swatch in move || swatches(choice, desktop_appearance()).into_iter().enumerate().collect::<Vec<_>>(), key = |swatch: &(usize, landaire_ui::Rgb)| swatch.0 {
                                    box(class = "wt-settings__swatch", style:background-color = swatch.1.to_string())
                                }
                            }
                        }
                    }
                    TooltipContent {{move || theme_tip(choice, desktop_appearance())}}
                }
            }
        }
    }
}

/// The surface, panel, text and accent of the palette `choice` draws with on `desktop`.
fn swatches(choice: ThemeChoice, desktop: landaire_ui::Appearance) -> [landaire_ui::Rgb; 4] {
    let palette = palette_choice(choice).palette(desktop);
    [palette.surface, palette.panel, palette.text, palette.accent]
}

/// The palette's name and its four colours, for the tile's tooltip.
fn theme_tip(choice: ThemeChoice, desktop: landaire_ui::Appearance) -> String {
    let colors = swatches(choice, desktop).iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");

    format!("{}  {colors}", choice.label())
}

/// The zoom slider, the value it shows and its reset.
///
/// A drag applies when it ends rather than as it moves. Applying rescales the whole window, this
/// slider included, so the track would move under a pointer that has not, and every step would
/// reflow the page under it. A key applies at once: there is no drag to wait out.
#[component]
fn ZoomRow(shell: Shell) -> impl IntoView {
    let anchor = use_local_context::<ZoomAnchor>().expect("the zoom row is inside the settings list");
    let zoom = shell.appearance.zoom;
    let shown = RwSignal::new_local(f64::from(zoom.get_untracked().get()));
    let dragging = RwSignal::new_local(false);

    // A zoom set elsewhere, by a shortcut or the reset, moves the slider.
    let following = RenderEffect::new(move |_| {
        let now = f64::from(zoom.get().get());
        if !dragging.get_untracked() {
            shown.set(now);
        }
    });
    on_cleanup_local(move || drop(following));

    let apply = move || {
        let wanted = ZoomFactor::new(shown.get_untracked() as f32);
        if wanted != zoom.get_untracked() {
            shell.set_zoom(wanted);
        }
    };

    view! {
        row(class = "wt-settings__control-row") {
            box(class = "wt-settings__zoom-slider", node_ref = anchor.slider, attr:data-testid = "zoom-slider") {
                Slider(
                    value = shown,
                    min = f64::from(ZoomFactor::MIN.get()),
                    max = f64::from(ZoomFactor::MAX.get()),
                    step = 0.05,
                    label = Setting::Zoom.title().into_owned(),
                    attr:data-testid = "zoom-slider-control",
                    on:pointer_down = move |_| dragging.set(true),
                    on:pointer_up = move |_| {
                        dragging.set(false);
                        apply();
                    },
                    on:pointer_cancel = move |_| {
                        dragging.set(false);
                        apply();
                    },
                    // After the slider's own handler has moved the value.
                    on:key_down = move |_| apply()
                )
            }
            // Wide enough for "2.00" at any zoom, so the reset button holds still.
            text(class = "wt-settings__zoom-value", class = TABULAR_CLASS, attr:data-testid = "zoom-value") {{
                move || format!("{:.2}", shown.get())
            }}
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Sm,
                attr:data-testid = "reset-zoom",
                on:click = move |_| shell.set_zoom(ZoomFactor::DEFAULT)
            ) {
                {t!("ui-buttons-reset").into_owned()}
            }
        }
    }
}

/// Building the replay index, and how far a build or the replays tab's forced re-index has got.
/// Refused without a game directory, since the replays are under it.
#[component]
fn ReplayIndexControl(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let index = shell.replay_index;
    let has_dir = move || settings.read(|settings| !settings.wows_dir.is_empty()) == Some(true);
    let refused = Signal::derive_local(move || !has_dir() || index.is_indexing());
    let progress = move || {
        index.shown_progress().map(|step| {
            if step.skipped > 0 {
                t!(
                    "ui-settings-index-progress_skipped",
                    done = step.done,
                    total = step.total,
                    skipped = step.skipped,
                    failed = step.failed
                )
                .into_owned()
            } else {
                t!("ui-settings-index-progress", done = step.done, total = step.total, failed = step.failed)
                    .into_owned()
            }
        })
    };

    view! {
        column(class = "wt-settings__control-stack") {
            row(class = "wt-settings__control-row") {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    disabled = refused,
                    attr:data-testid = "index-build",
                    on:click = move |_| shell.build_replay_index(IndexMode::FillGaps)
                ) {
                    {t!("ui-settings-index-build").into_owned()}
                }
                // For rows an older parse decoded through constants that did not fit: nothing else
                // can correct them.
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            disabled = refused,
                            attr:data-testid = "index-rebuild",
                            on:click = move |_| shell.build_replay_index(IndexMode::RefreshAll)
                        ) {
                            {t!("ui-settings-index-rebuild").into_owned()}
                        }
                    }
                    TooltipContent {{t!("ui-settings-index-rebuild_hint").into_owned()}}
                }
                if move || index.is_indexing() {
                    Spinner(label = t!("ui-app-status_indexing").into_owned())
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        attr:data-testid = "index-stop",
                        on:click = move |_| index.stop()
                    ) {
                        {t!("ui-buttons-stop").into_owned()}
                    }
                } else {}
            }
            {move || progress().map(|said| view! {
                text(class = "wt-settings__line wt-settings__line--dim", class = TABULAR_CLASS) {{said}}
            }.into_view())}
            {move || index.outcome().map(|said| view! {
                text(class = "wt-settings__line wt-settings__line--dim") {{said}}
            }.into_view())}
        }
    }
}

/// Whether to write a file per battle, in which format, and where.
///
/// The directory is shown rather than typed: a path typed into a field is only checked when it is
/// left, and one that does not exist reads as working until the first battle fails to write. The
/// shell looks for it; `faults` reports what it found.
#[component]
fn AutoExport(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let enabled =
        Signal::derive_local(move || settings.read(|settings| settings.replay.auto_export_data) == Some(true));
    let chosen = move || settings.read(|settings| settings.replay.auto_export_format);
    let directory = move || settings.read(|settings| settings.replay.auto_export_path.clone()).unwrap_or_default();
    let shown = move || {
        let directory = directory();
        if directory.is_empty() { t!("ui-settings-not_set").into_owned() } else { directory }
    };
    let choose = move |_: &mut zgui::view::EventCx<'_, zgui::view::events::Click>| {
        let asked = wows_toolkit_services::dialog::pick_folder(&t!("ui-settings-replay-export_path_hint"));
        spawn_detached(async move {
            let Some(directory) = shell.chosen_path(asked).await else { return };
            let directory = directory.to_string_lossy().into_owned();
            settings.edit_replay(|replay| replay.auto_export_path = directory);
        });
    };

    view! {
        column(class = "wt-settings__control-stack") {
            row(class = "wt-settings__control-row") {
                Switch(
                    checked = Binding::controlled(enabled, move |on: bool| settings.edit_replay(|replay| replay.auto_export_data = on)),
                    size = SwitchSize::Sm,
                    attr:data-testid = "auto-export-data",
                    a11y:label = Setting::AutoExport.title().into_owned()
                )
                row(class = "wt-settings__choices") {
                    for format in move || EXPORT_FORMATS.to_vec(), key = |format: &wows_toolkit_config::ReplayExportFormat| *format as usize {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            class = "wt-settings__choice",
                            disabled = Signal::derive_local(move || !enabled.get()),
                            attr:data-testid = format!("auto-export-format-{}", format.as_str()),
                            attr:data-selected = move || (chosen() == Some(format)).then(String::new),
                            a11y:selected = move || chosen() == Some(format),
                            on:click = move |_| settings.edit_replay(|replay| replay.auto_export_format = format)
                        ) {
                            {format.as_str().to_owned()}
                        }
                    }
                }
            }
            row(class = "wt-settings__control-row") {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    disabled = Signal::derive_local(move || !enabled.get()),
                    attr:data-testid = "auto-export-choose",
                    on:click = choose
                ) {
                    {t!("ui-buttons-choose").into_owned()}
                }
                Tooltip {
                    TooltipTrigger(class = "wt-settings__clip") {
                        box(
                            class = "wt-settings__clip wt-settings__ends",
                            attr:data-testid = "settings-auto-export-path",
                            attr:data-error = move || (!setting_faults(shell, Setting::AutoExport).is_empty()).then(String::new)
                        ) {{path_ends(shown)}}
                    }
                    TooltipContent {{shown}}
                }
            }
        }
    }
}

/// The paste button for a Twitch credential: what Twitch made of the stored one, and what the last
/// paste made of the clipboard, as one of four states.
#[component]
fn TwitchTokenButton(shell: Shell) -> impl IntoView {
    let twitch = shell.twitch;
    let pasted_wrong = move || matches!(twitch.paste(), Some(TwitchPaste::Refused { .. }));
    let label = move || {
        let key = if pasted_wrong() {
            "ui-settings-twitch-paste_token_invalid"
        } else {
            match twitch.status() {
                TwitchStatus::Unset => "ui-settings-twitch-paste_token_no_token",
                TwitchStatus::Checking => "ui-settings-twitch-paste_token_unvalidated",
                TwitchStatus::Accepted { .. } => "ui-settings-twitch-paste_token_valid",
                TwitchStatus::Refused => "ui-settings-twitch-paste_token_invalid",
                TwitchStatus::Unavailable { .. } => "ui-settings-twitch-paste_token_unavailable",
            }
        };
        t!(key).into_owned()
    };
    // The glyph beside the label, and its tone.
    let status = move || -> (Glyph, &'static str) {
        if pasted_wrong() {
            return (Glyph::CircleX, "error");
        }
        match twitch.status() {
            TwitchStatus::Unset | TwitchStatus::Unavailable { .. } => (Glyph::TriangleAlert, "warn"),
            // Nothing has been proven either way yet, so nothing is claimed.
            TwitchStatus::Checking => (Glyph::Clock, "dim"),
            TwitchStatus::Accepted { .. } => (Glyph::CircleCheck, "ok"),
            TwitchStatus::Refused => (Glyph::CircleX, "error"),
        }
    };

    view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    attr:data-testid = "twitch-paste-token",
                    on:click = move |_| shell.paste_twitch_token()
                ) {
                    AppIcon(glyph = Glyph::ClipboardList)
                    text {{label}}
                    box(class = "wt-settings__twitch-status", attr:data-tone = move || Some(status().1.to_owned())) {
                        AppIcon(glyph = Signal::derive_local(move || status().0))
                    }
                }
            }
            TooltipContent {{t!("ui-settings-twitch-paste_token_tooltip").into_owned()}}
        }
    }
}
