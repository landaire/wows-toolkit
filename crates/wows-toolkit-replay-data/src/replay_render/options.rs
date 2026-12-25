//! What a playback viewport bakes and draws of a battle.

use std::sync::Arc;

use wows_minimap_renderer::ExportSettings;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::SavedRenderOptions;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::ShipConfigFilter;
use wows_minimap_renderer::draw_command::ShipConfigVisibility;

use crate::replay_render::ships::ALL_RANGES;
use crate::replay_render::ships::NO_RANGES;
use crate::replay_render::ships::ShipChoices;
use crate::replay_render::ships::self_player;
use crate::replay_render::ships::track_players;

/// What a playback viewport draws when it opens.
///
/// Everything it baked except the layers that are asked for rather than
/// assumed: the rosters and the stats panel take a gutter beside the map, and
/// the ranges would cover it.
pub fn playback_options_hidden() -> RenderOptions {
    RenderOptions { show_ship_config: false, show_team_rosters: false, show_stats_panel: false, ..playback_options() }
}

/// What a playback viewport bakes.
///
/// The hover preview's set plus every ship's range circles, the rosters and
/// the stats panel. They are per-frame and small, so keeping them costs
/// little, and a viewport that did not bake them could not offer them at all.
/// Trail commands are still left out: one carries every point so far, so
/// baking one per frame would cost the square of the track's length. The bake
/// records the positions they are drawn from instead.
pub fn playback_options() -> RenderOptions {
    RenderOptions {
        show_ship_config: true,
        // The panels' own commands carry fixed coordinates, so baking them
        // costs a roster and a panel per frame and nothing else; the canvas
        // they need is the target's business, not the bake's. Both are baked
        // so the reader can switch between them without another walk.
        show_team_rosters: true,
        show_stats_panel: true,
        // Every ship's, so the reader can choose whose to look at afterwards
        // rather than re-baking to change their mind.
        ship_config_visibility: ShipConfigVisibility::Filtered(Arc::new(|_entity| {
            Some(ShipConfigFilter {
                detection: true,
                main_battery: true,
                secondary_battery: true,
                torpedo: true,
                radar: true,
                hydro: true,
            })
        })),
        // A viewport shows the aim of the ship the reader points at.
        bake_ship_aim: true,
        ..wows_minimap_renderer::frame_track::bake_options()
    }
}

/// Applies what the reader last saved as the defaults to a viewport's
/// options and its dead-ship flag.
///
/// The app applies this once the bake has landed, because the rosters and
/// the stats panel are a wider canvas rather than a layer and there is nothing
/// to widen before then.
pub fn adopt_saved_defaults(saved: &SavedRenderOptions, options: &mut RenderOptions, show_dead_ships: &mut bool) {
    saved.apply_to(options);
    *show_dead_ships = saved.show_dead_ships;
}

/// Switches a merged replay's viewport from the stats panel to the team rosters: the rosters are
/// what the alt perspectives add. The saved defaults are not changed.
pub fn open_merged_on_rosters(options: &mut RenderOptions) {
    options.show_stats_panel = false;
    options.show_team_rosters = true;
}

/// Puts on the ships of `frames` the ranges a render of them opens with, from the saved ones.
///
/// The saved self `ranges` go on the recording player's ship and turn the range layer on. With the
/// layer on and no ship showing any, for want of saved ranges or of a ship of the recording's own,
/// every ship shows all of its own. A viewport and a batch both open through here, so the same
/// saved row draws the same circles in either.
pub fn open_ranges(
    ranges: Option<ShipConfigFilter>,
    frames: &[Vec<DrawCommand>],
    choices: &mut ShipChoices,
    options: &mut RenderOptions,
) {
    if let Some(ranges) = ranges
        && let Some(player) = self_player(frames)
    {
        choices.set_ranges_for(&player, |chosen| *chosen = ranges, options);
    }
    if options.show_ship_config {
        choices.fill_ranges(|| track_players(frames));
    }
}

/// The self ranges to save for a viewport on `frames`: those its recording player's ship shows, or
/// none while every ship shows all of its own, which is what the range layer opens as without
/// them. `None` for a recording with no ship of its own.
pub fn self_ranges_to_save(choices: &ShipChoices, frames: &[Vec<DrawCommand>]) -> Option<ShipConfigFilter> {
    let own = choices.ranges_for(&self_player(frames)?);
    if own != ALL_RANGES {
        return Some(own);
    }
    let every_ship = track_players(frames).iter().all(|player| choices.ranges_for(player) == ALL_RANGES);

    Some(if every_ship { NO_RANGES } else { own })
}

/// What a viewport showing `options` saves as the defaults, over what is
/// `stored`.
///
/// `self_ranges` are the ranges the recording player's ship shows, saved as
/// the self range filter; `None` for a recording with no ship of its own,
/// which leaves the stored filter as it was.
pub fn defaults_to_save(
    stored: &SavedRenderOptions,
    options: &RenderOptions,
    show_dead_ships: bool,
    export: &ExportSettings,
    self_ranges: Option<ShipConfigFilter>,
) -> SavedRenderOptions {
    let mut saved = stored.clone();
    saved.read_from(options);
    saved.show_dead_ships = show_dead_ships;
    saved.prefer_cpu_encoder = export.prefer_cpu;
    saved.video_codec = export.codec;
    saved.include_pre_battle = export.include_pre_battle;
    saved.export_timing = export.timing;
    if let Some(ranges) = self_ranges {
        saved.set_self_range_filter(&ranges);
    }

    saved
}
