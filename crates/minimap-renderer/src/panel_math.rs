//! Pure layout math for the stats panel and team roster, shared by the
//! egui and pixmap render backends so the two stay in lockstep and the
//! arithmetic is unit-tested in one place.

/// Fractions of a horizontal meter for the silhouette HP overlay.
///
/// `colored` is the current-HP portion (drawn in the HP color). `healable_bright`
/// is the HP the active/next heal charge will restore, drawn immediately after
/// it; `healable_dim` is the remaining regenerable pool beyond that charge,
/// drawn darker. The remainder (unhealable lost HP) is left transparent. All
/// values are clamped to `[0, 1]` and the returned fractions never sum past 1.0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SilhouetteRegions {
    pub colored: f32,
    pub healable_bright: f32,
    pub healable_dim: f32,
}

pub fn silhouette_regions(
    hp_current: f32,
    hp_healable: f32,
    hp_healable_per_charge: f32,
    hp_max: f32,
) -> SilhouetteRegions {
    if hp_max <= 0.0 {
        return SilhouetteRegions { colored: 0.0, healable_bright: 0.0, healable_dim: 0.0 };
    }
    let colored = (hp_current / hp_max).clamp(0.0, 1.0);
    let lost = (1.0 - colored).max(0.0);
    let total = (hp_healable / hp_max).clamp(0.0, lost);
    let bright = (hp_healable_per_charge / hp_max).clamp(0.0, total);
    let dim = (total - bright).max(0.0);
    SilhouetteRegions { colored, healable_bright: bright, healable_dim: dim }
}

/// Total current HP over total possible HP for one roster side.
///
/// Numerator sums current HP (floored at 0 so dead/negative rows do not add
/// back); denominator sums max HP including dead ships, so the bar drains as
/// the team dies. Returns `None` when no max HP is known (avoids div-by-zero).
pub fn team_hp_fraction(rows: impl IntoIterator<Item = (f32, f32)>) -> Option<f32> {
    let mut total_current = 0.0f32;
    let mut total_max = 0.0f32;
    for (current, max) in rows {
        total_current += current.max(0.0);
        total_max += max.max(0.0);
    }
    if total_max <= 0.0 {
        return None;
    }
    Some((total_current / total_max).clamp(0.0, 1.0))
}

/// A roster side's HP bar at `clock`: where it is filled to and where the
/// chunk of HP just lost ends, over the side's whole max HP. `None` when no
/// max HP is known.
pub fn team_health_shown(
    rows: &[crate::draw_command::RosterRow],
    clock: Option<crate::transition::AnimationClock>,
) -> Option<(f32, f32)> {
    let shown: Vec<(f32, f32, f32)> = rows
        .iter()
        .filter_map(|row| Some((row.shown_health(clock)?, row.hp?.max)))
        .map(|((fill, chunk), max)| (fill * max, chunk * max, max))
        .collect();
    let fill = team_hp_fraction(shown.iter().map(|(fill, _, max)| (*fill, *max)))?;
    let chunk = team_hp_fraction(shown.iter().map(|(_, chunk, max)| (*chunk, *max)))?;

    Some((fill, chunk))
}

/// Scale an RGB color toward black by `factor` in `[0, 1]` (1.0 = unchanged).
pub fn darken(color: [u8; 3], factor: f32) -> [u8; 3] {
    let f = factor.clamp(0.0, 1.0);
    [(color[0] as f32 * f) as u8, (color[1] as f32 * f) as u8, (color[2] as f32 * f) as u8]
}

/// `text` cut short with `ellipsis` so that `measure` puts it at no more than
/// `max_width`, or `text` itself when it already fits.
///
/// `measure` is the width of a string in the font the text is drawn in, so a
/// name drawn in a fallback font is cut where that font runs out of room.
/// Binary search over the character boundaries keeps it to a logarithmic
/// number of measurements.
pub fn ellipsize<'a>(
    text: &'a str,
    max_width: f32,
    ellipsis: &str,
    mut measure: impl FnMut(&str) -> f32,
) -> std::borrow::Cow<'a, str> {
    if measure(text) <= max_width {
        return std::borrow::Cow::Borrowed(text);
    }
    let room = max_width - measure(ellipsis);
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    // The longest prefix (ending before `ends[fit]`) that leaves room for the ellipsis.
    let (mut fit, mut over) = (0, ends.len());
    while over - fit > 1 {
        let mid = (fit + over) / 2;
        if measure(&text[..ends[mid]]) <= room {
            fit = mid;
        } else {
            over = mid;
        }
    }

    std::borrow::Cow::Owned(format!("{}{ellipsis}", text[..ends[fit]].trim_end()))
}

/// Where everything in a team roster panel goes, in canvas pixels from the
/// panel's top-left corner. Both backends draw from these numbers rather than
/// their own, so the two panels cannot drift apart.
///
/// A panel is a header with the team's HP, then one row per player, alive
/// rows first. Alive rows are three lines (ship, player and consumables, HP
/// bar); dead rows are one. A team too large for that falls back to
/// [`Density::Dense`] rows and then to [`Density::Minimal`] ones rather than
/// leaving anyone out.
pub mod roster {
    /// A rectangle in panel pixels.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Area {
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub h: f32,
    }

    impl Area {
        pub fn right(self) -> f32 {
            self.x + self.w
        }

        pub fn bottom(self) -> f32 {
            self.y + self.h
        }

        /// Where text `text_height` tall starts so it sits in the middle.
        pub fn text_top(self, text_height: f32) -> f32 {
            self.y + (self.h - text_height) * 0.5
        }

        /// This area in a panel at `(x, y)` grown by `scale`.
        pub fn placed(self, x: f32, y: f32, scale: f32) -> Area {
            Area { x: x + self.x * scale, y: y + self.y * scale, w: self.w * scale, h: self.h * scale }
        }
    }

    /// Inset of everything from the panel's left and right edges.
    pub const PAD_X: f32 = 6.0;
    pub const HEADER_HEIGHT: f32 = 36.0;
    pub const FULL_ROW_HEIGHT: f32 = 56.0;
    pub const DENSE_ROW_HEIGHT: f32 = 36.0;
    pub const DEAD_ROW_HEIGHT: f32 = 24.0;
    /// The accent stripe down the left of the recorder's and division mates' rows.
    pub const STRIPE_WIDTH: f32 = 3.0;
    pub const SPOTTED_DOT_RADIUS: f32 = 3.0;
    pub const CONSUMABLE_SLOTS: usize = 6;
    pub const CONSUMABLE_GAP: f32 = 2.0;
    /// Room kept right of an HP bar for its figure.
    pub const HP_TEXT_WIDTH: f32 = 44.0;
    /// Room a disclosure chevron takes at the right of a row's first line.
    pub const CHEVRON_WIDTH: f32 = 10.0;
    /// Gap between neighbouring things on a line.
    pub const GAP: f32 = 4.0;
    /// Narrowest a player name is squeezed to before badges give way to it.
    pub const MIN_NAME_WIDTH: f32 = 40.0;

    pub const HEADER_TEXT_SIZE: f32 = 13.0;
    pub const SHIP_NAME_SIZE: f32 = 13.0;
    pub const PLAYER_NAME_SIZE: f32 = 11.0;
    pub const STAT_SIZE: f32 = 12.0;
    pub const HP_TEXT_SIZE: f32 = 10.0;
    /// Charge counts, timers and badge labels.
    pub const SMALL_TEXT_SIZE: f32 = 9.0;

    const LINE_HEIGHT: f32 = 16.0;
    const HP_BAR_HEIGHT: f32 = 8.0;
    const DENSE_SLOT: f32 = 14.0;

    /// How much room each alive row gets.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Density {
        /// Three lines per alive row: ship, player with badges and
        /// consumables, HP bar.
        Full,
        /// Two lines per alive row: ship and player, then HP bar and
        /// consumables. Badges are left off.
        Dense,
        /// Every row shares the height left evenly, one line each, with a
        /// thin HP bar under alive rows. For teams no other density fits.
        Minimal,
    }

    /// The header's two parts.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Header {
        /// Team label and alive count on the left, team HP on the right.
        pub text: Area,
        pub bar: Area,
    }

    pub fn header(width: f32) -> Header {
        Header {
            text: Area { x: PAD_X, y: 4.0, w: width - 2.0 * PAD_X, h: LINE_HEIGHT },
            bar: Area { x: PAD_X, y: 24.0, w: width - 2.0 * PAD_X, h: 6.0 },
        }
    }

    /// Where one row's parts go.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct RowLayout {
        /// The whole row, the panel's full width.
        pub area: Area,
        pub stripe: Area,
        pub class_icon: Area,
        /// The first line from the ship name to the right inset: the ship
        /// name on the left, damage and kills on the right. Without a
        /// `detail` line the player name follows the ship name here.
        pub title: Area,
        /// The second line of a full row, up to the consumables: player name,
        /// then badges.
        pub detail: Option<Area>,
        /// The consumable strip, [`CONSUMABLE_SLOTS`] square slots its height.
        pub consumables: Option<Area>,
        pub hp_bar: Option<Area>,
        /// Where the HP figure goes, right-aligned.
        pub hp_text: Option<Area>,
    }

    impl RowLayout {
        /// Consumable slot `index`, when the row has a strip and the slot is in it.
        ///
        /// The gap is read off the strip rather than [`CONSUMABLE_GAP`], so a
        /// row placed at any scale keeps its slots in step with its strip.
        pub fn consumable_slot(&self, index: usize) -> Option<Area> {
            let strip = self.consumables?;
            let slots = CONSUMABLE_SLOTS as f32;
            let gap = (strip.w - slots * strip.h) / (slots - 1.0);
            (index < CONSUMABLE_SLOTS).then_some(Area {
                x: strip.x + index as f32 * (strip.h + gap),
                y: strip.y,
                w: strip.h,
                h: strip.h,
            })
        }
    }

    /// The rows of a panel `width` by `height`, one per entry of `is_dead`,
    /// in that order, at the densest [`Density`] that fits them all.
    pub fn rows(width: f32, height: f32, is_dead: &[bool]) -> (Density, Vec<RowLayout>) {
        let room = height - HEADER_HEIGHT;
        let dead = is_dead.iter().filter(|dead| **dead).count() as f32;
        let alive = is_dead.len() as f32 - dead;
        let needs = |alive_height: f32| alive * alive_height + dead * DEAD_ROW_HEIGHT;
        let (density, alive_height, dead_height) = if needs(FULL_ROW_HEIGHT) <= room {
            (Density::Full, FULL_ROW_HEIGHT, DEAD_ROW_HEIGHT)
        } else if needs(DENSE_ROW_HEIGHT) <= room {
            (Density::Dense, DENSE_ROW_HEIGHT, DEAD_ROW_HEIGHT)
        } else {
            let pitch = room / is_dead.len() as f32;
            (Density::Minimal, pitch, pitch)
        };

        let mut top = HEADER_HEIGHT;
        let rows = is_dead
            .iter()
            .map(|&dead| {
                let height = if dead { dead_height } else { alive_height };
                let row = row(width, top, height, density, dead);
                top += height;
                row
            })
            .collect();

        (density, rows)
    }

    /// One row's parts at `top`, `height` tall, in a panel `width` wide laid
    /// out at `density`.
    pub fn row(width: f32, top: f32, height: f32, density: Density, dead: bool) -> RowLayout {
        let right = width - PAD_X;
        let line = |y: f32, h: f32| {
            let class_icon = Area { x: PAD_X, y, w: h, h };
            let title_x = class_icon.right() + GAP;
            (class_icon, Area { x: title_x, y, w: right - title_x, h })
        };
        let strip = |y: f32, slot: f32| {
            let w = CONSUMABLE_SLOTS as f32 * slot + (CONSUMABLE_SLOTS - 1) as f32 * CONSUMABLE_GAP;
            Area { x: right - w, y, w, h: slot }
        };
        let area = Area { x: 0.0, y: top, w: width, h: height };
        let stripe = Area { x: 0.0, y: top + 1.0, w: STRIPE_WIDTH, h: (height - 2.0).max(0.0) };
        let single = |class_icon: Area, title: Area| RowLayout {
            area,
            stripe,
            class_icon,
            title,
            detail: None,
            consumables: None,
            hp_bar: None,
            hp_text: None,
        };

        match (density, dead) {
            (Density::Minimal, _) => {
                let line_height = LINE_HEIGHT.min(height - 2.0).max(1.0);
                let bar_room = if dead { 0.0 } else { 3.0 };
                let (class_icon, title) = line(top + (height - bar_room - line_height) * 0.5, line_height);
                let hp_bar = (!dead).then_some(Area { x: title.x, y: top + height - 3.0, w: title.w, h: 2.0 });
                RowLayout { hp_bar, ..single(class_icon, title) }
            }
            (_, true) => {
                let (class_icon, title) = line(top + (height - LINE_HEIGHT) * 0.5, LINE_HEIGHT);
                single(class_icon, title)
            }
            (Density::Full, false) => {
                let (class_icon, title) = line(top + 4.0, LINE_HEIGHT);
                let consumables = strip(top + 22.0, LINE_HEIGHT);
                let detail = Area { x: PAD_X, y: top + 22.0, w: consumables.x - GAP - PAD_X, h: LINE_HEIGHT };
                let hp_text = Area { x: right - HP_TEXT_WIDTH, y: top + 40.0, w: HP_TEXT_WIDTH, h: 12.0 };
                let hp_bar = Area { x: PAD_X, y: top + 42.0, w: hp_text.x - GAP - PAD_X, h: HP_BAR_HEIGHT };
                RowLayout {
                    detail: Some(detail),
                    consumables: Some(consumables),
                    hp_bar: Some(hp_bar),
                    hp_text: Some(hp_text),
                    ..single(class_icon, title)
                }
            }
            (Density::Dense, false) => {
                let (class_icon, title) = line(top + 3.0, LINE_HEIGHT);
                let consumables = strip(top + 21.0, DENSE_SLOT);
                let hp_text =
                    Area { x: consumables.x - GAP - HP_TEXT_WIDTH, y: top + 21.0, w: HP_TEXT_WIDTH, h: DENSE_SLOT };
                let hp_bar = Area {
                    x: PAD_X,
                    y: top + 21.0 + (DENSE_SLOT - HP_BAR_HEIGHT) * 0.5,
                    w: hp_text.x - GAP - PAD_X,
                    h: HP_BAR_HEIGHT,
                };
                RowLayout {
                    consumables: Some(consumables),
                    hp_bar: Some(hp_bar),
                    hp_text: Some(hp_text),
                    ..single(class_icon, title)
                }
            }
        }
    }

    /// Where a row is drawn at `clock`, unplaced, laid out as `dead` says:
    /// where `place` has it while it slides, else at `layout`, which
    /// [`rows`] gave it.
    pub fn moving_row(
        width: f32,
        density: Density,
        layout: RowLayout,
        place: Option<&crate::transition::Track<crate::transition::RowPlace>>,
        dead: bool,
        clock: Option<crate::transition::AnimationClock>,
    ) -> RowLayout {
        match place {
            Some(place) => {
                let shown = place.shown(clock, crate::transition::SETTLE);
                row(width, shown.top, shown.height, density, dead)
            }
            None => row(width, layout.area.y, layout.area.h, density, dead),
        }
    }

    /// Whether an alive row is still sliding at `clock`. Such rows are drawn
    /// last, over an opaque [`BACKGROUND_RGB`], so a row they pass is hidden
    /// under them rather than showing through.
    pub fn slides_over(
        dead: bool,
        place: Option<&crate::transition::Track<crate::transition::RowPlace>>,
        clock: Option<crate::transition::AnimationClock>,
    ) -> bool {
        // Below this many panel pixels from its place a row counts as settled.
        const SETTLED: f32 = 0.01;

        let Some(place) = place.filter(|_| !dead) else {
            return false;
        };
        let (shown, latest) = (place.shown(clock, crate::transition::SETTLE), place.latest());

        (shown.top - latest.top).abs() > SETTLED || (shown.height - latest.height).abs() > SETTLED
    }

    /// Most of a shared first line a long ship name keeps from a long player name.
    pub const SHIP_SHARE: f32 = 0.6;

    /// How wide the ship name and the player name sharing a line may each
    /// be, given their natural widths and the line's room.
    ///
    /// The player name gives way first, but the ship name keeps no more than
    /// [`SHIP_SHARE`] of the line when both are long.
    pub fn split_title(room: f32, ship: f32, player: f32) -> (f32, f32) {
        if ship + GAP + player <= room {
            return (ship, player);
        }
        let ship_room = ship.min((room * SHIP_SHARE).max(room - GAP - player));

        (ship_room, (room - ship_room - GAP).max(0.0))
    }

    /// Every part of `row` moved to a panel at `(x, y)` and grown by `scale`.
    pub fn row_placed(row: RowLayout, x: f32, y: f32, scale: f32) -> RowLayout {
        let place = |area: Area| area.placed(x, y, scale);
        RowLayout {
            area: place(row.area),
            stripe: place(row.stripe),
            class_icon: place(row.class_icon),
            title: place(row.title),
            detail: row.detail.map(place),
            consumables: row.consumables.map(place),
            hp_bar: row.hp_bar.map(place),
            hp_text: row.hp_text.map(place),
        }
    }

    /// How many of `badges` (natural widths, in order) go on a detail line
    /// `room` wide beside a player name, and how wide the name may then be.
    ///
    /// Badges sit after the name; a badge that would squeeze the name below
    /// [`MIN_NAME_WIDTH`] is left off, with those after it.
    pub fn fit_badges(room: f32, badges: &[f32]) -> (usize, f32) {
        let mut used = 0.0;
        let mut count = 0;
        for width in badges {
            if room - (used + GAP + width) < MIN_NAME_WIDTH {
                break;
            }
            used += GAP + width;
            count += 1;
        }

        (count, room - used)
    }

    /// Side of a support badge's icon, and height of a sonar badge's pill.
    pub const BADGE_SIZE: f32 = 12.0;
    /// Gap between a support badge's icon and its countdown.
    pub const BADGE_LABEL_GAP: f32 = 2.0;
    /// Inset of a sonar badge's label from the ends of its pill.
    pub const BADGE_PAD_X: f32 = 3.0;

    /// Width of a support badge whose countdown is `label` wide (0 for none).
    pub fn support_badge_width(label: f32) -> f32 {
        if label > 0.0 { BADGE_SIZE + BADGE_LABEL_GAP + label } else { BADGE_SIZE }
    }

    /// Width of a sonar badge whose label is `label` wide.
    pub fn ping_badge_width(label: f32) -> f32 {
        label + 2.0 * BADGE_PAD_X
    }

    /// Smallest size a consumable slot's label shrinks to before a shorter
    /// form of it is tried.
    pub const MIN_SLOT_LABEL_SIZE: f32 = 7.0;
    const SLOT_LABEL_SIZE_STEP: f32 = 0.5;

    /// A running consumable's time left as a slot label: seconds under 100,
    /// whole minutes from there, so it stays short enough for a slot.
    pub fn timer_label(secs: f32) -> String {
        let secs = secs.max(0.0).round();
        if secs < 100.0 { format!("{secs:.0}s") } else { format!("{:.0}m", (secs / 60.0).floor()) }
    }

    /// What a consumable's slot can say, longest first: its time left while
    /// it runs (not on a dead ship), otherwise its charges left out of its
    /// total and then left alone. Nothing for a consumable without a cap.
    pub fn slot_label_forms(consumable: &crate::draw_command::RosterConsumable, dead: bool) -> Vec<String> {
        use crate::draw_command::ChargeCount;

        if let Some(secs) = consumable.active_remaining_secs
            && !dead
        {
            return vec![timer_label(secs)];
        }
        match (consumable.total_charges.remaining(consumable.charges_used), consumable.total_charges) {
            (ChargeCount::Finite(left), ChargeCount::Finite(total)) => {
                vec![format!("{left}/{total}"), left.to_string()]
            }
            _ => Vec::new(),
        }
    }

    /// Which of `forms` a slot `slot_width` wide shows, and at what size:
    /// the first form that `measure` (width of a text at a size, in the font
    /// it is drawn in) fits at [`SMALL_TEXT_SIZE`] or smaller, down to
    /// [`MIN_SLOT_LABEL_SIZE`]. `None` when no form fits, so nothing is drawn
    /// past the slot.
    pub fn fit_slot_label(
        forms: &[String],
        slot_width: f32,
        mut measure: impl FnMut(&str, f32) -> f32,
    ) -> Option<(usize, f32)> {
        forms.iter().enumerate().find_map(|(index, form)| {
            let mut size = SMALL_TEXT_SIZE;
            while size >= MIN_SLOT_LABEL_SIZE {
                if measure(form, size) <= slot_width {
                    return Some((index, size));
                }
                size -= SLOT_LABEL_SIZE_STEP;
            }
            None
        })
    }

    pub const BACKGROUND_RGB: [u8; 3] = [20, 24, 32];
    pub const BACKGROUND_ALPHA: f32 = 0.78;
    pub const SHIP_NAME_RGB: [u8; 3] = [235, 235, 235];
    pub const PLAYER_NAME_RGB: [u8; 3] = [160, 168, 180];
    pub const STATS_RGB: [u8; 3] = [230, 230, 230];
    pub const DEAD_TEXT_RGB: [u8; 3] = [140, 140, 140];
    pub const DEAD_MUTED_RGB: [u8; 3] = [110, 110, 110];
    pub const DEAD_ICON_RGB: [u8; 3] = [150, 150, 150];
    pub const SPOTTED_RGB: [u8; 3] = [255, 220, 80];
    pub const BADGE_LABEL_RGB: [u8; 3] = [220, 220, 220];
    pub const HP_TRACK_RGB: [u8; 3] = [40, 40, 40];
    /// Opacity of the accent tint over the recorder's and division mates' rows.
    pub const SELF_TINT_ALPHA: f32 = 0.10;
    /// Opacity of the white wash over the row under the pointer.
    pub const HOVER_ALPHA: f32 = 0.07;
    /// Opacity of the white wash over the row whose details are open.
    pub const EXPANDED_ALPHA: f32 = 0.12;
    /// Opacity of the line between rows.
    pub const SEPARATOR_ALPHA: f32 = 0.05;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silhouette_full_hp_is_all_colored() {
        let r = silhouette_regions(100.0, 0.0, 0.0, 100.0);
        assert_eq!(r, SilhouetteRegions { colored: 1.0, healable_bright: 0.0, healable_dim: 0.0 });
    }

    #[test]
    fn silhouette_healable_clamped_to_lost_portion() {
        let r = silhouette_regions(40.0, 80.0, 30.0, 100.0);
        assert_eq!(r.colored, 0.4);
        assert!((r.healable_bright - 0.3).abs() < 1e-6);
        assert!((r.healable_dim - 0.3).abs() < 1e-6);
    }

    #[test]
    fn silhouette_bright_capped_at_total() {
        let r = silhouette_regions(50.0, 20.0, 50.0, 100.0);
        assert_eq!(r.colored, 0.5);
        assert_eq!(r.healable_bright, 0.2);
        assert_eq!(r.healable_dim, 0.0);
    }

    #[test]
    fn silhouette_partial_healable() {
        let r = silhouette_regions(50.0, 20.0, 8.0, 100.0);
        assert_eq!(r.colored, 0.5);
        assert!((r.healable_bright - 0.08).abs() < 1e-6);
        assert!((r.healable_dim - 0.12).abs() < 1e-6);
    }

    #[test]
    fn silhouette_zero_max_is_empty() {
        let r = silhouette_regions(0.0, 0.0, 0.0, 0.0);
        assert_eq!(r, SilhouetteRegions { colored: 0.0, healable_bright: 0.0, healable_dim: 0.0 });
    }

    #[test]
    fn team_fraction_sums_and_drains_with_dead() {
        let f = team_hp_fraction([(100.0, 100.0), (0.0, 100.0)]);
        assert_eq!(f, Some(0.5));
    }

    #[test]
    fn team_fraction_negative_current_floored() {
        let f = team_hp_fraction([(-50.0, 100.0)]);
        assert_eq!(f, Some(0.0));
    }

    #[test]
    fn team_fraction_no_max_is_none() {
        assert_eq!(team_hp_fraction([(0.0, 0.0)]), None);
        assert_eq!(team_hp_fraction(std::iter::empty()), None);
    }

    #[test]
    fn darken_halves_channels() {
        assert_eq!(darken([200, 100, 50], 0.5), [100, 50, 25]);
        assert_eq!(darken([80, 200, 120], 1.0), [80, 200, 120]);
    }

    /// A name that does not fit is cut so that it, ellipsis included, does,
    /// and is cut no shorter than it has to be.
    #[test]
    fn ellipsize_cuts_to_the_widest_prefix_that_fits() {
        // Every character 7 wide, the ellipsis 5.
        let measure = |text: &str| text.chars().map(|c| if c == '\u{2026}' { 5.0 } else { 7.0 }).sum::<f32>();
        let name = "A_Very_Long_Player_Name";

        let cut = ellipsize(name, 60.0, "\u{2026}", measure);

        assert_eq!(cut, "A_Very_\u{2026}");
        assert!(measure(&cut) <= 60.0, "the cut name fits");
        assert!(measure("A_Very_L\u{2026}") > 60.0, "one more character would not");
        assert_eq!(ellipsize("Short", 60.0, "\u{2026}", measure), "Short", "a name that fits is left whole");
    }

    /// Twelve alive ships, the most a random battle team has, get the full
    /// rows, and every row is inside the panel without overlapping the next.
    #[test]
    fn twelve_alive_rows_fit_a_roster_panel_at_full_density() {
        let (density, rows) = roster::rows(280.0, 768.0, &[false; 12]);

        assert_eq!(density, roster::Density::Full);
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0].area.y, roster::HEADER_HEIGHT);
        assert!(rows.windows(2).all(|pair| pair[0].area.bottom() <= pair[1].area.y));
        assert!(rows[11].area.bottom() <= 768.0);
    }

    /// A team too big for full rows gets denser ones rather than losing
    /// players off the bottom of the panel.
    #[test]
    fn a_team_too_big_for_full_rows_gets_denser_ones_but_keeps_everyone() {
        for (count, expected) in [(16, roster::Density::Dense), (30, roster::Density::Minimal)] {
            let (density, rows) = roster::rows(280.0, 768.0, &vec![false; count]);

            assert_eq!(density, expected, "{count} ships");
            assert_eq!(rows.len(), count, "nobody is left out");
            assert!(rows.last().is_some_and(|row| row.area.bottom() <= 768.0 + 1e-3), "{count} ships");
        }
    }

    /// Within a full row, nothing spills into its neighbour.
    #[test]
    fn a_full_rows_parts_stay_apart() {
        let (_, rows) = roster::rows(280.0, 768.0, &[false]);
        let row = rows[0];
        let (detail, strip, bar, hp_text) =
            (row.detail.unwrap(), row.consumables.unwrap(), row.hp_bar.unwrap(), row.hp_text.unwrap());

        assert!(detail.right() < strip.x, "the player name stops before the consumables");
        assert!(bar.right() < hp_text.x, "the HP bar stops before its figure");
        assert!(row.consumable_slot(5).unwrap().right() <= 280.0 - roster::PAD_X);
        assert!(row.title.bottom() <= detail.y && detail.bottom() <= bar.y && bar.bottom() <= row.area.bottom());
    }

    #[test]
    fn a_shared_title_line_gives_the_player_name_way_first() {
        assert_eq!(roster::split_title(200.0, 60.0, 80.0), (60.0, 80.0), "both fit");
        let (ship, player) = roster::split_title(100.0, 60.0, 80.0);
        assert_eq!(ship, 60.0, "the ship name keeps its width while it is within its share");
        assert_eq!(player, 100.0 - 60.0 - roster::GAP);
        assert_eq!(roster::split_title(100.0, 90.0, 80.0).0, 100.0 * roster::SHIP_SHARE, "but no more");
    }

    #[test]
    fn badges_that_would_squeeze_the_name_are_left_off() {
        let (count, name) = roster::fit_badges(130.0, &[30.0, 30.0, 30.0]);
        assert_eq!(count, 2);
        assert_eq!(name, 130.0 - 2.0 * (30.0 + roster::GAP));
        assert!(name >= roster::MIN_NAME_WIDTH);
    }

    #[test]
    fn long_timers_read_in_minutes() {
        assert_eq!(roster::timer_label(45.2), "45s");
        assert_eq!(roster::timer_label(99.4), "99s");
        assert_eq!(roster::timer_label(99.6), "1m", "rounding up to 100 s already reads in minutes");
        assert_eq!(roster::timer_label(163.0), "2m");
        assert_eq!(roster::timer_label(-3.0), "0s");
    }

    /// A label shrinks to fit its slot, falls back to a shorter form when it
    /// cannot, and is left off rather than drawn past the slot.
    #[test]
    fn a_slot_label_shrinks_then_shortens_to_fit() {
        // Every character 0.6 of the text size wide.
        let measure = |text: &str, size: f32| text.chars().count() as f32 * size * 0.6;
        let forms = |forms: &[&str]| forms.iter().map(|form| form.to_string()).collect::<Vec<_>>();

        let (form, size) = roster::fit_slot_label(&forms(&["4/4", "4"]), 16.0, measure).unwrap();
        assert_eq!(form, 0, "the full count fits once shrunk");
        assert!(size < roster::SMALL_TEXT_SIZE && measure("4/4", size) <= 16.0);
        assert_eq!(
            roster::fit_slot_label(&forms(&["10/10", "10"]), 16.0, measure),
            Some((1, roster::SMALL_TEXT_SIZE)),
            "too long at the smallest size, so the count left alone"
        );
        assert_eq!(roster::fit_slot_label(&forms(&["12345"]), 16.0, measure), None, "nothing fits");
    }

    #[test]
    fn a_slot_says_time_left_while_running_else_charges() {
        use crate::draw_command::ChargeCount;
        use crate::draw_command::ConsumableAvailability;
        use crate::draw_command::RosterConsumable;

        let consumable = RosterConsumable {
            icon_key: Default::default(),
            display_name: Default::default(),
            description: Default::default(),
            total_charges: ChargeCount::Finite(4),
            charges_used: 1,
            work_time_secs: 0.0,
            reload_time_secs: 0.0,
            active_remaining_secs: Some(163.0),
            availability: ConsumableAvailability::Active,
            activated_at: None,
        };
        assert_eq!(roster::slot_label_forms(&consumable, false), ["2m"]);
        assert_eq!(roster::slot_label_forms(&consumable, true), ["3/4", "3"], "a dead ship runs nothing");
        let unlimited =
            RosterConsumable { total_charges: ChargeCount::Unlimited, active_remaining_secs: None, ..consumable };
        assert!(roster::slot_label_forms(&unlimited, false).is_empty());
    }

    /// A row placed at another scale, as the egui backend places it, keeps
    /// all six slots inside its strip, ending at its right edge.
    #[test]
    fn consumable_slots_stay_inside_the_strip_at_any_scale() {
        let (_, rows) = roster::rows(280.0, 768.0, &[false; 20]);
        for row in [rows[0], rows[19]] {
            for scale in [0.5, 2.0] {
                let placed = roster::row_placed(row, 10.0, 20.0, scale);
                let strip = placed.consumables.unwrap();
                let last = placed.consumable_slot(roster::CONSUMABLE_SLOTS - 1).unwrap();
                assert!((last.right() - strip.right()).abs() < 1e-3, "scale {scale}: last slot ends with the strip");
                for index in 0..roster::CONSUMABLE_SLOTS {
                    let slot = placed.consumable_slot(index).unwrap();
                    assert!(slot.x >= strip.x - 1e-3 && slot.right() <= strip.right() + 1e-3, "scale {scale}");
                    assert_eq!(slot.w, row.consumables.unwrap().h * scale);
                }
            }
        }
    }
}

/// Stable display order for stats-panel ribbons so icons hold fixed positions
/// across the match and only counts change. Sorts by the `RIBBON_*` key
/// ascending, then moves torpedo protection (`RIBBON_BULGE`) to directly after
/// `RIBBON_MAIN_CALIBER`, as the replay inspector does. Without the main
/// battery ribbon the sorted order stands.
pub fn order_ribbon_keys(keys: &mut Vec<String>) {
    keys.sort();

    let Some(main_caliber) = keys.iter().position(|k| k == "RIBBON_MAIN_CALIBER") else {
        return;
    };
    let Some(bulge) = keys.iter().position(|k| k == "RIBBON_BULGE") else {
        return;
    };

    let bulge_key = keys.remove(bulge);
    // Removing an earlier BULGE shifts the main battery ribbon down by one.
    let insert_at = if bulge < main_caliber { main_caliber } else { main_caliber + 1 };
    keys.insert(insert_at, bulge_key);
}

#[cfg(test)]
mod ribbon_order_tests {
    use super::*;

    fn ordered(keys: &[&str]) -> Vec<String> {
        let mut keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        order_ribbon_keys(&mut keys);
        keys
    }

    #[test]
    fn bulge_follows_the_main_battery_ribbon_ahead_of_its_hit_ribbons() {
        let keys = ordered(&[
            "RIBBON_TORPEDO",
            "RIBBON_MAIN_CALIBER_RICOCHET",
            "RIBBON_MAIN_CALIBER",
            "RIBBON_CITADEL",
            "RIBBON_MAIN_CALIBER_PENETRATION",
            "RIBBON_BULGE",
            "RIBBON_MAIN_CALIBER_NO_PENETRATION",
        ]);
        assert_eq!(
            keys,
            vec![
                "RIBBON_CITADEL",
                "RIBBON_MAIN_CALIBER",
                "RIBBON_BULGE",
                "RIBBON_MAIN_CALIBER_NO_PENETRATION",
                "RIBBON_MAIN_CALIBER_PENETRATION",
                "RIBBON_MAIN_CALIBER_RICOCHET",
                "RIBBON_TORPEDO",
            ]
        );
    }

    #[test]
    fn bulge_stays_sorted_without_the_main_battery_ribbon() {
        let keys = ordered(&["RIBBON_MAIN_CALIBER_PENETRATION", "RIBBON_CITADEL", "RIBBON_BULGE"]);
        assert_eq!(keys, vec!["RIBBON_BULGE", "RIBBON_CITADEL", "RIBBON_MAIN_CALIBER_PENETRATION"]);
    }

    #[test]
    fn plain_alpha_sort_without_special_keys() {
        assert_eq!(ordered(&["RIBBON_TORPEDO", "RIBBON_CITADEL"]), vec!["RIBBON_CITADEL", "RIBBON_TORPEDO"]);
    }
}
