//! What a page that reads the game install shows until a game directory is set.

use wows_toolkit_icons::Glyph;
use wows_toolkit_viewmodel::settings_drawer::Setting;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::view;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;

use crate::icons::AppIconProps;
use crate::shell::Shell;

const SHEET: &str = "wt-no-game-dir";

const CSS: &str = css!(
    ".wt-no-game-dir {
        display: flex;
        flex-direction: column;
        flex: 1 1 auto;
        align-items: center;
        justify-content: center;
        gap: 8px;
        min-width: 0;
        padding: 24px 16px;
        text-align: center;
        color: var(--wt-color-text-dim);
    }
    .wt-no-game-dir__title { font-size: 15px; color: var(--lui-color-text); }
    .wt-no-game-dir__body { max-width: 320px; font-size: 13px; }
    .wt-no-game-dir[data-compact] {
        flex: none;
        align-items: flex-start;
        justify-content: flex-start;
        padding: 12px;
        text-align: left;
    }
    .wt-no-game-dir[data-compact] .wt-no-game-dir__title { font-size: 13px; }
    .wt-no-game-dir[data-compact] .wt-no-game-dir__body { font-size: 12px; }
    .wt-no-game-dir__head { display: flex; flex-direction: column; align-items: center; gap: 8px; }
    .wt-no-game-dir[data-compact] .wt-no-game-dir__head { flex-direction: row; gap: 6px; }"
);

impl Shell {
    /// Whether no game directory has been entered. `false` until the settings have been read, so
    /// a page is not told to ask for what is on its way.
    pub fn wows_dir_unset(self) -> bool {
        self.services().settings.read(|settings| settings.wows_dir.is_empty()).unwrap_or(false)
    }
}

/// The card a page shows while it needs the game directory, with the button that opens that setting.
/// `body` says what the page does with the install. `compact` is for a narrow panel.
#[component]
pub fn NoGameDirectory(body: String, #[prop(optional)] compact: bool) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let shell = Shell::current();
    let icon = if compact { Glyph::FolderOpen } else { Glyph::Folder };

    view! {
        column(
            class = "wt-no-game-dir",
            attr:data-compact = compact.then(String::new),
            attr:data-testid = "no-game-dir"
        ) {
            row(class = "wt-no-game-dir__head") {
                AppIcon(glyph = icon)
                text(class = "wt-no-game-dir__title") {{t!("ui-no_game_dir-title").into_owned()}}
            }
            text(class = "wt-no-game-dir__body") {{body}}
            Button(
                size = ButtonSize::Sm,
                variant = ButtonVariant::Default,
                attr:data-testid = "no-game-dir-choose",
                on:click = move |_| shell.settings_drawer.open_at(Setting::WowsDirectory)
            ) {
                {t!("ui-no_game_dir-choose").into_owned()}
            }
        }
    }
}
