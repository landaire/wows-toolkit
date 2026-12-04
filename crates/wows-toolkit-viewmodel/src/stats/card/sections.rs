//! What each section of the stats card shows, already translated and formatted: the in-app view
//! and the image export both draw from these.

use std::time::Duration;

use wows_toolkit_config::StatsCardSection;
use wowsunpack::game_params::types::Species;
use wt_translations::t;

use crate::formatting::separate_number;
use crate::stats::card::CardBattle;
use crate::stats::card::StatsCard;
use crate::stats::card::endings::CLOSE_FINAL_STRETCH;
use crate::stats::card::endings::CLOSE_SCORE_MARGIN;
use crate::stats::card::endings::Ending;
use crate::stats::card::endings::STOMP_LIMIT;
use crate::stats::card::groups::GroupRow;
use crate::stats::card::groups::class_name;
use crate::stats::card::players::PlayerRow;
use crate::stats::record::Record;

/// What a value means, which picks its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Dim,
    Win,
    Loss,
    Draw,
    Warn,
}

/// One figure with its label.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub label: String,
    pub value: String,
    pub tone: Tone,
    /// What the figure counts, for a tooltip.
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub header: String,
    pub align: Align,
    /// The column's share of the table's width, relative to the other columns.
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub columns: Vec<Column>,
    pub rows: Vec<TableRow>,
    /// Rows left out by the row limit.
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub text: String,
    pub tone: Tone,
}

/// One section, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionView {
    pub section: StatsCardSection,
    pub heading: String,
    pub tiles: Vec<Tile>,
    pub table: Option<Table>,
    pub notes: Vec<Note>,
}

/// The name a section is shown and toggled by.
pub fn section_heading(section: StatsCardSection) -> String {
    let key = match section {
        StatsCardSection::Overview => "ui-stats-card-section-overview",
        StatsCardSection::Endings => "ui-stats-card-section-endings",
        StatsCardSection::Lengths => "ui-stats-card-section-lengths",
        StatsCardSection::Players => "ui-stats-card-section-players",
        StatsCardSection::Trades => "ui-stats-card-section-trades",
        StatsCardSection::Ships => "ui-stats-card-section-ships",
        StatsCardSection::Tiers => "ui-stats-card-section-tiers",
        StatsCardSection::Classes => "ui-stats-card-section-classes",
        StatsCardSection::Nations => "ui-stats-card-section-nations",
        StatsCardSection::Maps => "ui-stats-card-section-maps",
        StatsCardSection::Opponents => "ui-stats-card-section-opponents",
        StatsCardSection::Battles => "ui-stats-card-section-battles",
    };

    t!(key).into_owned()
}

/// The line under the card's title: the days and the number of battles.
pub fn subtitle(card: &StatsCard) -> String {
    let battles = t!("ui-stats-card-battle_count", count = card.battles.len()).into_owned();
    match card.days {
        Some(days) => format!("{}  |  {battles}", days.label()),
        None => battles,
    }
}

/// `section` of `card`, its tables cut to `max_rows` when given. `None` when the section has
/// nothing to show, such as the opposing clans of battles that name none.
pub fn section_view(card: &StatsCard, section: StatsCardSection, max_rows: Option<usize>) -> Option<SectionView> {
    if section != StatsCardSection::Overview && card.battles.is_empty() {
        return None;
    }

    let mut view =
        SectionView { section, heading: section_heading(section), tiles: Vec::new(), table: None, notes: Vec::new() };
    match section {
        StatsCardSection::Overview => overview(card, &mut view),
        StatsCardSection::Endings => endings(card, &mut view),
        StatsCardSection::Lengths => lengths(card, &mut view)?,
        StatsCardSection::Players => players(card, &mut view)?,
        StatsCardSection::Trades => trades(card, &mut view)?,
        StatsCardSection::Ships => view.table = Some(group_table("ui-stats-card-column-ship", &card.ships, true)),
        // One tier, as every clan battle is, says nothing a breakdown could.
        StatsCardSection::Tiers if card.tiers.len() < 2 => return None,
        StatsCardSection::Tiers => view.table = Some(group_table("ui-stats-card-column-tier", &card.tiers, true)),
        StatsCardSection::Classes => {
            view.table = Some(group_table("ui-stats-card-column-class", &card.classes, true));
        }
        StatsCardSection::Nations => {
            view.table = Some(group_table("ui-stats-card-column-nation", &card.nations, true));
        }
        StatsCardSection::Maps => view.table = Some(group_table("ui-stats-card-column-map", &card.maps, true)),
        StatsCardSection::Opponents => opponents(card, &mut view)?,
        StatsCardSection::Battles => view.table = Some(battle_table(card)),
    }
    if let (Some(table), Some(limit)) = (view.table.as_mut(), max_rows)
        && table.rows.len() > limit
    {
        table.more = table.rows.len() - limit;
        table.rows.truncate(limit);
    }

    Some(view)
}

fn overview(card: &StatsCard, view: &mut SectionView) {
    let total = card.battles.len();
    let record = card.record;
    view.tiles.push(tile(t!("ui-stats-card-total_battles").into_owned(), separate(total as u64), Tone::Normal));
    for (key, count, tone) in [
        ("ui-stats-card-wins_label", record.wins, Tone::Win),
        ("ui-stats-card-losses_label", record.losses, Tone::Loss),
        ("ui-stats-card-draws_label", record.draws, Tone::Draw),
    ] {
        let value = t!("ui-stats-card-count_share", count = count, share = share(count, total)).into_owned();
        view.tiles.push(tile(t!(key).into_owned(), value, tone));
    }

    if let Some(averages) = card.averages {
        let whole = |value: f64| separate(value.round() as u64);
        view.tiles.push(tile(
            t!("ui-stats-card-avg_damage").into_owned(),
            optional_whole(averages.damage),
            Tone::Normal,
        ));
        view.tiles.push(tile(
            t!("ui-stats-card-avg_frags").into_owned(),
            averages.frags.map_or_else(|| "-".to_owned(), |frags| format!("{frags:.2}")),
            Tone::Normal,
        ));
        if let Some(base_xp) = averages.base_xp {
            view.tiles.push(tile(t!("ui-stats-card-avg_base_xp").into_owned(), whole(base_xp), Tone::Normal));
        }
        view.tiles.push(tile(
            t!("ui-stats-card-avg_spotting").into_owned(),
            optional_whole(averages.spotting_damage),
            Tone::Normal,
        ));
        if let Some(potential) = averages.potential_damage {
            view.tiles.push(tile(t!("ui-stats-card-avg_potential").into_owned(), whole(potential), Tone::Normal));
        }
        if let Some(survival) = averages.survival_rate {
            view.tiles.push(tile(
                t!("ui-stats-card-survival_rate").into_owned(),
                format!("{survival:.0}%"),
                Tone::Normal,
            ));
        }
    }

    if card.unreported > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_unreported", count = card.unreported).into_owned()));
    }
    let undecided = total - record.battles();
    if undecided > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_undecided", count = undecided).into_owned()));
    }
    let skipped = card.skipped;
    for (key, count) in [
        ("ui-stats-card-note_no_results", skipped.no_results),
        ("ui-stats-card-note_missing_build", skipped.missing_build),
        ("ui-stats-card-note_unreadable", skipped.unreadable),
    ] {
        if count > 0 {
            view.notes.push(Note { text: t!(key, count = count).into_owned(), tone: Tone::Warn });
        }
    }
    if card.merged > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_merged", count = card.merged).into_owned()));
    }
}

fn endings(card: &StatsCard, view: &mut SectionView) {
    let margins = card.margins;
    let stomp_minutes = STOMP_LIMIT.as_secs() / 60;
    let final_seconds = CLOSE_FINAL_STRETCH.as_secs();
    let close_hint = t!("ui-stats-card-close_hint", points = CLOSE_SCORE_MARGIN, seconds = final_seconds).into_owned();
    view.tiles = vec![
        Tile {
            label: t!("ui-stats-card-stomps").into_owned(),
            value: separate(margins.stomps as u64),
            tone: Tone::Win,
            hint: Some(t!("ui-stats-card-stomps_hint", minutes = stomp_minutes).into_owned()),
        },
        Tile {
            label: t!("ui-stats-card-close_wins").into_owned(),
            value: separate(margins.close_wins as u64),
            tone: Tone::Win,
            hint: Some(close_hint.clone()),
        },
        Tile {
            label: t!("ui-stats-card-close_losses").into_owned(),
            value: separate(margins.close_losses as u64),
            tone: Tone::Loss,
            hint: Some(close_hint),
        },
        Tile {
            label: t!("ui-stats-card-stomped").into_owned(),
            value: separate(margins.stomped as u64),
            tone: Tone::Loss,
            hint: Some(t!("ui-stats-card-stomped_hint", minutes = stomp_minutes).into_owned()),
        },
    ];

    let (wins, losses) = (card.record.wins, card.record.losses);
    let rows = Ending::ALL
        .into_iter()
        .filter(|ending| ending.is_common() || card.endings.wins(*ending) + card.endings.losses(*ending) > 0)
        .map(|ending| {
            let (won, lost) = (card.endings.wins(ending), card.endings.losses(ending));
            let tone = if ending == Ending::Unknown { Tone::Dim } else { Tone::Normal };
            TableRow {
                cells: vec![
                    Cell { text: ending_label(ending), tone },
                    Cell { text: separate(won as u64), tone: Tone::Win },
                    Cell { text: share(won, wins), tone: Tone::Dim },
                    Cell { text: separate(lost as u64), tone: Tone::Loss },
                    Cell { text: share(lost, losses), tone: Tone::Dim },
                ],
            }
        })
        .collect();
    view.table = Some(Table {
        columns: vec![
            column("ui-stats-card-column-ending", Align::Start, 3.0),
            column("ui-stats-card-column-wins", Align::End, 1.0),
            column("ui-stats-card-column-share_of_wins", Align::End, 1.3),
            column("ui-stats-card-column-losses", Align::End, 1.0),
            column("ui-stats-card-column-share_of_losses", Align::End, 1.3),
        ],
        rows,
        more: 0,
    });
}

fn lengths(card: &StatsCard, view: &mut SectionView) -> Option<()> {
    let lengths = card.lengths?;
    view.tiles = vec![
        tile(t!("ui-stats-card-length_min").into_owned(), clock(lengths.min), Tone::Normal),
        tile(t!("ui-stats-card-length_median").into_owned(), clock(lengths.median), Tone::Normal),
        Tile {
            label: t!("ui-stats-card-length_mode").into_owned(),
            value: t!("ui-stats-card-length_mode_value", minute = lengths.mode.minute, next = lengths.mode.minute + 1)
                .into_owned(),
            tone: Tone::Normal,
            hint: Some(t!("ui-stats-card-length_mode_hint", count = lengths.mode.battles).into_owned()),
        },
        tile(t!("ui-stats-card-length_max").into_owned(), clock(lengths.max), Tone::Normal),
    ];
    let unmeasured = card.battles.len() - lengths.measured;
    if unmeasured > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_unmeasured", count = unmeasured).into_owned()));
    }

    Some(())
}

fn players(card: &StatsCard, view: &mut SectionView) -> Option<()> {
    if card.players.is_empty() {
        return None;
    }

    let rows = card
        .players
        .iter()
        .map(|player| TableRow {
            cells: vec![
                text(player.name.clone()),
                text(separate(player.battles as u64)),
                text(separate(player.recorded as u64)),
                text(optional_whole(player.damage)),
                text(optional_whole(player.spotting_damage)),
                text(optional_whole(player.potential_damage)),
            ],
        })
        .collect();
    view.table = Some(Table {
        columns: vec![
            column("ui-stats-card-column-player", Align::Start, 2.6),
            column("ui-stats-card-column-battles", Align::End, 1.0),
            column("ui-stats-card-column-recorded", Align::End, 1.1),
            column("ui-stats-card-column-avg_damage", Align::End, 1.5),
            column("ui-stats-card-column-avg_spotting", Align::End, 1.5),
            column("ui-stats-card-column-avg_potential", Align::End, 1.7),
        ],
        rows,
        more: 0,
    });
    view.notes.push(dim(t!("ui-stats-card-note_players").into_owned()));
    view.notes.push(dim(t!("ui-stats-card-note_not_reported").into_owned()));

    Some(())
}

fn trades(card: &StatsCard, view: &mut SectionView) -> Option<()> {
    if card.players.is_empty() {
        return None;
    }

    let rows = card
        .players
        .iter()
        .map(|player| TableRow {
            cells: vec![
                text(player.name.clone()),
                text(optional_ratio(player.hp_dealt)),
                text(optional_ratio(player.hp_received)),
                text(player.enemies_damaged.map_or_else(|| "-".to_owned(), |count| format!("{count:.1}"))),
                text(class_split(player)),
            ],
        })
        .collect();
    view.table = Some(Table {
        columns: vec![
            column("ui-stats-card-column-player", Align::Start, 2.6),
            column("ui-stats-card-column-hp_dealt", Align::End, 1.3),
            column("ui-stats-card-column-hp_received", Align::End, 1.3),
            column("ui-stats-card-column-enemies_damaged", Align::End, 1.3),
            column("ui-stats-card-column-target_classes", Align::Start, 3.0),
        ],
        rows,
        more: 0,
    });
    view.notes.push(dim(t!("ui-stats-card-note_trades").into_owned()));

    let appearances: usize = card.players.iter().map(|player| player.battles).sum();
    let untargeted = appearances - card.players.iter().map(|player| player.targeted_battles).sum::<usize>();
    if untargeted > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_no_targets", count = untargeted, total = appearances).into_owned()));
    }

    Some(())
}

fn opponents(card: &StatsCard, view: &mut SectionView) -> Option<()> {
    if card.opponents.is_empty() {
        return None;
    }

    view.table = Some(group_table("ui-stats-card-column-clan", &card.opponents, false));
    if card.unnamed_opponents > 0 {
        view.notes.push(dim(t!("ui-stats-card-note_unnamed_opponents", count = card.unnamed_opponents).into_owned()));
    }

    Some(())
}

fn battle_table(card: &StatsCard) -> Table {
    let names_opponents = card.names_opponents();
    let mut columns = vec![
        column("ui-stats-card-column-result", Align::Start, 0.8),
        column("ui-stats-card-column-map", Align::Start, 2.1),
        column("ui-stats-card-column-ship", Align::Start, 1.9),
    ];
    if names_opponents {
        columns.push(column("ui-stats-card-column-clan", Align::Start, 1.2));
    }
    columns.extend([
        column("ui-stats-card-column-length", Align::End, 1.0),
        column("ui-stats-card-column-ending", Align::Start, 2.9),
        column("ui-stats-card-column-damage", Align::End, 1.3),
        column("ui-stats-card-column-hp_dealt", Align::End, 1.0),
    ]);

    let rows = card
        .battles
        .iter()
        .map(|battle| {
            let mut cells =
                vec![result_cell(battle), text(battle.map.clone()), dim_cell(battle.game.ship_name.clone())];
            if names_opponents {
                cells.push(text(battle.opponent.as_ref().map_or_else(String::new, ToString::to_string)));
            }
            let hp_dealt = battle.recorder().and_then(|player| {
                let health = player.figures.max_health.filter(|health| *health > 0)?;
                Some(player.figures.damage? as f64 / health as f64)
            });
            cells.extend([
                dim_cell(battle.duration.map_or_else(|| "-".to_owned(), clock)),
                dim_cell(ending_label(battle.ending)),
                text(battle.reported().map_or_else(|| "-".to_owned(), |game| separate(game.damage))),
                text(optional_ratio(hp_dealt)),
            ]);
            TableRow { cells }
        })
        .collect();

    Table { columns, rows, more: 0 }
}

fn group_table(first_column: &str, groups: &[GroupRow], with_damage: bool) -> Table {
    let mut columns = vec![
        column(first_column, Align::Start, 3.0),
        column("ui-stats-card-column-battles", Align::End, 1.0),
        column("ui-stats-card-column-wins", Align::End, 0.9),
        column("ui-stats-card-column-losses", Align::End, 0.9),
        column("ui-stats-card-column-win_rate", Align::End, 1.1),
    ];
    if with_damage {
        columns.push(column("ui-stats-card-column-avg_damage", Align::End, 1.4));
    }

    let rows = groups
        .iter()
        .map(|group| {
            let mut cells = vec![
                text(group.label.clone()),
                text(separate(group.battles as u64)),
                Cell { text: separate(group.record.wins as u64), tone: Tone::Win },
                Cell { text: separate(group.record.losses as u64), tone: Tone::Loss },
                text(win_rate(group.record)),
            ];
            if with_damage {
                cells.push(text(optional_whole(group.damage)));
            }
            TableRow { cells }
        })
        .collect();

    Table { columns, rows, more: 0 }
}

pub fn ending_label(ending: Ending) -> String {
    let key = match ending {
        Ending::Elimination => "ui-stats-card-ending-elimination",
        Ending::PointsLimit => "ui-stats-card-ending-points_limit",
        Ending::Timeout => "ui-stats-card-ending-timeout",
        Ending::PointsDepleted => "ui-stats-card-ending-points_depleted",
        Ending::BaseCaptured => "ui-stats-card-ending-base_captured",
        Ending::Other => "ui-stats-card-ending-other",
        Ending::Unknown => "ui-stats-card-ending-unknown",
    };

    t!(key).into_owned()
}

fn result_cell(battle: &CardBattle) -> Cell {
    let game = &battle.game;
    let (key, tone) = if game.is_win {
        ("ui-stats-card-result_win", Tone::Win)
    } else if game.is_loss {
        ("ui-stats-card-result_loss", Tone::Loss)
    } else if game.is_draw {
        ("ui-stats-card-result_draw", Tone::Draw)
    } else {
        ("ui-stats-card-result_unknown", Tone::Dim)
    };

    Cell { text: t!(key).into_owned(), tone }
}

/// `Battleship 45%, Cruiser 30%`: each enemy class's share of the damage dealt to enemy ships.
fn class_split(player: &PlayerRow) -> String {
    let total: u64 = player.damage_by_class.iter().map(|(_, damage)| damage).sum();
    if total == 0 {
        return "-".to_owned();
    }

    player
        .damage_by_class
        .iter()
        .map(|(class, damage)| format!("{} {:.0}%", class_short(*class), *damage as f64 / total as f64 * 100.0))
        .collect::<Vec<_>>()
        .join(", ")
}

fn class_short(species: Species) -> String {
    let key = match species {
        Species::AirCarrier => "ui-stats-card-class_short-carrier",
        Species::Battleship => "ui-stats-card-class_short-battleship",
        Species::Cruiser => "ui-stats-card-class_short-cruiser",
        Species::Destroyer => "ui-stats-card-class_short-destroyer",
        Species::Submarine => "ui-stats-card-class_short-submarine",
        other => return class_name(other),
    };

    t!(key).into_owned()
}

fn column(key: &str, align: Align, weight: f32) -> Column {
    Column { header: t!(key).into_owned(), align, weight }
}

fn tile(label: String, value: String, tone: Tone) -> Tile {
    Tile { label, value, tone, hint: None }
}

fn text(text: String) -> Cell {
    Cell { text, tone: Tone::Normal }
}

fn dim_cell(text: String) -> Cell {
    Cell { text, tone: Tone::Dim }
}

fn dim(text: String) -> Note {
    Note { text, tone: Tone::Dim }
}

fn separate(value: u64) -> String {
    separate_number(value, Some(wt_translations::locale()))
}

fn optional_whole(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| separate(value.round() as u64))
}

/// `1.84x`, the number of own hit points a figure amounts to.
fn optional_ratio(value: Option<f64>) -> String {
    value.map_or_else(
        || "-".to_owned(),
        |ratio| t!("ui-stats-card-hp_ratio", ratio = format!("{ratio:.2}")).into_owned(),
    )
}

/// `count` as a percentage of `total`. `-` when there is nothing to take a share of.
fn share(count: usize, total: usize) -> String {
    if total == 0 {
        return "-".to_owned();
    }

    format!("{:.1}%", count as f64 / total as f64 * 100.0)
}

fn win_rate(record: Record) -> String {
    record.win_rate().map_or_else(|| "-".to_owned(), |rate| format!("{rate:.1}%"))
}

/// `17:05`, minutes and seconds.
fn clock(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
