//! Drawing stats card sections into one image, sized to stay legible once a chat client scales
//! it down to its embed width.

use wows_toolkit_config::StatsCardSection;
use wt_translations::t;

use crate::stats::card::StatsCard;
use crate::stats::card::sections::Align;
use crate::stats::card::sections::SectionView;
use crate::stats::card::sections::Table;
use crate::stats::card::sections::Tile;
use crate::stats::card::sections::Tone;
use crate::stats::card::sections::section_view;
use crate::stats::card::sections::subtitle;
use crate::stats::plot::PlotCanvas;
use crate::stats::plot::PlotColor;
use crate::stats::plot::PlotPoint;
use crate::stats::plot::PlotRect;
use crate::stats::plot::image::ImageCanvas;
use crate::stats::plot::image::PlotImage;

/// Rows a table shows in the image before the rest are summed up in one line.
pub const IMAGE_ROWS: usize = 15;

const WIDTH: f32 = 1000.0;
const PAD: f32 = 40.0;
const CONTENT: f32 = WIDTH - 2.0 * PAD;
const GAP: f32 = 20.0;

const TITLE_SIZE: f32 = 40.0;
const TITLE_HEIGHT: f32 = 52.0;
const SUBTITLE_SIZE: f32 = 24.0;
const SUBTITLE_HEIGHT: f32 = 36.0;

const HEADING_SIZE: f32 = 26.0;
const HEADING_HEIGHT: f32 = 44.0;

const TILE_COLUMNS: usize = 4;
const TILE_GAP: f32 = 12.0;
const TILE_HEIGHT: f32 = 76.0;
const TILE_LABEL_SIZE: f32 = 17.0;
const TILE_VALUE_SIZE: f32 = 28.0;

const HEADER_SIZE: f32 = 17.0;
const HEADER_HEIGHT: f32 = 32.0;
const ROW_SIZE: f32 = 21.0;
const ROW_HEIGHT: f32 = 36.0;
const CELL_PAD: f32 = 10.0;

const NOTE_SIZE: f32 = 18.0;
const NOTE_HEIGHT: f32 = 28.0;

/// What the card is drawn in, taken from the app's palette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardColors {
    pub background: PlotColor,
    /// The tiles.
    pub panel: PlotColor,
    /// Every other table row.
    pub stripe: PlotColor,
    pub border: PlotColor,
    pub text: PlotColor,
    pub text_dim: PlotColor,
    pub win: PlotColor,
    pub loss: PlotColor,
    pub draw: PlotColor,
    pub warn: PlotColor,
}

impl CardColors {
    fn of(&self, tone: Tone) -> PlotColor {
        match tone {
            Tone::Normal => self.text,
            Tone::Dim => self.text_dim,
            Tone::Win => self.win,
            Tone::Loss => self.loss,
            Tone::Draw => self.draw,
            Tone::Warn => self.warn,
        }
    }
}

/// Draws the `sections` of `card` that have anything to show under `title`, each table cut to
/// [`IMAGE_ROWS`].
///
/// `None` only when no pixmap of the card's size can be made.
pub fn render_card(
    card: &StatsCard,
    title: &str,
    sections: &[StatsCardSection],
    colors: CardColors,
) -> Option<PlotImage> {
    let views: Vec<SectionView> =
        sections.iter().filter_map(|section| section_view(card, *section, Some(IMAGE_ROWS))).collect();

    render(title, &subtitle(card), &views, colors)
}

/// Draws `sections` under `title` and `subtitle`.
///
/// `None` only when no pixmap of the card's size can be made.
pub fn render(title: &str, subtitle: &str, sections: &[SectionView], colors: CardColors) -> Option<PlotImage> {
    let height = PAD + TITLE_HEIGHT + SUBTITLE_HEIGHT + sections.iter().map(section_height).sum::<f32>() + PAD;
    let mut canvas = ImageCanvas::new(WIDTH as u32, height.ceil() as u32, colors.background)?;

    let mut y = PAD;
    let title = fit(&mut canvas, title, TITLE_SIZE, CONTENT);
    canvas.text(PlotPoint::new(PAD, y), &title, TITLE_SIZE, colors.text);
    y += TITLE_HEIGHT;
    canvas.text(PlotPoint::new(PAD, y), subtitle, SUBTITLE_SIZE, colors.text_dim);
    y += SUBTITLE_HEIGHT;

    for section in sections {
        y = draw_section(&mut canvas, section, colors, y);
    }

    Some(canvas.into_image())
}

fn section_height(section: &SectionView) -> f32 {
    let tile_rows = section.tiles.len().div_ceil(TILE_COLUMNS);
    let tiles = if tile_rows == 0 { 0.0 } else { tile_rows as f32 * (TILE_HEIGHT + TILE_GAP) };
    let table = section.table.as_ref().map_or(0.0, |table| {
        let more = if table.more > 0 { NOTE_HEIGHT } else { 0.0 };
        HEADER_HEIGHT + table.rows.len() as f32 * ROW_HEIGHT + more + TILE_GAP
    });

    GAP + HEADING_HEIGHT + tiles + table + section.notes.len() as f32 * NOTE_HEIGHT
}

/// Draws one section from `top`, returning where the next one starts.
fn draw_section(canvas: &mut ImageCanvas, section: &SectionView, colors: CardColors, top: f32) -> f32 {
    let mut y = top + GAP;
    canvas.polyline(&[PlotPoint::new(PAD, y), PlotPoint::new(WIDTH - PAD, y)], 1.0, colors.border);
    canvas.text(PlotPoint::new(PAD, y + 8.0), &section.heading, HEADING_SIZE, colors.text);
    y += HEADING_HEIGHT;

    let tile_width = (CONTENT - (TILE_COLUMNS - 1) as f32 * TILE_GAP) / TILE_COLUMNS as f32;
    for (index, tile) in section.tiles.iter().enumerate() {
        let x = PAD + (index % TILE_COLUMNS) as f32 * (tile_width + TILE_GAP);
        let tile_top = y + (index / TILE_COLUMNS) as f32 * (TILE_HEIGHT + TILE_GAP);
        draw_tile(canvas, tile, colors, PlotRect::new(x, tile_top, tile_width, TILE_HEIGHT));
    }
    y += section.tiles.len().div_ceil(TILE_COLUMNS) as f32 * (TILE_HEIGHT + TILE_GAP);

    if let Some(table) = &section.table {
        y = draw_table(canvas, table, colors, y) + TILE_GAP;
    }

    for note in &section.notes {
        let text = fit(canvas, &note.text, NOTE_SIZE, CONTENT);
        canvas.text(PlotPoint::new(PAD, y), &text, NOTE_SIZE, colors.of(note.tone));
        y += NOTE_HEIGHT;
    }

    y
}

fn draw_tile(canvas: &mut ImageCanvas, tile: &Tile, colors: CardColors, bounds: PlotRect) {
    canvas.fill(bounds, colors.panel, 0.0);
    let inner = bounds.width - 28.0;
    let label = fit(canvas, &tile.label, TILE_LABEL_SIZE, inner);
    canvas.text(PlotPoint::new(bounds.x + 14.0, bounds.y + 9.0), &label, TILE_LABEL_SIZE, colors.text_dim);
    let value = fit(canvas, &tile.value, TILE_VALUE_SIZE, inner);
    canvas.text(PlotPoint::new(bounds.x + 14.0, bounds.y + 34.0), &value, TILE_VALUE_SIZE, colors.of(tile.tone));
}

/// Draws `table` from `top`, returning where it ends.
fn draw_table(canvas: &mut ImageCanvas, table: &Table, colors: CardColors, top: f32) -> f32 {
    let total_weight: f32 = table.columns.iter().map(|column| column.weight).sum();
    let mut edges = Vec::with_capacity(table.columns.len());
    let mut x = PAD;
    for column in &table.columns {
        let width = CONTENT * column.weight / total_weight;
        edges.push((x, width, column.align));
        x += width;
    }

    let header_y = text_top(top, HEADER_HEIGHT, HEADER_SIZE);
    for ((x, width, align), column) in edges.iter().zip(&table.columns) {
        draw_cell(canvas, &column.header, HEADER_SIZE, colors.text_dim, (*x, *width, *align), header_y);
    }
    let mut y = top + HEADER_HEIGHT;
    canvas.polyline(&[PlotPoint::new(PAD, y), PlotPoint::new(WIDTH - PAD, y)], 1.0, colors.border);

    for (index, row) in table.rows.iter().enumerate() {
        if index % 2 == 1 {
            canvas.fill(PlotRect::new(PAD, y, CONTENT, ROW_HEIGHT), colors.stripe, 0.0);
        }
        let row_y = text_top(y, ROW_HEIGHT, ROW_SIZE);
        for (edge, cell) in edges.iter().zip(&row.cells) {
            draw_cell(canvas, &cell.text, ROW_SIZE, colors.of(cell.tone), *edge, row_y);
        }
        y += ROW_HEIGHT;
    }

    if table.more > 0 {
        let line = t!("ui-stats-card-more_rows", count = table.more).into_owned();
        canvas.text(PlotPoint::new(PAD + CELL_PAD, y + 4.0), &line, NOTE_SIZE, colors.text_dim);
        y += NOTE_HEIGHT;
    }

    y
}

fn draw_cell(canvas: &mut ImageCanvas, text: &str, size: f32, color: PlotColor, edge: (f32, f32, Align), y: f32) {
    let (x, width, align) = edge;
    let inner = width - 2.0 * CELL_PAD;
    let text = fit(canvas, text, size, inner);
    let x = match align {
        Align::Start => x + CELL_PAD,
        Align::End => x + width - CELL_PAD - canvas.measure(&text, size),
    };
    canvas.text(PlotPoint::new(x, y), &text, size, color);
}

/// Where text of `size` starts so that it sits centred in a band of `height` from `top`. Glyphs
/// are placed from the baseline, one `size` below the origin, and descenders reach about a fifth
/// of `size` below it.
fn text_top(top: f32, height: f32, size: f32) -> f32 {
    top + (height - size * 1.2) / 2.0
}

/// `text` cut short with `...` until it fits `width`.
fn fit(canvas: &mut ImageCanvas, text: &str, size: f32, width: f32) -> String {
    if canvas.measure(text, size) <= width {
        return text.to_owned();
    }

    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut = format!("{}...", chars.iter().collect::<String>().trim_end());
        if canvas.measure(&cut, size) <= width {
            return cut;
        }
    }

    String::new()
}
