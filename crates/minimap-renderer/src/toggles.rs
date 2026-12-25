//! The layer switches a playback viewer offers over [`RenderOptions`].
//!
//! Beside the options rather than in a front end, so every viewer (the
//! desktop app and the web demo) offers the same switches with the same
//! meaning.

use crate::config::RenderOptions;

/// The heading a list of the switches puts a [`Toggle`] under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleSection {
    Ship,
    Trail,
    Map,
    Hud,
}

impl ToggleSection {
    /// Every section, in the order a list shows them.
    pub const ALL: [Self; 4] = [Self::Ship, Self::Trail, Self::Map, Self::Hud];

    /// The section's name within the ids of the elements that show it.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Ship => "ship",
            Self::Trail => "trail",
            Self::Map => "map",
            Self::Hud => "hud",
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Ship => "ui-renderer-settings-ship_settings",
            Self::Trail => "ui-renderer-settings-trail_settings",
            Self::Map => "ui-renderer-settings-map_settings",
            Self::Hud => "ui-renderer-settings-hud_settings",
        }
    }
}

/// One toggle in the settings popover: the heading it is under, what it says,
/// what it reads, and what it sets. `read` and `write` take the dead-ship flag
/// beside the options.
pub struct Toggle {
    pub id: &'static str,
    pub section: ToggleSection,
    pub label_key: &'static str,
    pub read: fn(&RenderOptions, bool) -> bool,
    pub write: fn(&mut RenderOptions, &mut bool, bool),
}

/// What the viewport can be told to draw.
///
/// Only the commands the track actually holds. A playback bake adds the team
/// rosters, the stats panel and every ship's range circles to `bake_options`.
/// Position trails are derived at raster time rather than baked.
pub const TOGGLES: &[Toggle] = &[
    Toggle {
        id: "renderer-opt-hp-bars",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-hp_bars",
        read: |o, _| o.show_hp_bars,
        write: |o, _, v| o.show_hp_bars = v,
    },
    Toggle {
        id: "renderer-opt-tracers",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-tracers",
        read: |o, _| o.show_tracers,
        write: |o, _, v| o.show_tracers = v,
    },
    Toggle {
        id: "renderer-opt-torpedoes",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-torpedoes",
        read: |o, _| o.show_torpedoes,
        write: |o, _, v| o.show_torpedoes = v,
    },
    Toggle {
        id: "renderer-opt-planes",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-planes",
        read: |o, _| o.show_planes,
        write: |o, _, v| o.show_planes = v,
    },
    Toggle {
        id: "renderer-opt-smoke",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-smoke",
        read: |o, _| o.show_smoke,
        write: |o, _, v| o.show_smoke = v,
    },
    Toggle {
        id: "renderer-opt-pingers",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-pingers",
        read: |o, _| o.show_pingers,
        write: |o, _, v| o.show_pingers = v,
    },
    Toggle {
        id: "renderer-opt-consumables",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-consumables",
        read: |o, _| o.show_consumables,
        write: |o, _, v| o.show_consumables = v,
    },
    Toggle {
        id: "renderer-opt-submarine-surveillance",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-submarine_surveillance",
        read: |o, _| o.show_submarine_surveillance,
        write: |o, _, v| o.show_submarine_surveillance = v,
    },
    Toggle {
        id: "renderer-opt-submarine-status",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-submarine_status",
        read: |o, _| o.show_submarine_status,
        write: |o, _, v| o.show_submarine_status = v,
    },
    Toggle {
        id: "renderer-opt-capture-points",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-capture_points",
        read: |o, _| o.show_capture_points,
        write: |o, _, v| o.show_capture_points = v,
    },
    Toggle {
        id: "renderer-opt-buildings",
        section: ToggleSection::Map,
        label_key: "ui-renderer-settings-buildings",
        read: |o, _| o.show_buildings,
        write: |o, _, v| o.show_buildings = v,
    },
    Toggle {
        id: "renderer-opt-player-names",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-player_names",
        read: |o, _| o.show_player_names,
        write: |o, _, v| o.show_player_names = v,
    },
    Toggle {
        id: "renderer-opt-ship-names",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-ship_names",
        read: |o, _| o.show_ship_names,
        write: |o, _, v| o.show_ship_names = v,
    },
    Toggle {
        id: "renderer-opt-dead-ships",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-dead_ships",
        read: |_, dead| dead,
        write: |_, dead, v| *dead = v,
    },
    Toggle {
        id: "renderer-opt-dead-ship-names",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-dead_ship_names",
        read: |o, _| o.show_dead_ship_names,
        write: |o, _, v| o.show_dead_ship_names = v,
    },
    Toggle {
        id: "renderer-opt-camera-direction",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-camera_direction",
        read: |o, _| o.show_camera_direction,
        write: |o, _, v| o.show_camera_direction = v,
    },
    Toggle {
        id: "renderer-opt-armament",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-armament",
        read: |o, _| o.show_armament,
        write: |o, _, v| o.show_armament = v,
    },
    Toggle {
        id: "renderer-opt-score",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-score_label",
        read: |o, _| o.show_score,
        write: |o, _, v| o.show_score = v,
    },
    Toggle {
        id: "renderer-opt-timer",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-timer",
        read: |o, _| o.show_timer,
        write: |o, _, v| o.show_timer = v,
    },
    Toggle {
        id: "renderer-opt-kill-feed",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-kill_feed",
        read: |o, _| o.show_kill_feed,
        write: |o, _, v| o.show_kill_feed = v,
    },
    Toggle {
        id: "renderer-opt-chat",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-chat_label",
        read: |o, _| o.show_chat,
        write: |o, _, v| o.show_chat = v,
    },
    Toggle {
        id: "renderer-opt-battle-result",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-battle_result",
        read: |o, _| o.show_battle_result,
        write: |o, _, v| o.show_battle_result = v,
    },
    Toggle {
        id: "renderer-opt-buffs",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-buff_counters",
        read: |o, _| o.show_buffs,
        write: |o, _, v| o.show_buffs = v,
    },
    Toggle {
        id: "renderer-opt-trails",
        section: ToggleSection::Trail,
        label_key: "ui-renderer-settings-heat_trail",
        read: |o, _| o.show_trails,
        write: |o, _, v| o.show_trails = v,
    },
    Toggle {
        id: "renderer-opt-speed-trails",
        section: ToggleSection::Trail,
        label_key: "ui-renderer-settings-speed_trails",
        read: |o, _| o.show_speed_trails,
        write: |o, _, v| o.show_speed_trails = v,
    },
    Toggle {
        id: "renderer-opt-dead-trails",
        section: ToggleSection::Trail,
        label_key: "ui-renderer-settings-dead_ship_trails",
        read: |o, _| o.show_dead_trails,
        write: |o, _, v| o.show_dead_trails = v,
    },
    Toggle {
        id: "renderer-opt-ship-ranges",
        section: ToggleSection::Ship,
        label_key: "ui-renderer-settings-ship_ranges",
        read: |o, _| o.show_ship_config,
        write: |o, _, v| o.show_ship_config = v,
    },
    Toggle {
        id: "renderer-opt-advantage",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-team_advantage",
        read: |o, _| o.show_advantage,
        write: |o, _, v| o.show_advantage = v,
    },
    Toggle {
        id: "renderer-opt-score-timers",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-score_timers",
        read: |o, _| o.show_score_timer,
        write: |o, _, v| o.show_score_timer = v,
    },
    Toggle {
        id: "renderer-opt-animations",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-animations",
        read: |o, _| o.animations,
        write: |o, _, v| o.animations = v,
    },
    Toggle {
        id: "renderer-opt-team-rosters",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-team_rosters",
        read: |o, _| o.show_team_rosters,
        // The rosters sit in gutters either side of the map, which the
        // stats panel wants for itself, so turning one on clears the other.
        write: |o, _, v| {
            o.show_team_rosters = v;
            if v {
                o.show_stats_panel = false;
            }
        },
    },
    Toggle {
        id: "renderer-opt-stats-panel",
        section: ToggleSection::Hud,
        label_key: "ui-renderer-settings-stats_panel",
        read: |o, _| o.show_stats_panel,
        // Shares the rosters' gutter.
        write: |o, _, v| {
            o.show_stats_panel = v;
            if v {
                o.show_team_rosters = false;
            }
        },
    },
];
