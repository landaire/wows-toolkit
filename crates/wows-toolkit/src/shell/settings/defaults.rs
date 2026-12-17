//! The controls of the rows whose values live in a store of their own rather than one settings key:
//! the defaults a renderer viewport and a Model Viewer pane open with, and the Player Tracker's
//! roster view. Each writes the same field its tab writes, so both show the same value.

use landaire_ui::SliderFieldProps;
use landaire_ui::SliderLabelPlacement;
use landaire_ui::SliderRange;
use wows_minimap_renderer::ExportTiming;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::SavedRenderOptions;
use wows_minimap_renderer::VideoCodec;
use wows_minimap_renderer::toggles::TOGGLES;
use wows_toolkit_armor::upload::DisplaySettings;
use wows_toolkit_armor::viewport::types::LightingSettings;
use wows_toolkit_config::queries::ArmorViewerDefaultsRow;
use wows_toolkit_config::queries::SavedLighting;
use wows_toolkit_replay_data::replay_render::export::encoder_status;
use wows_toolkit_replay_data::replay_render::options::adopt_saved_defaults;
use wows_toolkit_viewmodel::player_tracker::live::CurrentMatchViewMode;
use wows_toolkit_viewmodel::player_tracker::live::WinRateMode;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wt_translations::t;
use zgui::component;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::Signal;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::Checked;
use zgui_ui::SwitchProps;
use zgui_ui::SwitchSize;
use zgui_ui::prelude::Binding;

use crate::services::Settings;
use crate::shell::Shell;
use crate::shell::settings::Setting;
use crate::shell::settings::controls::MarkedCheckboxProps;
use crate::tabs::player_tracker::model::save_show_division_mates;
use crate::tabs::player_tracker::model::save_view_mode;
use crate::tabs::player_tracker::model::save_win_rate_mode;
use crate::windows::renderer::options::Rung;
use crate::windows::renderer::options::in_length_mode;
use crate::windows::renderer::options::in_speed_mode;
use crate::windows::renderer::options::ladder;

/// A saved on/off field of the renderer defaults, as its row lists it.
struct RenderField {
    test_id: &'static str,
    label_key: &'static str,
    read: fn(&SavedRenderOptions) -> bool,
    write: fn(&mut SavedRenderOptions, bool),
}

/// The range circles the recording player's ship opens with.
const OWN_SHIP_RANGES: [RenderField; 6] = [
    RenderField {
        test_id: "settings-renderer-range-detection",
        label_key: "ui-renderer-context-detection",
        read: |saved| saved.show_self_detection_range,
        write: |saved, on| saved.show_self_detection_range = on,
    },
    RenderField {
        test_id: "settings-renderer-range-main-battery",
        label_key: "ui-renderer-context-main_battery",
        read: |saved| saved.show_self_main_battery_range,
        write: |saved, on| saved.show_self_main_battery_range = on,
    },
    RenderField {
        test_id: "settings-renderer-range-secondary",
        label_key: "ui-renderer-context-secondary",
        read: |saved| saved.show_self_secondary_range,
        write: |saved, on| saved.show_self_secondary_range = on,
    },
    RenderField {
        test_id: "settings-renderer-range-torpedo",
        label_key: "ui-renderer-context-torpedo",
        read: |saved| saved.show_self_torpedo_range,
        write: |saved, on| saved.show_self_torpedo_range = on,
    },
    RenderField {
        test_id: "settings-renderer-range-radar",
        label_key: "ui-renderer-context-radar",
        read: |saved| saved.show_self_radar_range,
        write: |saved, on| saved.show_self_radar_range = on,
    },
    RenderField {
        test_id: "settings-renderer-range-hydro",
        label_key: "ui-renderer-context-hydro",
        read: |saved| saved.show_self_hydro_range,
        write: |saved, on| saved.show_self_hydro_range = on,
    },
];

/// A saved on/off field of the Model Viewer defaults, as its row lists it.
struct ArmorField {
    test_id: &'static str,
    label_key: &'static str,
    read: fn(&ArmorViewerDefaultsRow) -> bool,
    write: fn(&mut ArmorViewerDefaultsRow, bool),
}

/// The on/off display defaults a new Model Viewer pane opens with.
const ARMOR_DISPLAY: [ArmorField; 8] = [
    ArmorField {
        test_id: "settings-armor-legend",
        label_key: "ui-armor-show_armor_thickness",
        read: |row| row.show_legend,
        write: |row, on| row.show_legend = on,
    },
    ArmorField {
        test_id: "settings-armor-plate-edges",
        label_key: "ui-armor-plate_edges",
        read: |row| row.show_plate_edges,
        write: |row, on| row.show_plate_edges = on,
    },
    ArmorField {
        test_id: "settings-armor-zero-mm",
        label_key: "ui-armor-zero_mm_plates",
        read: |row| row.show_zero_mm,
        write: |row, on| row.show_zero_mm = on,
    },
    ArmorField {
        test_id: "settings-armor-waterline",
        label_key: "ui-armor-waterline",
        read: |row| row.show_waterline,
        write: |row, on| row.show_waterline = on,
    },
    ArmorField {
        test_id: "settings-armor-opaque-hull",
        label_key: "ui-armor-opaque_hull",
        read: |row| row.hull_opaque,
        write: |row, on| row.hull_opaque = on,
    },
    ArmorField {
        test_id: "settings-armor-hull-all-visible",
        label_key: "ui-settings-armor-hull_all_visible",
        read: |row| row.hull_all_visible,
        write: |row, on| row.hull_all_visible = on,
    },
    ArmorField {
        test_id: "settings-armor-armor-all-visible",
        label_key: "ui-settings-armor-armor_all_visible",
        read: |row| row.armor_all_visible,
        write: |row, on| row.armor_all_visible = on,
    },
    ArmorField {
        test_id: "settings-armor-splash-boxes",
        label_key: "ui-armor-splash_boxes",
        read: |row| row.show_splash_boxes,
        write: |row, on| row.show_splash_boxes = on,
    },
];

/// The names of the checkboxes `setting`'s row holds, for the search.
pub fn choice_labels(setting: Setting) -> Vec<String> {
    match setting {
        Setting::RendererLayers => TOGGLES.iter().map(|toggle| t!(toggle.label_key).into_owned()).collect(),
        Setting::RendererOwnShipRanges => {
            OWN_SHIP_RANGES.iter().map(|field| t!(field.label_key).into_owned()).collect()
        }
        Setting::ArmorDisplayDefaults => ARMOR_DISPLAY.iter().map(|field| t!(field.label_key).into_owned()).collect(),
        _ => Vec::new(),
    }
}

/// A checkbox per display toggle a new renderer viewport opens with.
pub fn renderer_layers(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    // The toggles read the options a saved row opens a viewport with, so each is read the way the
    // renderer's own list reads it.
    let shown = Memo::new(move |_| settings.read(|settings| shown_layers(&settings.render_defaults)));
    let boxes = TOGGLES
        .iter()
        .enumerate()
        .map(|(index, toggle)| {
            let checked = Signal::derive_local(move || {
                Checked::from(shown.with(|shown| shown.as_ref().map(|shown| shown[index])) == Some(true))
            });
            let set = UnsyncCallback::new(move |on: bool| {
                settings.edit_render_defaults(
                    |saved| {
                        let mut options = RenderOptions::default();
                        let mut show_dead_ships = saved.show_dead_ships;
                        adopt_saved_defaults(saved, &mut options, &mut show_dead_ships);
                        (toggle.write)(&mut options, &mut show_dead_ships, on);
                        saved.read_from(&options);
                        saved.show_dead_ships = show_dead_ships;
                    },
                    |_| {},
                );
            });
            AnyView::new(view! {
                MarkedCheckbox(
                    label = t!(toggle.label_key).into_owned(),
                    test_id = format!("settings-{}", toggle.id),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        box(class = "wt-settings__checks") {
            {boxes}
        }
    })
}

/// What each display toggle reads on the options `saved` opens a viewport with.
fn shown_layers(saved: &SavedRenderOptions) -> Vec<bool> {
    let mut options = RenderOptions::default();
    let mut show_dead_ships = saved.show_dead_ships;
    adopt_saved_defaults(saved, &mut options, &mut show_dead_ships);

    TOGGLES.iter().map(|toggle| (toggle.read)(&options, show_dead_ships)).collect()
}

/// A checkbox per range circle the recording player's ship opens with.
pub fn own_ship_ranges(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    let boxes = OWN_SHIP_RANGES
        .iter()
        .map(|field| {
            let read = field.read;
            let write = field.write;
            let checked = Signal::derive_local(move || {
                Checked::from(settings.read(|settings| read(&settings.render_defaults)) == Some(true))
            });
            let set =
                UnsyncCallback::new(move |on: bool| settings.edit_render_defaults(|saved| write(saved, on), |_| {}));
            AnyView::new(view! {
                MarkedCheckbox(
                    label = t!(field.label_key).into_owned(),
                    test_id = field.test_id.to_owned(),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        box(class = "wt-settings__checks") {
            {boxes}
        }
    })
}

/// A switch over one on/off field of the renderer defaults.
pub fn render_switch(
    shell: Shell,
    setting: Setting,
    test_id: &'static str,
    read: fn(&SavedRenderOptions) -> bool,
    write: fn(&mut SavedRenderOptions, bool),
) -> AnyView {
    let settings = shell.services().settings;
    let on = Signal::derive_local(move || settings.read(|settings| read(&settings.render_defaults)) == Some(true));

    AnyView::new(view! {
        Switch(
            checked = Binding::controlled(on, move |on: bool| settings.edit_render_defaults(|saved| write(saved, on), |_| {})),
            size = SwitchSize::Sm,
            attr:data-testid = test_id,
            a11y:label = setting.title().into_owned()
        )
    })
}

/// The codec an export encodes with: Auto, or one this machine can encode with.
#[component]
pub fn RendererCodecChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.render_defaults.video_codec);
    let mut codecs: Vec<Option<VideoCodec>> = vec![None];
    codecs.extend(encoder_status().supported_codecs().map(Some));
    let label = move |codec: Option<VideoCodec>| match codec {
        Some(codec) => codec.display_name().to_owned(),
        // Auto names the codec it would pick, as the renderer's own choice does.
        None => {
            let prefer_cpu = settings.read(|settings| settings.render_defaults.prefer_cpu_encoder) == Some(true);
            format!(
                "{} ({})",
                t!("ui-renderer-settings-codec_auto"),
                encoder_status().best_codec(prefer_cpu).display_name()
            )
        }
    };
    let test_id = |codec: Option<VideoCodec>| match codec {
        Some(codec) => format!("settings-renderer-codec-{}", codec as usize),
        None => "settings-renderer-codec-auto".to_owned(),
    };

    view! {
        row(class = "wt-settings__choices") {
            for codec in move || codecs.clone(), key = |codec: &Option<VideoCodec>| *codec {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = test_id(codec),
                    attr:data-selected = move || (chosen() == Some(codec)).then(String::new),
                    a11y:selected = move || chosen() == Some(codec),
                    on:click = move |_| settings.edit_render_defaults(|saved| saved.video_codec = codec, |_| {})
                ) {
                    {move || label(codec)}
                }
            }
        }
    }
}

/// One way the export's video timing is given, as a button of the drawer.
#[derive(Clone, Copy)]
struct TimingMode {
    test_id: &'static str,
    label_key: &'static str,
    /// The timing in this mode. A timing already in it is kept.
    apply: fn(ExportTiming) -> ExportTiming,
}

/// How an export maps the battle onto the video: fitted into a length or played at a speed, and
/// the length or speed itself.
#[component]
pub fn RendererTimingChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let timing = move || settings.read(|settings| settings.render_defaults.export_timing);
    let set = move |timing: ExportTiming| settings.edit_render_defaults(|saved| saved.export_timing = timing, |_| {});
    let modes = [
        TimingMode {
            test_id: "settings-renderer-timing-length",
            label_key: "ui-renderer-settings-export_timing_length",
            apply: in_length_mode,
        },
        TimingMode {
            test_id: "settings-renderer-timing-speed",
            label_key: "ui-renderer-settings-export_timing_speed",
            apply: in_speed_mode,
        },
    ];

    view! {
        column(class = "wt-settings__control-stack") {
            row(class = "wt-settings__choices") {
                for mode in move || modes.to_vec(), key = |mode: &TimingMode| mode.test_id {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        class = "wt-settings__choice",
                        attr:data-testid = mode.test_id,
                        attr:data-selected = move || timing().is_some_and(|now| (mode.apply)(now) == now).then(String::new),
                        a11y:selected = move || timing().is_some_and(|now| (mode.apply)(now) == now),
                        on:click = move |_| {
                            if let Some(now) = timing() {
                                set((mode.apply)(now));
                            }
                        }
                    ) {
                        {t!(mode.label_key).into_owned()}
                    }
                }
            }
            row(class = "wt-settings__choices") {
                for rung in move || timing().map(ladder).unwrap_or_default(), key = |rung: &Rung| rung.test_id.clone() {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        class = "wt-settings__choice",
                        attr:data-testid = format!("settings-{}", rung.test_id),
                        attr:data-selected = move || (timing() == Some(rung.timing)).then(String::new),
                        a11y:selected = move || timing() == Some(rung.timing),
                        on:click = move |_| set(rung.timing)
                    ) {
                        {rung.label.clone()}
                    }
                }
            }
        }
    }
}

/// How much of each player the Current Match roster shows.
#[component]
pub fn TrackerViewModeChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.tracker_view_modes.current_match_view_mode);

    view! {
        row(class = "wt-settings__choices") {
            for mode in move || CurrentMatchViewMode::ALL.to_vec(), key = |mode: &CurrentMatchViewMode| *mode as usize {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = format!("settings-tracker-view-mode-{mode:?}"),
                    attr:data-selected = move || (chosen() == Some(mode)).then(String::new),
                    a11y:selected = move || chosen() == Some(mode),
                    on:click = move |_| save_view_mode(settings, mode)
                ) {
                    {t!(mode.label_key()).into_owned()}
                }
            }
        }
    }
}

/// Which scope the Current Match roster's figures come from.
#[component]
pub fn TrackerWinRateModeChoices(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    let chosen = move || settings.read(|settings| settings.tracker_view_modes.win_rate_mode);

    view! {
        row(class = "wt-settings__choices") {
            for mode in move || WinRateMode::ALL.to_vec(), key = |mode: &WinRateMode| *mode as usize {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    class = "wt-settings__choice",
                    attr:data-testid = format!("settings-tracker-win-rate-mode-{mode:?}"),
                    attr:data-selected = move || (chosen() == Some(mode)).then(String::new),
                    a11y:selected = move || chosen() == Some(mode),
                    on:click = move |_| save_win_rate_mode(settings, mode)
                ) {
                    {t!(mode.label_key()).into_owned()}
                }
            }
        }
    }
}

/// Whether the Historical and Clans tables count battles played in a division.
pub fn tracker_division_mates(shell: Shell, setting: Setting) -> AnyView {
    let settings = shell.services().settings;
    let on = Signal::derive_local(move || {
        settings.read(|settings| settings.tracker_view_modes.show_division_mates) == Some(true)
    });

    AnyView::new(view! {
        Switch(
            checked = Binding::controlled(on, move |on: bool| save_show_division_mates(settings, on)),
            size = SwitchSize::Sm,
            attr:data-testid = "settings-tracker-show-division-mates",
            a11y:label = setting.title().into_owned()
        )
    })
}

/// A checkbox per on/off display default a new Model Viewer pane opens with. Listed only while a
/// defaults row is saved.
pub fn armor_display_defaults(shell: Shell, query: Signal<FilterQuery, LocalStorage>) -> AnyView {
    let settings = shell.services().settings;
    let boxes = ARMOR_DISPLAY
        .iter()
        .map(|field| {
            let read = field.read;
            let write = field.write;
            let checked = Signal::derive_local(move || {
                Checked::from(
                    settings.read(|settings| settings.armor_defaults.as_ref().map(read)).flatten() == Some(true),
                )
            });
            let set = UnsyncCallback::new(move |on: bool| edit_armor_defaults(settings, |row| write(row, on)));
            AnyView::new(view! {
                MarkedCheckbox(
                    label = t!(field.label_key).into_owned(),
                    test_id = field.test_id.to_owned(),
                    checked = checked,
                    set = set,
                    query = query
                )
            })
        })
        .collect::<Vec<_>>();

    AnyView::new(view! {
        box(class = "wt-settings__checks") {
            {boxes}
        }
    })
}

/// The armor and waterline opacity a new Model Viewer pane opens with.
pub fn armor_opacity_defaults(shell: Shell) -> AnyView {
    let settings = shell.services().settings;
    let factory = DisplaySettings::default();
    let armor_factory = f64::from(factory.armor_opacity);
    let waterline_factory = f64::from(factory.waterline_opacity);
    // The row is listed only while a defaults row is saved; without one, a pane opens at the
    // factory opacity.
    let armor = Signal::derive_local(move || {
        settings
            .read(|settings| settings.armor_defaults.as_ref().map(|row| row.armor_opacity))
            .flatten()
            .unwrap_or(armor_factory)
    });
    let waterline = Signal::derive_local(move || {
        settings
            .read(|settings| settings.armor_defaults.as_ref().map(|row| row.waterline_opacity))
            .flatten()
            .unwrap_or(waterline_factory)
    });

    // The ranges the Model Viewer's own sliders offer.
    AnyView::new(view! {
        column(class = "wt-settings__control-stack") {
            {opacity_slider(
                t!("ui-armor-armor_opacity").into_owned(),
                "settings-armor-armor-opacity",
                armor,
                const { SliderRange::new(0.1, 1.0, 0.01) },
                armor_factory,
                move |value| edit_armor_defaults(settings, |row| row.armor_opacity = value),
            )}
            {opacity_slider(
                t!("ui-settings-armor-waterline_opacity").into_owned(),
                "settings-armor-waterline-opacity",
                waterline,
                const { SliderRange::new(0.05, 1.0, 0.01) },
                waterline_factory,
                move |value| edit_armor_defaults(settings, |row| row.waterline_opacity = value),
            )}
        }
    })
}

/// One opacity slider with its name.
fn opacity_slider(
    label: String,
    test_id: &'static str,
    value: Signal<f64, LocalStorage>,
    range: SliderRange,
    reset_to: f64,
    on_change: impl Fn(f64) + 'static,
) -> AnyView {
    AnyView::new(view! {
        SliderField(
            value = Binding::controlled(value, on_change),
            range = range,
            reset_to = reset_to,
            label = label,
            label_placement = SliderLabelPlacement::Outside,
            reset_label = t!("ui-buttons-reset").into_owned(),
            attr:data-testid = test_id
        )
    })
}

/// A lighting preset, as a button of the drawer.
struct LightingPreset {
    test_id: &'static str,
    label_key: &'static str,
    lighting: fn() -> LightingSettings,
}

/// Whether a new Model Viewer pane lights the hull, and the preset its lighting starts from.
#[component]
pub fn ArmorLightingDefaults(shell: Shell) -> impl IntoView {
    let settings = shell.services().settings;
    // A row saved before lighting was stored has none, and a pane opening from it lights the hull
    // as a new pane does.
    let lighting = move |row: &ArmorViewerDefaultsRow| {
        row.lighting.clone().unwrap_or_else(|| SavedLighting::from(&LightingSettings::default()))
    };
    let enabled = Signal::derive_local(move || {
        settings.read(|settings| settings.armor_defaults.as_ref().map(|row| lighting(row).enabled)).flatten()
            == Some(true)
    });
    let presets = [
        LightingPreset {
            test_id: "settings-armor-lighting-ingame",
            label_key: "ui-armor-lighting_preset_ingame",
            lighting: LightingSettings::in_game,
        },
        LightingPreset {
            test_id: "settings-armor-lighting-flat",
            label_key: "ui-armor-lighting_preset_flat",
            lighting: LightingSettings::flat,
        },
        LightingPreset {
            test_id: "settings-armor-lighting-studio",
            label_key: "ui-armor-lighting_preset_studio",
            lighting: LightingSettings::studio,
        },
    ];
    let preset_buttons = presets
        .into_iter()
        .map(|LightingPreset { test_id, label_key, lighting: preset }| {
            AnyView::new(view! {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    disabled = Signal::derive_local(move || !enabled.get()),
                    attr:data-testid = test_id,
                    on:click = move |_| edit_armor_defaults(settings, |row| {
                        let was_enabled = lighting(row).enabled;
                        let mut next = SavedLighting::from(&preset());
                        next.enabled = was_enabled;
                        row.lighting = Some(next);
                    })
                ) {
                    {t!(label_key).into_owned()}
                }
            })
        })
        .collect::<Vec<_>>();

    view! {
        row(class = "wt-settings__control-row") {
            Switch(
                checked = Binding::controlled(enabled, move |on: bool| edit_armor_defaults(settings, |row| {
                    let mut next = lighting(row);
                    next.enabled = on;
                    row.lighting = Some(next);
                })),
                size = SwitchSize::Sm,
                attr:data-testid = "settings-armor-lighting-enabled",
                a11y:label = t!("ui-armor-lighting_enabled").into_owned()
            )
            row(class = "wt-settings__choices") {
                {preset_buttons}
            }
        }
    }
}

/// Rewrites the saved Model Viewer defaults row with `apply`. Nothing happens while none is saved:
/// the row is written whole, and only the Model Viewer knows the values of a first one.
fn edit_armor_defaults(settings: Settings, apply: impl FnOnce(&mut ArmorViewerDefaultsRow)) {
    let Some(mut row) = settings.read_untracked(|settings| settings.armor_defaults.clone()).flatten() else { return };

    apply(&mut row);
    settings.save_armor_defaults(row);
}
