//! Which roster row a pointer is on, which one the reader has opened or pinned, and which side of
//! it the opened row's card goes.

use wows_minimap_renderer::drawing::DrawnRegion;
use wows_minimap_renderer::drawing::RegionKind;
use wows_replays::types::EntityId;

/// A roster row a frame drew, by its ship and where it landed in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RosterRowAt {
    pub entity_id: EntityId,
    /// Left, top, width and height in canvas pixels.
    pub rect: [f32; 4],
}

/// The room a frame kept for a roster row's pin control, by its ship and where it landed in
/// canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RosterPinAt {
    pub entity_id: EntityId,
    /// Left, top, width and height in canvas pixels.
    pub rect: [f32; 4],
}

/// The roster row under canvas point `at`, if the frame drew one there.
pub fn roster_row_at(regions: &[DrawnRegion], at: (f32, f32)) -> Option<RosterRowAt> {
    regions.iter().filter(|region| region.contains(at)).find_map(row_of)
}

/// Where the frame drew `entity_id`'s roster row, if it drew one.
pub fn roster_row_of(regions: &[DrawnRegion], entity_id: EntityId) -> Option<RosterRowAt> {
    regions.iter().filter_map(row_of).find(|row| row.entity_id == entity_id)
}

/// Every pin control's room the frame kept, one per hovered or pinned row.
pub fn roster_pins(regions: &[DrawnRegion]) -> Vec<RosterPinAt> {
    regions
        .iter()
        .filter_map(|region| match region.kind {
            RegionKind::RosterPin { entity_id } => Some(RosterPinAt { entity_id, rect: region.rect }),
            RegionKind::RosterRow { .. }
            | RegionKind::RosterConsumable { .. }
            | RegionKind::RosterSupport { .. }
            | RegionKind::MapSupport { .. } => None,
        })
        .collect()
}

fn row_of(region: &DrawnRegion) -> Option<RosterRowAt> {
    match region.kind {
        RegionKind::RosterRow { entity_id } => Some(RosterRowAt { entity_id, rect: region.rect }),
        // A consumable icon, a badge or the pin lies inside its row, whose own region holds the
        // point too.
        RegionKind::RosterConsumable { .. } | RegionKind::RosterSupport { .. } | RegionKind::RosterPin { .. } => None,
        RegionKind::MapSupport { .. } => None,
    }
}

/// Which ship is chosen once the reader picks `clicked`, for the opened row or the pinned ship:
/// picking the chosen one lets it go, picking another chooses that one instead.
pub fn toggled(chosen: Option<EntityId>, clicked: EntityId) -> Option<EntityId> {
    (chosen != Some(clicked)).then_some(clicked)
}

/// Which side of its row a card opens on: toward the map, which is the middle of the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardSide {
    /// To the right of a row in the left roster.
    Right,
    /// To the left of a row in the right roster.
    Left,
}

impl CardSide {
    pub fn of(row: [f32; 4], canvas_width: f32) -> Self {
        let [left, _, width, _] = row;
        if left + width / 2.0 < canvas_width / 2.0 { Self::Right } else { Self::Left }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(rect: [f32; 4], kind: RegionKind) -> DrawnRegion {
        DrawnRegion { rect, kind }
    }

    fn regions() -> Vec<DrawnRegion> {
        let first = EntityId::from(1u32);
        let second = EntityId::from(2u32);
        vec![
            region([10.0, 50.0, 16.0, 16.0], RegionKind::RosterConsumable { entity_id: first, index: 0 }),
            region([0.0, 36.0, 280.0, 56.0], RegionKind::RosterRow { entity_id: first }),
            region([0.0, 92.0, 280.0, 56.0], RegionKind::RosterRow { entity_id: second }),
        ]
    }

    #[test]
    fn a_point_on_a_consumable_icon_is_on_the_row_that_holds_it() {
        let row = roster_row_at(&regions(), (12.0, 52.0)).expect("the row under the icon");

        assert_eq!(row, RosterRowAt { entity_id: EntityId::from(1u32), rect: [0.0, 36.0, 280.0, 56.0] });
    }

    #[test]
    fn a_point_between_rows_or_off_the_roster_is_on_none() {
        assert_eq!(roster_row_at(&regions(), (12.0, 92.0)).map(|row| row.entity_id), Some(EntityId::from(2u32)));
        assert_eq!(roster_row_at(&regions(), (300.0, 60.0)), None);
        assert_eq!(roster_row_at(&regions(), (12.0, 10.0)), None);
    }

    #[test]
    fn a_row_is_found_by_its_ship() {
        let row = roster_row_of(&regions(), EntityId::from(2u32)).expect("the second row");

        assert_eq!(row.rect, [0.0, 92.0, 280.0, 56.0]);
        assert_eq!(roster_row_of(&regions(), EntityId::from(3u32)), None);
    }

    #[test]
    fn clicking_the_open_row_closes_it_and_another_opens_that_one() {
        let first = EntityId::from(1u32);
        let second = EntityId::from(2u32);

        assert_eq!(toggled(None, first), Some(first));
        assert_eq!(toggled(Some(first), first), None);
        assert_eq!(toggled(Some(first), second), Some(second));
    }

    #[test]
    fn a_card_opens_toward_the_map() {
        let canvas_width = 280.0 + 768.0 + 280.0;

        assert_eq!(CardSide::of([0.0, 36.0, 280.0, 56.0], canvas_width), CardSide::Right);
        assert_eq!(CardSide::of([1048.0, 36.0, 280.0, 56.0], canvas_width), CardSide::Left);
    }
}
