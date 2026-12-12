//! The stats card over chosen battles: the replays are read in the background, then a dialog
//! shows each section of the card, with toggles for which sections to show, and copies or saves
//! the shown sections, or one of them, as an image.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt as _;
use futures::channel::mpsc;
use image::ExtendedColorType;
use image::ImageFormat;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use thiserror::Error;
use wows_toolkit_config::StatsCardSection;
use wows_toolkit_config::StatsCardSections;
use wows_toolkit_replay_data::stats_card::read_card_battles;
use wows_toolkit_viewmodel::settings::keys;
use wows_toolkit_viewmodel::stats::card::StatsCard;
use wows_toolkit_viewmodel::stats::card::image::CardColors;
use wows_toolkit_viewmodel::stats::card::image::render_card;
use wows_toolkit_viewmodel::stats::card::sections::Align;
use wows_toolkit_viewmodel::stats::card::sections::SectionView;
use wows_toolkit_viewmodel::stats::card::sections::Table;
use wows_toolkit_viewmodel::stats::card::sections::Tile;
use wows_toolkit_viewmodel::stats::card::sections::Tone;
use wows_toolkit_viewmodel::stats::card::sections::section_heading;
use wows_toolkit_viewmodel::stats::card::sections::section_view;
use wows_toolkit_viewmodel::stats::card::sections::subtitle;
use wows_toolkit_viewmodel::stats::plot::PlotColor;
use wows_toolkit_viewmodel::stats::plot::image::PlotImage;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::platform::ColorScheme;
use zgui::prelude::try_use_window;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::CheckboxProps;
use zgui_ui::Checked;
use zgui_ui::DialogContentProps;
use zgui_ui::DialogFooterProps;
use zgui_ui::DialogHeaderProps;
use zgui_ui::DialogTitleProps;
use zgui_ui::InputProps;
use zgui_ui::LabelProps;
use zgui_ui::prelude::Binding;

use crate::icons::AppIconProps;
use crate::long_job::long_job;
use crate::long_job::short_job;
use crate::services::Job;
use crate::services::Progress;
use crate::services::Services;
use crate::shell::HostedDialogProps;
use crate::shell::Shell;
use crate::shell::palette::chosen;
use crate::tabs::replays::workspace::ReplayWorkspace;
use crate::theme::Semantic;
use crate::theme::palette_choice;

const SHEET: &str = "wt-stats-card";

/// The width tables are laid out in, inside the dialog's padding.
const TABLE_WIDTH: f32 = 880.0;

const CSS: &str = css!(
    ".wt-stats-card { width: 940px; max-width: 940px; }
    .wt-stats-card__head { display: flex; flex-direction: column; gap: 8px; }
    .wt-stats-card__toggles { display: flex; flex-wrap: wrap; gap: 4px 16px; }
    .wt-stats-card__toggle { display: flex; align-items: center; gap: 6px; font-size: 13px; }
    .wt-stats-card__body {
        display: flex;
        flex-direction: column;
        gap: 20px;
        max-height: 560px;
        overflow-y: auto;
        padding: 4px 8px 4px 0;
    }
    .wt-stats-card__subtitle { color: var(--wt-color-text-dim); font-size: 13px; }
    .wt-stats-card__section { display: flex; flex-direction: column; gap: 8px; }
    .wt-stats-card__section-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        border-bottom: 1px solid var(--lui-color-border);
        padding-bottom: 4px;
    }
    .wt-stats-card__heading { font-size: 16px; font-weight: 700; }
    .wt-stats-card__tiles { display: flex; flex-wrap: wrap; gap: 8px; }
    .wt-stats-card__tile {
        display: flex;
        flex-direction: column;
        gap: 2px;
        width: 208px;
        padding: 8px 12px;
        border-radius: var(--lui-radius);
        background-color: var(--lui-color-card);
    }
    .wt-stats-card__tile-label { font-size: 12px; color: var(--wt-color-text-dim); }
    .wt-stats-card__tile-value { font-size: 20px; }
    .wt-stats-card__table { display: flex; flex-direction: column; }
    .wt-stats-card__row { display: flex; align-items: center; min-height: 26px; font-size: 13px; }
    .wt-stats-card__row--header { color: var(--wt-color-text-dim); font-size: 12px; }
    .wt-stats-card__cell {
        display: flex;
        padding: 0 6px;
        overflow: hidden;
        white-space: nowrap;
        text-overflow: ellipsis;
    }
    .wt-stats-card__cell--end { justify-content: flex-end; }
    .wt-stats-card__note { font-size: 12px; color: var(--wt-color-text-dim); }
    [data-tone=\"win\"] { color: var(--wt-color-win); }
    [data-tone=\"loss\"] { color: var(--wt-color-loss); }
    [data-tone=\"draw\"] { color: var(--wt-color-draw); }
    [data-tone=\"dim\"] { color: var(--wt-color-text-dim); }
    [data-tone=\"warn\"] { color: var(--wt-color-warn); }"
);

/// Why a card image could not be made, copied or saved.
#[derive(Debug, Error)]
enum CardImageError {
    #[error("no image of the card's size can be made")]
    Size,
    #[error("the image could not be encoded as a PNG: {0}")]
    Encode(#[from] image::ImageError),
    #[error("the clipboard refused the image: {0}")]
    Clipboard(#[from] arboard::Error),
    #[error("the file could not be written: {0}")]
    Write(#[from] std::io::Error),
}

/// Reads `paths` into a card and opens the dialog that shows it.
pub fn create(workspace: ReplayWorkspace, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let shell = workspace.shell;
    let services = workspace.services;
    let toasts = shell.toasts();
    let Some(game_data) = services.game_data.cache_untracked() else {
        toasts.warn(t!("ui-stats-card-no_game_data").into_owned());
        return;
    };

    workspace.under_tab(|| {
        spawn_local(async move {
            let total = paths.len();
            let job = services.jobs.start(Job {
                name: t!("ui-stats-card-reading", done = 0, total = total).into_owned(),
                progress: Progress::new(0, total as u64),
            });
            let (report, mut steps) = mpsc::unbounded();
            let reading = long_job(move || {
                read_card_battles(&paths, &game_data, |progress| {
                    let _ = report.unbounded_send(progress);
                })
            });
            let watch = async {
                while let Some(step) = steps.next().await {
                    job.report(Job {
                        name: t!("ui-stats-card-reading", done = step.done, total = step.total).into_owned(),
                        progress: Progress::new(step.done as u64, step.total as u64),
                    });
                }
            };
            let (reads, ()) = futures::future::join(reading, watch).await;
            drop(job);
            let reads = match reads {
                Ok(reads) => reads,
                Err(err) => {
                    toasts.failed(t!("ui-stats-card-read_failed", reason = err.to_string()).into_owned());
                    return;
                }
            };

            open(shell, StatsCard::from_reads(reads));
        });
    });
}

/// What the image export of the dialog needs, held together for the buttons that make one.
#[derive(Clone, Copy)]
struct Export {
    shell: Shell,
    card: StoredValue<Arc<StatsCard>>,
    title: RwSignal<String, LocalStorage>,
    colors: CardColors,
}

impl Export {
    /// Puts `sections` of the card on the clipboard as one image.
    fn copy(self, sections: Vec<StatsCardSection>) {
        let (card, title, colors) = (self.card.get_value(), self.title.get_untracked(), self.colors);
        let shell = self.shell;
        spawn_local(async move {
            let copied = short_job(move || -> Result<(), CardImageError> {
                let image = render_card(&card, &title, &sections, colors).ok_or(CardImageError::Size)?;
                copy_image(&image)
            })
            .flattened()
            .await;

            let Some(toasts) = shell.try_toasts() else { return };
            match copied {
                Ok(()) => {
                    toasts.ok(t!("ui-stats-card-copied").into_owned());
                }
                Err(err) => {
                    tracing::warn!("stats card: the image could not be copied: {err}");
                    toasts.failed(t!("ui-stats-card-copy_failed", reason = err.to_string()).into_owned());
                }
            }
        });
    }

    /// Asks where to save `sections` of the card, named after its title, and writes them there.
    fn save(self, sections: Vec<StatsCardSection>) {
        let (card, title, colors) = (self.card.get_value(), self.title.get_untracked(), self.colors);
        let shell = self.shell;
        let asked = wows_toolkit_services::dialog::save_file(
            Some(t!("ui-stats-card-save_title").as_ref()),
            &format!("{}.png", file_stem(&title)),
            Some(wows_toolkit_services::dialog::Filter { label: "PNG", extensions: &["png"] }),
        );
        spawn_local(async move {
            let Some(path) = chosen(shell, asked).await else { return };
            let shown = path.display().to_string();
            let written = short_job(move || -> Result<(), CardImageError> {
                let image = render_card(&card, &title, &sections, colors).ok_or(CardImageError::Size)?;
                std::fs::write(&path, encode_png(&image)?)?;
                Ok(())
            })
            .flattened()
            .await;

            let Some(toasts) = shell.try_toasts() else { return };
            match written {
                Ok(()) => {
                    toasts.ok(t!("ui-stats-card-saved", path = shown).into_owned());
                }
                Err(err) => {
                    tracing::warn!("stats card: the image could not be saved: {err}");
                    toasts.failed(t!("ui-stats-card-save_failed", reason = err.to_string()).into_owned());
                }
            }
        });
    }
}

/// Shows `card` under a title the reader can change, with section toggles, Copy and Save.
fn open(shell: Shell, card: StatsCard) {
    let card = Arc::new(card);
    shell.dialogs.open(move |handle| {
        install_stylesheet(SHEET, CSS);
        // Read where the dialog is built, which is where the window's color scheme is known.
        let colors = card_colors(shell);
        let services = Services::current();
        let card = StoredValue::new(Arc::clone(&card));
        let title = RwSignal::new_local(card.with_value(|card| card.default_title()));
        let export = Export { shell, card, title, colors };
        // Every section is shown until the settings are read, as the setting's own default is.
        let shown = Signal::derive_local(move || {
            services.settings.read(|settings| settings.replay.stats_card_sections).unwrap_or_default()
        });
        let views: Vec<SectionView> = card.with_value(|card| {
            StatsCardSection::ALL.into_iter().filter_map(|section| section_view(card, section, None)).collect()
        });
        let views = StoredValue::new_local(views);
        // What an export draws: the sections turned on that have anything to show.
        let enabled = move |shown: StatsCardSections| {
            views.with_value(|views| {
                views.iter().map(|view| view.section).filter(|section| shown.shows(*section)).collect::<Vec<_>>()
            })
        };
        let subtitle_line = card.with_value(|card| subtitle(card));
        let body = move || {
            let shown = shown.get();
            let panels: Vec<AnyView> = views.with_value(|views| {
                views
                    .iter()
                    .filter(|view| shown.shows(view.section))
                    .map(|view| section_panel(view.clone(), export))
                    .collect()
            });
            if panels.is_empty() {
                return AnyView::new(view! {
                    text(class = "wt-stats-card__note") {{t!("ui-stats-card-nothing_shown").into_owned()}}
                });
            }

            AnyView::new(view! { {panels} })
        };
        let nothing_shown = Signal::derive_local(move || enabled(shown.get()).is_empty());

        AnyView::new(view! {
            HostedDialog(handle = handle) {
                DialogContent(class = "wt-stats-card", attr:data-testid = "stats-card-dialog") {
                    DialogHeader {
                        DialogTitle {{t!("ui-stats-card-dialog_title").into_owned()}}
                    }
                    column(class = "wt-stats-card__head") {
                        Input(
                            value = title,
                            label = t!("ui-stats-card-title_label").into_owned(),
                            placeholder = t!("ui-stats-card-title_label").into_owned(),
                            attr:data-testid = "stats-card-title"
                        )
                        text(class = "wt-stats-card__subtitle") {{subtitle_line.clone()}}
                        row(class = "wt-stats-card__toggles", attr:data-testid = "stats-card-sections") {
                            for section in move || StatsCardSection::ALL.to_vec(), key = |section: &StatsCardSection| *section as usize {
                                SectionToggle(section = section)
                            }
                        }
                    }
                    column(class = "wt-stats-card__body", attr:data-testid = "stats-card-body") {
                        {body}
                    }
                    DialogFooter {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            attr:data-testid = "stats-card-close",
                            on:click = move |_| handle.close()
                        ) {
                            {t!("ui-stats-card-close").into_owned()}
                        }
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            disabled = nothing_shown,
                            attr:data-testid = "stats-card-copy",
                            on:click = move |_| export.copy(enabled(shown.get_untracked()))
                        ) {
                            {t!("ui-stats-card-copy").into_owned()}
                        }
                        Button(
                            size = ButtonSize::Sm,
                            disabled = nothing_shown,
                            attr:data-testid = "stats-card-save",
                            on:click = move |_| export.save(enabled(shown.get_untracked()))
                        ) {
                            {t!("ui-stats-card-save").into_owned()}
                        }
                    }
                }
            }
        })
    });
}

/// One section's checkbox, writing the replay settings as it changes.
#[component]
fn SectionToggle(section: StatsCardSection) -> impl IntoView {
    let services = Services::current();
    let checked = Signal::derive_local(move || {
        // Checked until the settings are read, as the setting's own default is.
        let shown =
            services.settings.read(|settings| settings.replay.stats_card_sections.shows(section)).unwrap_or(true);
        if shown { Checked::Yes } else { Checked::No }
    });
    let set = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.stats_card_sections.set(section, checked == Checked::Yes);
            settings.replay.clone()
        });
    };
    let control = NodeRef::new();
    let name = NodeRef::new();

    view! {
        row(class = "wt-stats-card__toggle") {
            Checkbox(
                checked = Binding::controlled(checked, set),
                node_ref = control,
                labelled_by = name,
                attr:data-testid = format!("stats-card-section-{section:?}")
            )
            Label(node_ref = name, control = control) {{section_heading(section)}}
        }
    }
}

/// One section: its heading with a button that copies it alone, its figures, its table and its
/// notes.
fn section_panel(view: SectionView, export: Export) -> AnyView {
    let section = view.section;
    let copy_label = t!("ui-stats-card-copy_section").into_owned();
    let copy_tip = copy_label.clone();
    let tiles: Vec<AnyView> = view.tiles.iter().map(tile_view).collect();
    let table = view.table.as_ref().map(table_view);
    let notes: Vec<AnyView> = view
        .notes
        .iter()
        .map(|note| {
            AnyView::new(view! {
                text(class = "wt-stats-card__note", attr:data-tone = tone_name(note.tone)) {{note.text.clone()}}
            })
        })
        .collect();

    AnyView::new(view! {
        column(class = "wt-stats-card__section", attr:data-testid = format!("stats-card-section-view-{section:?}")) {
            row(class = "wt-stats-card__section-head") {
                text(class = "wt-stats-card__heading") {{view.heading.clone()}}
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Ghost,
                            size = ButtonSize::IconSm,
                            a11y:label = copy_tip.clone(),
                            attr:data-testid = format!("stats-card-copy-{section:?}"),
                            on:click = move |_| export.copy(vec![section])
                        ) {
                            AppIcon(glyph = wows_toolkit_icons::Glyph::Copy)
                        }
                    }
                    TooltipContent {{copy_label.clone()}}
                }
            }
            row(class = "wt-stats-card__tiles") {
                {tiles}
            }
            {table}
            {notes}
        }
    })
}

fn tile_view(tile: &Tile) -> AnyView {
    let body = view! {
        column(class = "wt-stats-card__tile") {
            text(class = "wt-stats-card__tile-label") {{tile.label.clone()}}
            text(class = "wt-stats-card__tile-value", attr:data-tone = tone_name(tile.tone)) {{tile.value.clone()}}
        }
    };
    let Some(hint) = tile.hint.clone() else { return AnyView::new(body) };

    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {{body}}
            TooltipContent {{hint.clone()}}
        }
    })
}

fn table_view(table: &Table) -> AnyView {
    let total_weight: f32 = table.columns.iter().map(|column| column.weight).sum();
    let widths: Vec<(String, Align)> = table
        .columns
        .iter()
        .map(|column| (format!("{}px", (TABLE_WIDTH * column.weight / total_weight).floor()), column.align))
        .collect();
    let cell = |(width, align): &(String, Align), text: String, tone: Tone| {
        let class = match align {
            Align::Start => "wt-stats-card__cell",
            Align::End => "wt-stats-card__cell wt-stats-card__cell--end",
        };
        AnyView::new(view! {
            box(class = class, style:width = width.clone()) {
                text(attr:data-tone = tone_name(tone)) {{text}}
            }
        })
    };
    let header: Vec<AnyView> = widths
        .iter()
        .zip(&table.columns)
        .map(|(width, column)| cell(width, column.header.clone(), Tone::Normal))
        .collect();
    let rows: Vec<AnyView> = table
        .rows
        .iter()
        .map(|row| {
            let cells: Vec<AnyView> =
                widths.iter().zip(&row.cells).map(|(width, item)| cell(width, item.text.clone(), item.tone)).collect();
            AnyView::new(view! { row(class = "wt-stats-card__row") { {cells} } })
        })
        .collect();

    AnyView::new(view! {
        column(class = "wt-stats-card__table") {
            row(class = "wt-stats-card__row wt-stats-card__row--header") { {header} }
            {rows}
        }
    })
}

/// The `data-tone` a tone is styled by.
const fn tone_name(tone: Tone) -> &'static str {
    match tone {
        Tone::Normal => "normal",
        Tone::Dim => "dim",
        Tone::Win => "win",
        Tone::Loss => "loss",
        Tone::Draw => "draw",
        Tone::Warn => "warn",
    }
}

/// The palette on screen, with the toolkit's win, loss and draw tones for its appearance.
fn card_colors(shell: Shell) -> CardColors {
    let desktop = match try_use_window().map(|window| window.color_scheme().get_untracked()) {
        Some(ColorScheme::Dark) => landaire_ui::Appearance::Dark,
        _ => landaire_ui::Appearance::Light,
    };
    let palette = palette_choice(shell.appearance.theme.get_untracked()).palette(desktop);
    let semantic = Semantic::for_appearance(palette.appearance);

    CardColors {
        background: plot_color(palette.panel),
        panel: plot_color(palette.card),
        stripe: plot_color(palette.faint),
        border: plot_color(palette.border),
        text: plot_color(semantic.text_strong),
        text_dim: plot_color(semantic.text_dim),
        win: plot_color(semantic.win),
        loss: plot_color(semantic.loss),
        draw: plot_color(semantic.draw),
        warn: plot_color(semantic.warn),
    }
}

fn plot_color(color: landaire_ui::Rgb) -> PlotColor {
    let channel = |value: u8| f32::from(value) / 255.0;

    PlotColor::new(channel(color.red()), channel(color.green()), channel(color.blue()), 1.0)
}

/// Puts `image` on the clipboard. zgui's clipboard writes text only, so this goes through
/// `arboard`.
fn copy_image(image: &PlotImage) -> Result<(), CardImageError> {
    let data = arboard::ImageData {
        width: image.width as usize,
        height: image.height as usize,
        bytes: image.rgba.as_slice().into(),
    };
    arboard::Clipboard::new()?.set_image(data)?;

    Ok(())
}

/// The image as a PNG. The card's background is opaque, so the canvas's premultiplied pixels are
/// already the straight RGBA a PNG holds.
fn encode_png(image: &PlotImage) -> Result<Vec<u8>, image::ImageError> {
    let mut png = Vec::new();
    image::write_buffer_with_format(
        &mut Cursor::new(&mut png),
        &image.rgba,
        image.width,
        image.height,
        ExtendedColorType::Rgba8,
        ImageFormat::Png,
    )?;

    Ok(png)
}

/// `title` with the characters a file name cannot hold on Windows replaced. A title with nothing
/// left is named for what it is.
fn file_stem(title: &str) -> String {
    let stem: String =
        title.trim().chars().map(|ch| if ch.is_control() || r#"<>:"/\|?*"#.contains(ch) { '-' } else { ch }).collect();
    let stem = stem.trim_end_matches(['.', ' ']);
    if stem.is_empty() {
        return "stats-card".to_owned();
    }

    stem.to_owned()
}

#[cfg(test)]
mod tests {
    use wows_toolkit_viewmodel::stats::card::CardRead;

    use super::*;

    /// What a save writes decodes back to the drawn card's own pixels.
    #[test]
    fn a_saved_card_is_a_png_of_the_drawn_card() {
        let card = StatsCard::from_reads([CardRead::NoResults, CardRead::Unreadable]);
        let gray = |level: f32| PlotColor::new(level, level, level, 1.0);
        let colors = CardColors {
            background: gray(0.1),
            panel: gray(0.15),
            stripe: gray(0.12),
            border: gray(0.3),
            text: gray(0.9),
            text_dim: gray(0.5),
            win: PlotColor::new(0.4, 0.85, 0.5, 1.0),
            loss: PlotColor::new(0.95, 0.5, 0.5, 1.0),
            draw: gray(0.9),
            warn: PlotColor::new(0.9, 0.65, 0.3, 1.0),
        };

        let image = render_card(&card, "Clan Battle 2026-10-29", &StatsCardSection::ALL, colors).expect("drawn");
        let png = encode_png(&image).expect("the image encodes");
        let decoded = image::load_from_memory_with_format(&png, ImageFormat::Png).expect("the PNG decodes").to_rgba8();

        assert_eq!((decoded.width(), decoded.height()), (image.width, image.height));
        assert_eq!(decoded.as_raw(), &image.rgba);
    }

    #[test]
    fn a_title_becomes_a_file_name_windows_accepts() {
        assert_eq!(file_stem("Clan Battles 2026-10-29"), "Clan Battles 2026-10-29");
        assert_eq!(file_stem("CB: [ABC] vs <XYZ>?"), "CB- [ABC] vs -XYZ--");
        assert_eq!(file_stem(" ... "), "stats-card");
    }
}
