//! What every window of the app shares: the frame drawn where the desktop draws none, and
//! remembering where the window was
//! (`wows_toolkit_config::WindowKind`).

use std::time::Duration;

use landaire_ui::TitleBarProps;
use landaire_ui::TitleBarStrings;
use landaire_ui::WindowFrameProps;
use wows_toolkit_config::WindowKind;
use wows_toolkit_config::WindowSettings;
use wt_translations::t;
use zgui::App;
use zgui::component;
use zgui::css;
use zgui::prelude::FullscreenMode;
use zgui::prelude::WindowHandle;
use zgui::prelude::WindowOptions;
use zgui::prelude::try_use_window;
use zgui::reactive::Callable;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::SetValue;
use zgui::view;
use zgui::view::Children;
use zgui::view::IntoView;
use zgui::view::Timers;
use zgui::view::install_stylesheet;

use crate::app_icon;
use crate::services::Services;

/// Where the main window opens when nothing was remembered.
const DEFAULT_ORIGIN: (f32, f32) = (200.0, 120.0);
const DEFAULT_SIZE: (f32, f32) = (1200.0, 800.0);

const SHEET: &str = "wt-window-shell";

// The title box clips its overflow, so the icon holds its size while the text gives way.
const CSS: &str = css!(
    ".wt-window-shell__icon {
        flex: none;
        width: 18px;
        height: 18px;
        margin-right: 8px;
    }"
);

/// The main window's title.
pub fn main_window_title() -> String {
    format!("{} v{}", wows_toolkit_config::APP_NAME, env!("CARGO_PKG_VERSION"))
}

/// A window's content, under the title bar and inside the frame the app draws when the desktop
/// draws neither, as a Wayland compositor without server-side decorations does. Elsewhere the
/// desktop's own frame stays and the content fills the window.
#[component]
pub fn DecoratedWindow(#[prop(into)] title: String, children: Children) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let title = StoredValue::new_local(title);
    let strings = TitleBarStrings {
        minimize: t!("ui-windows-minimize").into_owned(),
        maximize: t!("ui-windows-maximize").into_owned(),
        restore: t!("ui-windows-restore").into_owned(),
        close: t!("ui-windows-close").into_owned(),
    };

    view! {
        WindowFrame(attr:data-testid = "window-frame") {
            TitleBar(strings = strings, attr:data-testid = "window-title-bar") {
                image(class = "wt-window-shell__icon", src = app_icon::image_src(), a11y:hidden = true)
                text {{title.get_value()}}
            }
            {children.into_view_once()}
        }
    }
}

/// How the main window should open, as the shared row remembers it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainWindowGeometry(Option<WindowSettings>);

impl MainWindowGeometry {
    /// Read straight from the database, before the window opens: a position can only be asked for
    /// when the window is made.
    pub fn remembered() -> Self {
        Self(wows_toolkit_config::load_main_window_settings())
    }

    /// What the window opens with, for [`RememberGeometry`].
    pub fn opened_with(self) -> Option<WindowSettings> {
        self.0
    }

    /// `app`, opening where the window was, falling back to the defaults for whatever is not
    /// remembered.
    pub fn apply(self, app: App) -> App {
        let saved = self.0.unwrap_or_default();
        let [width, height] = saved.inner_size_points.unwrap_or([DEFAULT_SIZE.0, DEFAULT_SIZE.1]);
        let [x, y] = saved.outer_position_points.unwrap_or([DEFAULT_ORIGIN.0, DEFAULT_ORIGIN.1]);
        let fullscreen = saved.fullscreen.then_some(FullscreenMode::Borderless);

        app.with_size(width, height).with_position(x, y).with_maximized(saved.maximized).with_fullscreen(fullscreen)
    }
}

/// Options for a secondary window titled `title`, opening as `saved` remembers it, at
/// `default_size` when no size was remembered.
pub fn secondary_window_options(
    title: String,
    saved: Option<WindowSettings>,
    default_size: (f32, f32),
) -> WindowOptions {
    let saved = saved.unwrap_or_default();
    let [width, height] = saved.inner_size_points.unwrap_or([default_size.0, default_size.1]);
    let fullscreen = saved.fullscreen.then_some(FullscreenMode::Borderless);

    let options = WindowOptions::new(title)
        .with_icon(app_icon::window_icon())
        .with_size(width, height)
        .with_maximized(saved.maximized)
        .with_fullscreen(fullscreen);
    match saved.outer_position_points {
        Some([x, y]) => options.with_position(x, y),
        None => options,
    }
}

/// What `window` would have to be opened with to come back as it is, given `previous`, the geometry
/// it was opened with or last seen at. `None` while the window is closed or [`restore_geometry`]
/// has nothing to read.
fn geometry_of(window: &WindowHandle, previous: WindowSettings) -> Option<WindowSettings> {
    if !window.is_open() {
        return None;
    }
    // The content size is divided by the zoom, and a window opens at its size before the zoom
    // applies. Without this the window shrinks by the zoom on every launch.
    let zoom = window.zoom().get_untracked().get();
    let size = window.size().get_untracked();
    let observed = Observed {
        minimized: window.is_minimized() == Some(true),
        maximized: window.maximized().get_untracked(),
        fullscreen: window.fullscreen().get_untracked().is_some(),
        size: [size.width.0 * zoom, size.height.0 * zoom],
        position: window.position().map(|at| [at.x.0, at.y.0]),
    };
    restore_geometry(observed, previous)
}

/// What a window reports of itself.
#[derive(Clone, Copy, Debug)]
struct Observed {
    minimized: bool,
    maximized: bool,
    fullscreen: bool,
    /// The content size without the zoom.
    size: [f32; 2],
    position: Option<[f32; 2]>,
}

/// The geometry a window seen as `observed` opens with, given `previous`.
///
/// `None` for a minimized window or one with no size yet: Windows reports a minimized window as
/// zero-sized and off every output. A maximized or full screen window has the size of its output,
/// so the size it restores to is kept from `previous`. Its position is kept as observed, since it
/// names the output the window covers, which the desktop can move it to without it ever being
/// seen restored there.
fn restore_geometry(observed: Observed, previous: WindowSettings) -> Option<WindowSettings> {
    let [width, height] = observed.size;
    if observed.minimized || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let Observed { maximized, fullscreen, position, .. } = observed;
    if maximized || fullscreen {
        return Some(WindowSettings { maximized, fullscreen, outer_position_points: position, ..previous });
    }
    Some(WindowSettings {
        inner_size_points: Some(observed.size),
        outer_position_points: position,
        fullscreen: false,
        maximized: false,
    })
}

/// Keeps what is remembered for `kind` in step with the window it is in while it is open.
/// `on_change` hears each new geometry, for an opener that keeps its own copy.
///
/// Polled rather than driven by the window's signals: its position has no signal, and a window
/// that is only moved changes nothing else.
#[component]
pub fn RememberGeometry(
    kind: WindowKind,
    /// What the window was opened with. A window opened maximized restores to this size.
    opened_with: Option<WindowSettings>,
    #[prop(optional)] on_change: Option<UnsyncCallback<WindowSettings>>,
) -> impl IntoView {
    const POLL: Duration = Duration::from_secs(1);

    let services = Services::current();
    let (Some(window), Some(timers)) = (try_use_window(), Timers::current()) else {
        return;
    };

    let opened_with = opened_with.unwrap_or_default();
    let seen = StoredValue::new_local(geometry_of(&window, opened_with).unwrap_or(opened_with));
    let written = StoredValue::new_local(seen.get_value());
    let watched = window.clone();
    let polling = timers.set_interval(POLL, move || {
        let Some(geometry) = geometry_of(&watched, seen.get_value()) else { return };
        seen.set_value(geometry);
        if geometry == written.get_value() {
            return;
        }
        if let Some(on_change) = on_change {
            on_change.run(geometry);
        }
        // Not remembered as written until the database is open to take it.
        if store(services, kind, geometry) {
            written.set_value(geometry);
        }
    });

    // The poll can be a second behind, and resizing a window and then closing it is one gesture.
    let closing = window.clone();
    on_cleanup_local(move || {
        drop(polling);
        let geometry = geometry_of(&closing, seen.get_value()).unwrap_or(seen.get_value());
        if geometry != written.get_value() {
            if let Some(on_change) = on_change {
                on_change.run(geometry);
            }
            store_before_exit(services, kind, geometry);
        }
    });
}

/// Writes `geometry` for `kind` in the background. `false` when the database is not open yet.
fn store(services: Services, kind: WindowKind, geometry: WindowSettings) -> bool {
    let Some(pool) = services.settings.pool() else {
        return false;
    };

    let written =
        services.on_tokio(async move { wows_toolkit_config::store_window_settings(&pool, kind, geometry).await });
    zgui::task::spawn_detached(async move {
        match written.await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => tracing::error!("window geometry: {kind:?} could not be written: {err}"),
            Err(err) => tracing::error!("window geometry: the write of {kind:?} did not complete: {err}"),
        }
    });
    true
}

/// Writes `geometry` for `kind` before returning.
///
/// For a window going away: the process may exit straight after, and a background write would be
/// lost with it. One row, so the UI thread waits only for that.
fn store_before_exit(services: Services, kind: WindowKind, geometry: WindowSettings) {
    // The pool first: `None` once the services are gone, which a secondary window outlives.
    let Some(pool) = services.settings.pool() else { return };
    let Some(runtime) = services.runtime() else { return };

    if let Err(err) = runtime.block_on(wows_toolkit_config::store_window_settings(&pool, kind, geometry)) {
        tracing::error!("window geometry: {kind:?} could not be written as the window closed: {err}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use wows_toolkit_config::WindowKind;
    use wows_toolkit_config::WindowSettings;
    use wows_toolkit_services::settings::StartupSettings;
    use zgui::reactive::Mounted;

    use super::store;
    use super::store_before_exit;
    use crate::services::Services;

    /// A secondary window outlives the main window that owns the services when the app exits. Its
    /// geometry poll and its cleanup then find no database rather than a freed value.
    #[test]
    fn geometry_is_not_stored_once_the_services_are_gone() {
        zgui::reactive::install().expect("the reactive runtime installs");
        let runtime = Arc::new(wows_toolkit_services::runtime::build().expect("a tokio runtime starts"));
        let main = Mounted::new();
        let services = main.with(|| Services::provide(Some(Arc::clone(&runtime))));
        let pool = runtime.block_on(wows_toolkit_config::test_pool());
        let settings = runtime.block_on(StartupSettings::load(&pool));
        services.settings.adopt(settings, pool);
        assert!(services.settings.pool().is_some(), "the database is open while the main window is");

        main.unmount();
        let geometry = WindowSettings { inner_size_points: Some([640.0, 480.0]), ..WindowSettings::default() };
        assert!(!store(services, WindowKind::ReplayRenderer, geometry), "nothing is left to store into");
        store_before_exit(services, WindowKind::ReplayRenderer, geometry);
    }

    /// A window opened at a size under a zoom remembers that size, not the smaller content size the
    /// zoom leaves, so it opens at the same size next launch.
    #[test]
    fn a_zoomed_window_remembers_the_size_it_opened_at() {
        use std::cell::RefCell;
        use std::rc::Rc;

        use landaire_ui::test_support::HeadlessOptions;
        use landaire_ui::test_support::HeadlessWindow;
        use landaire_ui::test_support::WindowSize;
        use zgui::prelude::Zoom;
        use zgui::prelude::try_use_window;
        use zgui::view;

        use super::geometry_of;

        let mut options = HeadlessOptions::new(WindowSize { width: 1200.0, height: 800.0 });
        options.zoom = Zoom::new(1.15).expect("1.15 is in range");
        let handle = Rc::new(RefCell::new(None));
        let captured = Rc::clone(&handle);
        let mut window = HeadlessWindow::open(options, move || {
            *captured.borrow_mut() = try_use_window();
            view! { text {"body"} }
        })
        .expect("the window opens headlessly");
        window.advance(std::time::Duration::from_millis(100));

        let handle = handle.borrow().clone().expect("the view runs in a window");
        let [width, height] = geometry_of(&handle, WindowSettings::default())
            .and_then(|geometry| geometry.inner_size_points)
            .expect("the size is known");
        assert!((width - 1200.0).abs() < 0.5 && (height - 800.0).abs() < 0.5, "remembered {width}x{height}");
    }

    fn observed(size: [f32; 2], position: [f32; 2]) -> super::Observed {
        super::Observed { minimized: false, maximized: false, fullscreen: false, size, position: Some(position) }
    }

    /// Windows reports a minimized window at 0x0 and -32000, -32000. Remembering that opens the
    /// next launch off every output.
    #[test]
    fn a_minimized_window_is_not_remembered() {
        let previous = WindowSettings {
            inner_size_points: Some([1200.0, 800.0]),
            outer_position_points: Some([200.0, 120.0]),
            ..WindowSettings::default()
        };
        let minimized = super::Observed { minimized: true, ..observed([0.0, 0.0], [-32000.0, -32000.0]) };
        assert_eq!(super::restore_geometry(minimized, previous), None);

        // The size can arrive after the window says it is restored.
        let restoring = observed([0.0, 0.0], [200.0, 120.0]);
        assert_eq!(super::restore_geometry(restoring, previous), None);
    }

    /// A maximized window restores to the size it had before, so that size is what is remembered.
    /// Remembering the maximized size restores the window to the whole screen with its edges off it.
    /// The output it is maximized on is remembered, which can differ from the one it was restored
    /// on, as when Windows moves a maximized window to another output.
    #[test]
    fn a_maximized_window_remembers_its_output_and_the_size_it_restores_to() {
        let normal = super::restore_geometry(observed([1200.0, 800.0], [200.0, 120.0]), WindowSettings::default())
            .expect("a shown window has a geometry");

        let maximized = super::Observed { maximized: true, ..observed([2560.0, 1377.0], [2552.0, -8.0]) };
        let remembered = super::restore_geometry(maximized, normal).expect("a maximized window has a geometry");
        assert_eq!(
            remembered,
            WindowSettings { maximized: true, outer_position_points: Some([2552.0, -8.0]), ..normal }
        );

        let fullscreen = super::Observed { fullscreen: true, ..observed([2560.0, 1440.0], [2560.0, 0.0]) };
        let remembered = super::restore_geometry(fullscreen, normal).expect("a full screen window has a geometry");
        assert_eq!(
            remembered,
            WindowSettings { fullscreen: true, outer_position_points: Some([2560.0, 0.0]), ..normal }
        );
    }

    /// The title bar and frame appear only while the desktop leaves the frame to the app, and go
    /// again when it takes the frame back.
    #[test]
    fn the_app_draws_a_frame_only_where_the_desktop_draws_none() {
        use landaire_ui::ThemeRootProps;
        use landaire_ui::test_support::HeadlessOptions;
        use landaire_ui::test_support::HeadlessWindow;
        use landaire_ui::test_support::WindowSize;
        use zgui::platform::DecorationSource;
        use zgui::view;

        use super::DecoratedWindowProps;

        let options = HeadlessOptions::new(WindowSize { width: 640.0, height: 400.0 });
        let mut window = HeadlessWindow::open(options, || {
            view! {
                ThemeRoot {
                    DecoratedWindow(title = "Tactics Board") {
                        text(attr:data-testid = "window-body") {"body"}
                    }
                }
            }
        })
        .expect("the window opens headlessly");
        window.advance(std::time::Duration::from_millis(100));
        assert!(window.by_test_id("window-body").is_some());
        assert!(window.by_test_id("window-title-bar").is_none(), "the desktop's own title bar is the only one");

        window.set_decoration_source(DecorationSource::Application).expect("the window is open");
        window.advance(std::time::Duration::from_millis(100));
        let bar = window.by_test_id("window-title-bar").expect("the app draws a title bar");
        let frame = window.by_test_id("window-frame").expect("the frame is there");
        assert!(window.bounds(bar).is_some_and(|bounds| bounds.size.height.0 > 0.0));
        assert!(window.by_attribute("data-framed", "true").is_some_and(|framed| framed == frame));
        assert!(window.by_label("Close").is_some(), "the window can be closed from the app's bar");

        window.set_decoration_source(DecorationSource::Platform).expect("the window is open");
        window.advance(std::time::Duration::from_millis(100));
        assert!(window.by_test_id("window-title-bar").is_none());
        assert!(window.by_attribute("data-framed", "true").is_none());
    }
}
