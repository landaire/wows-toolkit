//! A replay tab's title: a spinner while the battle is read, then the recording player's flag and
//! ship class, pointing right, beside "{ship} - {map}". It reports the pointer entering and leaving
//! it, so the listing can mark the replay's rows.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use wows_toolkit_replay_data::load::LoadedGameData;
use wowsunpack::vfs::VfsPath;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::With;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::EventCx;
use zgui::view::IntoView;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::PropValue;
use zgui_image::ImageBytes;
use zgui_ui::SpinnerProps;

use crate::game_art;
use crate::long_job::short_job;
use crate::services::GameDataState;
use crate::services::Services;
use crate::tabs::replays::panel::PanelTitle;
use crate::tabs::replays::panel::TitleShip;

const SHEET: &str = "wt-replay-title";

const CSS: &str = css!(
    ".wt-replay-title { display: flex; flex-direction: row; align-items: center; gap: 4px; min-width: 0; max-width: 300px; }
    .wt-replay-title__flag { flex: none; width: 23px; height: 16px; }
    .wt-replay-title__class { flex: none; width: 16px; height: 16px; }
    .wt-replay-title__text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }"
);

/// One ship's flag and class icon, as the battle's build draws them.
struct ShipArt {
    ship: TitleShip,
    flag: Option<ImageBytes>,
    /// The white class icon, pointing right, as SVG markup.
    class: Option<String>,
}

/// Where the pointer is, as a replay tab's title reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitlePointer {
    Entered,
    Left,
}

#[component]
pub fn ReplayTabTitle(
    #[prop(into)] title: Signal<PanelTitle, LocalStorage>,
    /// The build the battle was read through. Its art comes before the newest build's.
    #[prop(into)]
    battle_build: Signal<Option<Arc<LoadedGameData>>, LocalStorage>,
    /// Hears the pointer enter and leave the title. A title taken down with the pointer on it
    /// reports it left.
    #[prop(optional)]
    on_pointer: Option<UnsyncCallback<TitlePointer>>,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let title = Memo::new(move |_| title.get());
    let art: RwSignal<Option<ShipArt>, LocalStorage> = RwSignal::new_local(None);

    // Read again for another ship or another build. A read the next run overtakes ends with it.
    let reading = RenderEffect::new(move |_| {
        let PanelTitle::Read { ship: Some(ship), .. } = title.get() else { return };
        let newest = match services.game_data.state() {
            GameDataState::Ready(data) => Some(data),
            _ => None,
        };
        let builds = battle_build.get().into_iter().chain(newest);
        let vfses: Vec<VfsPath> = builds.map(|data| data.vfs().clone()).collect();
        if vfses.is_empty() {
            return;
        }

        let _read = spawn_local(async move {
            // The title stays without art when its read panicked.
            match short_job(move || read_art(&vfses, ship)).await {
                Ok(read) => art.set(Some(read)),
                Err(err) => tracing::warn!(%err, "replays: the ship's art for the title was not read"),
            }
        });
    });
    on_cleanup_local(move || drop(reading));

    let body = move || match title.get() {
        PanelTitle::Reading => AnyView::new(view! {
            Spinner(label = t!("ui-replay-loading").into_owned())
            text(class = "wt-replay-title__text") {{t!("ui-replay-loading").into_owned()}}
        }),
        PanelTitle::Failed => AnyView::new(view! {
            text(class = "wt-replay-title__text") {{t!("ui-messages-replay_load_failed").into_owned()}}
        }),
        PanelTitle::Read { title, ship } => {
            // Art read for the ship shown before this one is not drawn beside it.
            let drawn = move |pick: fn(&ShipArt) -> Option<AnyView>| {
                art.with(|art| art.as_ref().filter(|art| ship.as_ref() == Some(&art.ship)).and_then(pick))
            };
            let flag = {
                let drawn = drawn.clone();
                move || drawn(flag_view)
            };
            let class = move || drawn(class_view);
            AnyView::new(view! {
                {flag}
                {class}
                text(class = "wt-replay-title__text") {{title}}
            })
        }
    };
    let inside = Rc::new(Cell::new(false));
    let report = {
        let inside = Rc::clone(&inside);
        move |pointer: TitlePointer| {
            inside.set(pointer == TitlePointer::Entered);
            if let Some(on_pointer) = on_pointer {
                on_pointer.run(pointer);
            }
        }
    };
    let enter = {
        let report = report.clone();
        move |_: &mut EventCx<'_, events::PointerEnter>| report(TitlePointer::Entered)
    };
    let leave = {
        let report = report.clone();
        move |_: &mut EventCx<'_, events::PointerLeave>| report(TitlePointer::Left)
    };
    on_cleanup_local(move || {
        if inside.get() {
            report(TitlePointer::Left);
        }
    });

    view! {
        row(
            class = "wt-replay-title",
            attr:data-testid = "replay-tab-title",
            on:pointer_enter = enter,
            on:pointer_leave = leave
        ) {{body}}
    }
}

fn flag_view(art: &ShipArt) -> Option<AnyView> {
    let src = art.flag.as_ref()?.url();

    Some(AnyView::new(view! { image(class = "wt-replay-title__flag", src = src, a11y:hidden = true) }))
}

fn class_view(art: &ShipArt) -> Option<AnyView> {
    let svg = art.class.clone()?;

    Some(AnyView::new(view! {
        vector(class = "wt-replay-title__class", prop:svg = PropValue::from(svg), a11y:hidden = true)
    }))
}

/// `ship`'s flag and white class icon, each from the first of `vfses` that holds it. What none
/// holds is left out.
fn read_art(vfses: &[VfsPath], ship: TitleShip) -> ShipArt {
    let flag = ship
        .nation
        .as_deref()
        .and_then(|nation| vfses.iter().find_map(|vfs| game_art::nation_flag_png(vfs, nation)))
        .map(ImageBytes::new);
    let class = vfses.iter().find_map(|vfs| game_art::class_icon_svg(vfs, ship.class).ok());

    ShipArt { ship, flag, class }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use landaire_ui::Appearance;
    use landaire_ui::ThemeRootProps;
    use landaire_ui::test_support::Drawing;
    use landaire_ui::test_support::HeadlessOptions;
    use landaire_ui::test_support::HeadlessWindow;
    use landaire_ui::test_support::WindowSize;
    use wows_toolkit_replay_data::load::LoadedGameData;
    use wows_toolkit_viewmodel::settings::ThemeChoice;
    use wowsunpack::game_params::provider::GameMetadataProvider;
    use wowsunpack::game_params::types::Species;
    use wowsunpack::vfs::MemoryFS;
    use wowsunpack::vfs::VfsPath;
    use zgui::component;
    use zgui::reactive::Signal;
    use zgui::view;
    use zgui::view::IntoView;

    use super::ReplayTabTitleProps;
    use crate::game_art;
    use crate::interaction_tests::settle_in_real_time;
    use crate::services::Services;
    use crate::tabs::replays::panel::PanelTitle;
    use crate::tabs::replays::panel::TitleShip;
    use crate::theme::SemanticTokensProps;

    /// Where the title's class icon is kept.
    #[derive(Clone, Copy)]
    enum IconIn {
        /// The newest build, the battle naming none of its own.
        Newest,
        /// The battle's own build, the newest build lacking it.
        BattleBuild,
    }

    /// The title of a battle in a battleship, where the battleship class icon, pointing up, is the
    /// only file of the build `icon` names.
    #[component]
    fn TitleRoot(icon: IconIn) -> impl IntoView {
        let services = Services::provide(None);
        let build = |vfs: VfsPath, build: u32| {
            let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("an empty provider builds");
            Arc::new(LoadedGameData::for_test(provider, vfs, build))
        };
        let with_icon = game_art::testing::upright_class_icon(Species::Battleship);
        let battle_build = match icon {
            IconIn::Newest => {
                services.game_data.set_ready_for_test(build(with_icon, 2));
                None
            }
            IconIn::BattleBuild => {
                services.game_data.set_ready_for_test(build(MemoryFS::new().into(), 2));
                Some(build(with_icon, 1))
            }
        };
        let ship = TitleShip { nation: None, class: Species::Battleship };
        let title = PanelTitle::Read { title: "Yamato - Ocean".to_owned(), ship: Some(ship) };

        view! {
            ThemeRoot {
                SemanticTokens(choice = ThemeChoice::Dark)
                ReplayTabTitle(title = Signal::stored_local(title), battle_build = Signal::stored_local(battle_build))
            }
        }
    }

    fn open(icon: IconIn) -> Option<HeadlessWindow> {
        let options = HeadlessOptions {
            drawing: Drawing::Device,
            desktop: Some(Appearance::Dark),
            ..HeadlessOptions::new(WindowSize { width: 300.0, height: 60.0 })
        };
        let mut window = match HeadlessWindow::open(options, move || view! { TitleRoot(icon = icon) }) {
            Ok(window) => window,
            Err(err) if game_art::testing::no_device(&err) => {
                eprintln!("skipped: no graphics adapter to draw the title on");
                return None;
            }
            Err(err) => panic!("the title opens: {err}"),
        };
        settle_in_real_time(&mut window);

        Some(window)
    }

    /// The game draws a class icon pointing up; a replay tab's title shows it pointing right.
    #[test]
    fn the_class_icon_points_right() {
        let Some(mut window) = open(IconIn::Newest) else { return };

        game_art::testing::assert_points_right(&mut window, "wt-replay-title__class");
    }

    /// An old battle's title shows the icon of the build it was read through, which the newest
    /// build may no longer hold.
    #[test]
    fn the_class_icon_comes_from_the_battles_own_build() {
        let Some(mut window) = open(IconIn::BattleBuild) else { return };

        game_art::testing::assert_points_right(&mut window, "wt-replay-title__class");
    }
}
