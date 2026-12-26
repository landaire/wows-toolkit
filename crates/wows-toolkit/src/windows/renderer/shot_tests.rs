//! The renderer on a real replay, drawn on the graphics device for review.
//!
//! `WT_RENDERER_REPLAY` names the replay; `WT_WOWS_DIR` the install, or the game data dump is read
//! without one, from `WT_GAME_DATA_DIR` where that is set.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use std::time::Instant;

use landaire_ui::ThemeRootProps;
use landaire_ui::ToastHostProps;
use landaire_ui::test_support::Drawing;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use tokio::runtime::Runtime;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::toggles::TOGGLES;
use wows_replays::types::EntityId;
use wows_toolkit_replay_data::frame::BgraFrame;
use wows_toolkit_replay_data::replay_render::builds::BuildAccess;
use wows_toolkit_replay_data::replay_render::timeline::BattleEvents;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use zgui::component;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::reactive::Signal;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::WithUntracked;
use zgui::view;
use zgui::view::IntoView;

use crate::interaction_tests::save_shot;
use crate::services::GameDataRequest;
use crate::services::Services;
use crate::theme::SemanticTokensProps;
use crate::theme::palette_choice;
use crate::windows::WindowSurfaceProps;
use crate::windows::renderer::session::CardPart;
use crate::windows::renderer::session::RenderRequest;
use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::session::Status;
use crate::windows::renderer::view::ReplayRendererProps;

/// The main window's size, as a renderer tab is reviewed in.
const TAB_SIZE: WindowSize = WindowSize { width: 1280.0, height: 800.0 };

/// A popped-out renderer's window when nothing was remembered.
const POPPED_OUT_SIZE: WindowSize = WindowSize { width: 1000.0, height: 860.0 };

/// A large window, where a frame drawn at the canvas's own size would be enlarged.
const LARGE_SIZE: WindowSize = WindowSize { width: 2400.0, height: 1600.0 };

/// Eight minutes into the battle, when the ships have spread over the map.
const MID_BATTLE: f32 = 480.0;

/// A renderer on `replay` in a secondary window's theme and message host.
#[component]
fn Shown(
    runtime: Arc<Runtime>,
    replay: PathBuf,
    theme: ThemeChoice,
    popped_out: bool,
    opened: Rc<Cell<Option<RendererSession>>>,
) -> impl IntoView {
    let services = Services::provide(Some(runtime));
    services.game_data.adopt(GameDataRequest {
        wows_dir: std::env::var_os("WT_WOWS_DIR").map(PathBuf::from),
        // Empty reads the default directory.
        cache_dir: std::env::var("WT_GAME_DATA_DIR").unwrap_or_default(),
        locale: None,
        auto_dump: false,
    });
    let session = RendererSession::open(RenderRequest { path: replay, alts: Vec::new() }, CollabLink::default());
    if popped_out {
        session.mark_popped_out();
    }
    opened.set(Some(session));
    let choice = Signal::stored_local(palette_choice(theme));
    let shown = Signal::stored_local(theme);

    view! {
        ThemeRoot(choice = choice) {
            SemanticTokens(choice = shown)
            ToastHost {
                WindowSurface {
                    ReplayRenderer(session = session)
                }
            }
        }
    }
}

/// Opens the renderer on the graphics device, bakes the replay and moves to the middle of the
/// battle. `None` when no replay is named.
fn open(theme: ThemeChoice, size: WindowSize, popped_out: bool) -> Option<(HeadlessWindow, RendererSession)> {
    let Some(replay) = std::env::var_os("WT_RENDERER_REPLAY").map(PathBuf::from) else {
        eprintln!("skipped: WT_RENDERER_REPLAY names no replay");
        return None;
    };
    let runtime = Arc::new(wows_toolkit_services::runtime::build().expect("a tokio runtime starts"));
    let opened = Rc::new(Cell::new(None));
    let mounted = Rc::clone(&opened);
    let options = HeadlessOptions { drawing: Drawing::Device, ..HeadlessOptions::new(size) };
    let mut window = HeadlessWindow::open(options, move || {
        let (runtime, replay, opened) = (Arc::clone(&runtime), replay.clone(), Rc::clone(&mounted));
        view! { Shown(runtime = runtime, replay = replay, theme = theme, popped_out = popped_out, opened = opened) }
    })
    .expect("the renderer opens on the graphics device");
    let session = opened.get().expect("the renderer was built");

    let started = Instant::now();
    while session.status.with_untracked(|status| matches!(status, Status::Baking)) {
        assert!(started.elapsed() < Duration::from_secs(1200), "the bake finishes");
        run_in_real_time(&mut window);
    }
    if let Status::Failed(reason) = session.status.with_untracked(Clone::clone) {
        panic!("the bake failed: {reason}");
    }

    session.go_to_elapsed(MID_BATTLE);
    for _ in 0..10 {
        run_in_real_time(&mut window);
    }

    Some((window, session))
}

/// A tenth of a second of frames, letting work off the UI thread land as it goes.
fn run_in_real_time(window: &mut HeadlessWindow) {
    window.advance(Duration::from_millis(100));
    std::thread::sleep(Duration::from_millis(100));
}

#[test]
#[ignore = "draws a real replay on the graphics device; run by hand to review the renderer"]
fn the_renderer_draws_a_real_replay() {
    for (theme, name) in [(ThemeChoice::Dark, "renderer-dark"), (ThemeChoice::Light, "renderer-light")] {
        let Some((mut window, _session)) = open(theme, TAB_SIZE, false) else { return };
        println!("{}", save_shot(&mut window, name).display());

        let gear = window.by_test_id("replay-renderer-settings-toggle").expect("the gear is drawn");
        window.click(gear).expect("the gear has a box");
        run_in_real_time(&mut window);
        println!("{}", save_shot(&mut window, &format!("{name}-gear")).display());
    }

    let Some((mut window, _session)) = open(ThemeChoice::Dark, POPPED_OUT_SIZE, true) else { return };
    println!("{}", save_shot(&mut window, "renderer-popped-out-dark").display());
}

#[test]
#[ignore = "draws a real replay on the graphics device; run by hand to review the drawing tools"]
fn the_drawing_tools_on_a_real_replay() {
    use wt_collab_client::drawing::Tool;
    use wt_collab_client::types::Annotation;

    let Some((mut window, session)) = open(ThemeChoice::Dark, TAB_SIZE, false) else { return };
    // Pinned, as the tools open with no settings saved.
    let circle = window.by_test_id("replay-renderer-tool-circle").expect("the circle is offered");
    window.click(circle).expect("the circle has a box");
    run_in_real_time(&mut window);
    println!("{}", save_shot(&mut window, "renderer-tools-bar").display());

    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::None);
        link.add_annotation(Annotation::Circle {
            center: [300.0, 300.0],
            radius: 40.0,
            color: [230, 50, 50, 255],
            width: 2.0,
            filled: false,
        });
        link.add_annotation(Annotation::Measurement {
            start: [150.0, 550.0],
            end: [600.0, 450.0],
            color: [240, 230, 50, 255],
            width: 2.0,
        });
        annotator.pick_at(link, [340.0, 300.0], false);
    });
    for _ in 0..5 {
        run_in_real_time(&mut window);
    }
    println!("{}", save_shot(&mut window, "renderer-shape-edit").display());

    // The halo stays under the picked circle while the custom ink picker is open under the bar.
    session.drawing().annotate(|annotator, _| annotator.set_ink([0x12, 0x9a, 0xd0, 0xff]));
    let custom = window.by_test_id("replay-renderer-ink-custom").expect("the custom ink is offered");
    window.click(custom).expect("the custom ink has a box");
    run_in_real_time(&mut window);
    println!("{}", save_shot(&mut window, "renderer-custom-ink").display());
    drop(window);

    // A placed ship picked out names itself on a second line of the bar.
    let Some((mut window, session)) = open(ThemeChoice::Dark, POPPED_OUT_SIZE, true) else { return };
    session.drawing().annotate(|annotator, link| {
        link.add_annotation(Annotation::Ship {
            pos: [400.0, 400.0],
            yaw: 0.0,
            species: "Destroyer".to_owned(),
            friendly: true,
            config: None,
        });
        annotator.pick_at(link, [400.0, 400.0], false);
    });
    for _ in 0..5 {
        run_in_real_time(&mut window);
    }
    println!("{}", save_shot(&mut window, "renderer-tools-bar-popped-out").display());
}

#[test]
#[ignore = "draws a real replay on the graphics device; run by hand to review the renderer"]
fn the_renderer_is_sharp_in_a_large_window() {
    let Some((mut window, session)) = open(ThemeChoice::Dark, LARGE_SIZE, false) else { return };
    // A frame drawn at the window's own pixels takes longer than one at the canvas's size.
    let settle = |window: &mut HeadlessWindow| (0..50).for_each(|_| run_in_real_time(window));
    settle(&mut window);
    println!("{}", save_shot(&mut window, "renderer-large").display());

    session.zoom_to(3.0);
    settle(&mut window);
    println!("{}", save_shot(&mut window, "renderer-large-zoomed").display());
}

/// Five minutes into the battle, when the ship reviewed through its menu is under way.
const SHIP_MENU_AT: f32 = 300.0;

/// The New Jersey of the `PRSS110-K-type_35_NE_north_winter` fixture, whose menu is reviewed.
const REVIEWED_SHIP: u32 = 512253;

/// Runs frames in real time until `done`, for at most a minute.
fn run_until(window: &mut HeadlessWindow, what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        run_in_real_time(window);
    }
}

#[test]
#[ignore = "draws a real replay on the graphics device; run by hand to review the ship menu"]
fn the_ship_menu_on_a_real_replay() {
    let Some((mut window, session)) = open(ThemeChoice::Dark, TAB_SIZE, false) else { return };
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == "renderer-opt-team-rosters").expect("the roster switch");
    session.toggle_layer(rosters, false);
    session.go_to_elapsed(SHIP_MENU_AT);
    run_until(&mut window, "the events are read", || session.events.with_untracked(BattleEvents::is_read));
    run_until(&mut window, "the frame is drawn", || session.draws_settled_for_test());
    for _ in 0..5 {
        run_in_real_time(&mut window);
    }

    let ship = EntityId::from(REVIEWED_SHIP);
    let at = session
        .frame_commands()
        .expect("a frame is drawn")
        .into_iter()
        .find_map(|command| match command {
            DrawCommand::Ship { entity_id, pos, .. } if entity_id == ship => Some((pos.x, pos.y)),
            _ => None,
        })
        .expect("the ship is on the map");
    let on_screen = |session: RendererSession, at: (f32, f32)| {
        let origin = session.map_origin.get_untracked();
        session.map.with_untracked(|map| {
            let window = map.to_window(map.element_point(at, origin).expect("the point is on the map"))?;
            let density = map.placement()?.bounds.density.0;
            Some(Point::new(DevicePx(window.x * density), DevicePx(window.y * density)))
        })
    };
    let point = on_screen(session, at).expect("the map was placed");
    let away = on_screen(session, (8.0, 8.0)).expect("the map was placed");
    let far = session
        .frame_commands()
        .expect("a frame is drawn")
        .into_iter()
        .filter_map(|command| match command {
            DrawCommand::Ship { entity_id, pos, .. } if entity_id != ship => Some((pos.x, pos.y)),
            _ => None,
        })
        .max_by(|a, b| distance(*a, at).total_cmp(&distance(*b, at)))
        .expect("another ship is on the map");
    let settled = |window: &mut HeadlessWindow, what: &str, hovered: Option<EntityId>| {
        run_until(window, what, || session.draws_settled_for_test() && session.hovered_ship() == hovered);
        for _ in 0..5 {
            run_in_real_time(window);
        }
        session.sink().latest_frame().expect("a frame is shown")
    };
    let brightness =
        |frame: &BgraFrame| (mean_luma(frame, session, far, 8), mean_luma(frame, session, (384.0, 384.0), 384));

    window.hover_at(away);
    let plain = brightness(&settled(&mut window, "the plain frame", None));
    println!("{}", save_shot(&mut window, "renderer-ship-plain").display());

    window.right_click_at(point);
    let hovered = brightness(&settled(&mut window, "the hovered frame", Some(ship)));
    println!("{}", save_shot(&mut window, "renderer-ship-menu").display());
    assert!(window.by_test_id("replay-renderer-aim-reading").is_none(), "no ship card behind the menu");

    let pin = window.by_test_id("replay-renderer-ship-pin").expect("the menu offers the pin");
    window.click(pin).expect("the pin has a box");
    let close = window.by_test_id("replay-renderer-ship-menu-close").expect("the menu closes");
    window.click(close).expect("the close control has a box");
    window.hover_at(away);
    let pinned = brightness(&settled(&mut window, "the pinned frame", None));
    println!("far ship at {far:?}, map mean: plain {plain:?}, hovered {hovered:?}, pinned {pinned:?}");
    assert!(pinned.0 < plain.0 && pinned.1 < plain.1, "the pinned ship dims the rest of the map");
    println!("{}", save_shot(&mut window, "renderer-ship-pinned").display());

    window.right_click_at(point);
    run_in_real_time(&mut window);
    let events = window.by_test_id("replay-renderer-ship-events").expect("the menu offers the events");
    window.click(events).expect("the events item has a box");
    window.hover_at(away);
    for _ in 0..5 {
        run_in_real_time(&mut window);
    }
    assert!(window.by_test_id("replay-renderer-player-card").is_some(), "the card opens");
    println!("{}", save_shot(&mut window, "renderer-ship-events").display());
}

#[test]
#[ignore = "draws a real replay on the graphics device; run by hand to review the build card"]
fn a_players_build_on_a_real_replay() {
    let Some((mut window, session)) = open(ThemeChoice::Dark, TAB_SIZE, false) else { return };
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == "renderer-opt-team-rosters").expect("the roster switch");
    session.toggle_layer(rosters, true);
    let track = session.track_untracked().expect("the replay is baked");
    let on_map: Vec<EntityId> = session
        .frame_commands()
        .expect("a frame is drawn")
        .into_iter()
        .filter_map(|command| match command {
            DrawCommand::Ship { entity_id, .. } => Some(entity_id),
            _ => None,
        })
        .collect();
    println!("{} builds read, {} ships on the map", track.builds.len(), on_map.len());

    for (access, name) in
        [(BuildAccess::RecordedTeam, "renderer-build-own-team"), (BuildAccess::OtherTeam, "renderer-build-other-team")]
    {
        let ship = on_map
            .iter()
            .copied()
            .find(|ship| track.builds.get(ship).is_some_and(|build| build.access == access))
            .expect("a ship of each team is on the map");
        session.close_card();
        session.toggle_ship_card(ship, CardPart::Build);
        for _ in 0..20 {
            run_in_real_time(&mut window);
        }
        assert_eq!(
            window.by_test_id("replay-renderer-player-card-build-parts").is_some(),
            access == BuildAccess::RecordedTeam
        );
        println!("{}", save_shot(&mut window, name).display());
    }
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The mean luma of `frame` over the square `half` map pixels either side of map point `at`.
fn mean_luma(frame: &BgraFrame, session: RendererSession, at: (f32, f32), half: u32) -> f32 {
    let (left, top) = session.map_origin.get_untracked();
    let canvas = session.frame_size.get_untracked().expect("a frame landed");
    let scale = frame.width() as f32 / canvas.width as f32;
    let row = frame.bytes_per_row() as usize;
    let span = |middle: f32, origin: f32, limit: u32| {
        let from = ((origin + middle - half as f32) * scale).max(0.0) as usize;
        let to = (((origin + middle + half as f32) * scale) as usize).min(limit as usize);
        from..to
    };
    let (mut sum, mut count) = (0.0, 0.0);
    for y in span(at.1, top, frame.height()) {
        for x in span(at.0, left, frame.width()) {
            let pixel = &frame.bytes()[y * row + x * 4..y * row + x * 4 + 3];
            sum += 0.0722 * f32::from(pixel[0]) + 0.7152 * f32::from(pixel[1]) + 0.2126 * f32::from(pixel[2]);
            count += 1.0;
        }
    }

    sum / count
}
