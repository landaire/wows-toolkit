//! Shared types for collaborative replay sessions.
//!
//! These types are serializable with rkyv for wire transport and also used
//! directly in the annotation/paint UI layer.

use wowsunpack::game_params::types::ShipRanges;
use wowsunpack::game_types::GameParamId;

use crate::protocol::CursorScope;

/// A single annotation placed on the minimap.
///
/// Coordinates are in minimap pixel space (0..760 native, but annotations
/// may extend slightly beyond for off-edge drawings).
#[derive(Clone, Debug, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub enum Annotation {
    Ship {
        pos: [f32; 2],
        yaw: f32,
        species: String,
        friendly: bool,
        config: Option<AnnotationShipConfig>,
    },
    FreehandStroke {
        points: Vec<[f32; 2]>,
        color: [u8; 4],
        width: f32,
    },
    Line {
        start: [f32; 2],
        end: [f32; 2],
        color: [u8; 4],
        width: f32,
    },
    Circle {
        center: [f32; 2],
        radius: f32,
        color: [u8; 4],
        width: f32,
        filled: bool,
    },
    Rectangle {
        center: [f32; 2],
        half_size: [f32; 2],
        rotation: f32,
        color: [u8; 4],
        width: f32,
        filled: bool,
    },
    Triangle {
        center: [f32; 2],
        radius: f32,
        rotation: f32,
        color: [u8; 4],
        width: f32,
        filled: bool,
    },
    Arrow {
        points: Vec<[f32; 2]>,
        color: [u8; 4],
        width: f32,
    },
    Measurement {
        start: [f32; 2],
        end: [f32; 2],
        color: [u8; 4],
        width: f32,
    },
    /// One line of words centred on `pos`, `size` minimap units tall.
    Text {
        pos: [f32; 2],
        text: String,
        color: [u8; 4],
        size: f32,
    },
}

/// Optional ship assignment and configuration for Ship annotations.
///
/// Stores the ship identity (param_id + display name), selected hull, modifier
/// coefficients, and which range circles are visible.  Coefficients are pre-computed
/// products of all relevant captain skills / modernizations so the protocol layer
/// stays independent of game-data structures.
#[derive(Clone, Debug, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct AnnotationShipConfig {
    pub param_id: GameParamId,
    /// Localized display name (e.g. "Moskva").
    pub ship_name: String,
    /// Selected hull upgrade name (e.g. "PRUH510_Moskva_1"). `None` selects the default hull.
    pub hull_name: Option<String>,
    /// Visibility distance coefficient (product of skills/mods). 1.0 = stock.
    pub vis_coeff: f32,
    /// Main battery max distance coefficient. 1.0 = stock.
    pub gm_coeff: f32,
    /// Secondary battery max distance coefficient. 1.0 = stock.
    pub gs_coeff: f32,
    /// Which range circles to display.
    pub range_filter: AnnotationRangeFilter,
}

impl AnnotationShipConfig {
    /// Ship `param_id` on its default hull, with stock coefficients and no
    /// range circles shown.
    pub fn new(param_id: GameParamId, ship_name: String) -> Self {
        Self {
            param_id,
            ship_name,
            hull_name: None,
            vis_coeff: 1.0,
            gm_coeff: 1.0,
            gs_coeff: 1.0,
            range_filter: AnnotationRangeFilter::default(),
        }
    }
}

/// Range circle visibility flags for an annotation ship.
#[derive(Clone, Debug, Default, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct AnnotationRangeFilter {
    pub detection: bool,
    pub main_battery: bool,
    pub secondary_battery: bool,
    pub torpedo: bool,
    pub radar: bool,
    pub hydro: bool,
}

/// What the ships placed on one replay's map draw their range circles from, as the end playing
/// the replay reads them out of the battle's own build. A peer watching it has neither.
#[derive(Clone, Debug, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct PlacedShipRanges {
    /// How wide the map is in world units, which turns a range into a distance on the minimap.
    pub space_size: f32,
    pub hulls: Vec<HullRanges>,
}

impl PlacedShipRanges {
    /// The ranges read for `config`'s ship on its hull. `None` where none were: the battle's
    /// build has no such ship.
    pub fn ranges_for(&self, config: &AnnotationShipConfig) -> Option<&ShipRanges> {
        self.hulls
            .iter()
            .find(|hull| hull.param_id == config.param_id && hull.hull_name == config.hull_name)
            .map(|hull| &hull.ranges)
    }
}

/// The ranges of one ship on one hull.
///
/// Held by ship and hull rather than by shape, so moving a placed ship or changing which of its
/// circles show needs nothing new from the end that read them.
#[derive(Clone, Debug, PartialEq, rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct HullRanges {
    pub param_id: GameParamId,
    /// `None` is the default hull, as an annotation's own `hull_name` says it.
    pub hull_name: Option<String>,
    pub ranges: ShipRanges,
}

/// Active drawing/placement tool state.
#[derive(Clone, Debug)]
pub enum PaintTool {
    None,
    PlacingShip { species: String, friendly: bool, yaw: f32 },
    Freehand { current_stroke: Option<Vec<[f32; 2]>> },
    Eraser,
    DrawingLine { start: Option<[f32; 2]> },
    DrawingCircle { filled: bool, center: Option<[f32; 2]> },
    DrawingRect { filled: bool, center: Option<[f32; 2]> },
    DrawingTriangle { filled: bool, center: Option<[f32; 2]> },
}

// ─── Conversion helpers: egui types ↔ primitive arrays ──────────────────────

#[cfg(feature = "egui")]
mod egui_helpers {
    use egui::Color32;
    use egui::Pos2;
    use egui::Vec2;

    #[inline]
    pub fn vec2_to_arr(v: Vec2) -> [f32; 2] {
        [v.x, v.y]
    }

    #[inline]
    pub fn arr_to_vec2(a: [f32; 2]) -> Vec2 {
        Vec2::new(a[0], a[1])
    }

    #[inline]
    pub fn pos2_to_arr(p: Pos2) -> [f32; 2] {
        [p.x, p.y]
    }

    #[inline]
    pub fn arr_to_pos2(a: [f32; 2]) -> Pos2 {
        Pos2::new(a[0], a[1])
    }

    #[inline]
    pub fn color32_to_arr(c: Color32) -> [u8; 4] {
        c.to_array()
    }

    #[inline]
    pub fn arr_to_color32(a: [u8; 4]) -> Color32 {
        Color32::from_rgba_premultiplied(a[0], a[1], a[2], a[3])
    }
}

#[cfg(feature = "egui")]
pub use egui_helpers::*;

// ─── Color utilities ────────────────────────────────────────────────────────

/// Derive a distinct cursor color from a display name using HSV with full
/// saturation and value. The hue is determined by a simple hash of the
/// name bytes, giving each user a stable, recognisable color.
pub fn color_from_name(name: &str) -> [u8; 3] {
    // FNV-1a 32-bit hash for a cheap, well-distributed spread.
    let mut h: u32 = 2_166_136_261;
    for &b in name.as_bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16_777_619);
    }
    let hue = (h % 360) as f32; // 0..360
    let saturation = 0.75_f32; // vivid but not eye-burning
    let value = 0.90_f32; // bright but not white
    hsv_to_rgb(hue, saturation, value)
}

/// Convert HSV (h in 0..360, s/v in 0..1) to an RGB [u8; 3].
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = match h as u32 {
        0..60 => (c, x, 0.0),
        60..120 => (x, c, 0.0),
        120..180 => (0.0, c, x),
        180..240 => (0.0, x, c),
        240..300 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r1 + m) * 255.0) as u8, ((g1 + m) * 255.0) as u8, ((b1 + m) * 255.0) as u8]
}

/// Where a peer's pointer is, as the session last heard.
///
/// `pos` is `None` when that peer's pointer has left the view, which is not
/// the same as it resting at the origin.
#[derive(Debug, Clone)]
pub struct UserCursor {
    pub user_id: u64,
    pub name: String,
    pub color: [u8; 3],
    pub pos: Option<[f32; 2]>,
    /// The window `pos` is over. `None` from a peer that does not say, see
    /// [`crate::protocol::COLLAB_ALPN_UNSCOPED`].
    pub scope: Option<CursorScope>,
    pub last_update: web_time::Instant,
}

impl UserCursor {
    /// A pointer the session has not yet seen over any map.
    pub fn new(user_id: u64, name: String, color: [u8; 3]) -> Self {
        Self { user_id, name, color, pos: None, scope: None, last_update: web_time::Instant::now() }
    }

    /// Whether this pointer is drawn on the view of `shown`, while
    /// `open_windows` replays and tactics boards are open in the session.
    ///
    /// A pointer with no scope can only be placed when a single window is open.
    pub fn is_over(&self, shown: CursorScope, open_windows: usize) -> bool {
        if self.pos.is_none() {
            return false;
        }

        match self.scope {
            Some(scope) => scope == shown,
            None => open_windows == 1,
        }
    }
}

/// What the host has locked. Enforced by each receiver against the sender's
/// role, so a peer that ignores this changes nothing for anyone else.
#[derive(Debug, Clone, Default)]
pub struct Permissions {
    pub annotations_locked: bool,
    pub settings_locked: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cursor(scope: Option<CursorScope>) -> UserCursor {
        UserCursor { pos: Some([10.0, 20.0]), scope, ..UserCursor::new(9, "Peer".to_owned(), [0, 200, 255]) }
    }

    #[test]
    fn scoped_cursor_shows_only_on_its_window() {
        let on_board = cursor(Some(CursorScope::Board(4)));

        assert!(on_board.is_over(CursorScope::Board(4), 3));
        assert!(!on_board.is_over(CursorScope::Board(5), 3));
        assert!(!on_board.is_over(CursorScope::Replay(4), 1), "a replay with the board's id is another window");
    }

    #[test]
    fn unscoped_cursor_shows_only_with_one_window_open() {
        let unscoped = cursor(None);

        assert!(unscoped.is_over(CursorScope::Replay(1), 1));
        assert!(!unscoped.is_over(CursorScope::Replay(1), 2));
        assert!(!unscoped.is_over(CursorScope::Replay(1), 0));
    }

    #[test]
    fn cursor_off_the_map_shows_nowhere() {
        let off_map = UserCursor { pos: None, ..cursor(Some(CursorScope::Board(4))) };

        assert!(!off_map.is_over(CursorScope::Board(4), 1));
    }
}
