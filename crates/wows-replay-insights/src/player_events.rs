//! What each player did and what was done to them, read on the timeline's walk of the replay
//! and keyed by the entity id their ship is drawn under.
//!
//! Capture activity is read from where ships are against each capture zone's circle, since the
//! replay names no player as a capturer: a ship enters a zone when it moves inside the circle of
//! one its team does not hold, and captures it when the zone turns to its team while the ship
//! is inside. A ship the recording client cannot see is placed where it was last seen, so an
//! enemy that enters a zone unseen is only counted once it is spotted there.

use std::collections::HashMap;
use std::collections::HashSet;

use wows_core::pseudonym;
use wows_replays::analyzer::battle_controller::state::CapturePointState;
use wows_replays::types::ElapsedClock;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wowsunpack::game_types::TeamId;

/// Another player's ship an event names.
#[derive(Clone, Debug, PartialEq)]
pub struct OtherShip {
    pub entity_id: EntityId,
    pub ship_name: String,
    pub player_name: String,
}

/// The consumable an event is about.
#[derive(Clone, Debug, PartialEq)]
pub struct UsedConsumable {
    /// The translated name of the ship's fitted ability, else its raw consumable type.
    pub name: String,
    /// The fitted ability's GameParams name, which is what its icon is found by. `None` when
    /// the ship's fitting does not name the ability.
    pub icon_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEventKind {
    /// A consumable the ship activated on itself or with no target.
    ConsumableUsed { consumable: UsedConsumable },
    /// A support consumable the ship sent to another ship.
    SupportSent { consumable: UsedConsumable, to: OtherShip },
    /// A support consumable another ship sent to this one.
    SupportReceived { consumable: UsedConsumable, from: OtherShip },
    /// The ship destroyed `victim`.
    Kill { victim: OtherShip },
    /// The ship was destroyed. `None` when no known player's ship is responsible, such as a
    /// sea mine.
    Death { killer: Option<OtherShip> },
    /// The ship lost more than a quarter of its health within one three-second window, the
    /// rule the timeline's heavy damage events follow.
    HeavyDamage { lost: f32, percent_lost: f32, health_left: f32, max_health: f32 },
    /// The ship moved into a capture zone its team does not hold.
    CapEntered { cap_label: String, cap_index: usize },
    /// A capture zone turned to the ship's team while the ship was inside it.
    CapCaptured { cap_label: String, cap_index: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerEvent {
    pub clock: ElapsedClock,
    pub kind: PlayerEventKind,
}

impl PlayerEventKind {
    /// Replaces every other player's name with its pseudonym. The player the events belong to
    /// is not named here.
    pub fn anonymize(&mut self) {
        match self {
            Self::SupportSent { to: other, .. }
            | Self::SupportReceived { from: other, .. }
            | Self::Kill { victim: other }
            | Self::Death { killer: Some(other) } => other.player_name = pseudonym::player_name(&other.player_name),
            Self::ConsumableUsed { .. }
            | Self::Death { killer: None }
            | Self::HeavyDamage { .. }
            | Self::CapEntered { .. }
            | Self::CapCaptured { .. } => {}
        }
    }
}

/// Every player's events, each player's oldest first.
#[derive(Clone, Debug, Default)]
pub struct PlayerEvents {
    by_player: HashMap<EntityId, Vec<PlayerEvent>>,
}

impl PlayerEvents {
    /// `events` gathered elsewhere, each player's sorted oldest first.
    pub fn from_players(events: impl IntoIterator<Item = (EntityId, Vec<PlayerEvent>)>) -> Self {
        let by_player = events
            .into_iter()
            .map(|(entity_id, mut events)| {
                events.sort_by_key(|event| event.clock);
                (entity_id, events)
            })
            .collect();

        Self { by_player }
    }

    /// What happened to the player whose ship is `entity_id`, oldest first.
    pub fn of(&self, entity_id: EntityId) -> &[PlayerEvent] {
        self.by_player.get(&entity_id).map(Vec::as_slice).unwrap_or_default()
    }

    /// Every player with at least one event.
    pub fn players(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.by_player.keys().copied()
    }

    pub fn anonymize(&mut self) {
        for event in self.by_player.values_mut().flatten() {
            event.kind.anonymize();
        }
    }
}

/// Events gathered on the walk, timed by the game clock until the battle's start is known.
#[derive(Default)]
pub(crate) struct PlayerEventsBuilder {
    by_player: HashMap<EntityId, Vec<(GameClock, PlayerEventKind)>>,
    /// Which ships are inside which capture zone, by zone index.
    inside: HashSet<(EntityId, usize)>,
    /// Which team held each zone on the last tick. Absent before a zone is first seen.
    cap_owner: HashMap<usize, Option<TeamId>>,
}

impl PlayerEventsBuilder {
    pub(crate) fn push(&mut self, entity_id: EntityId, clock: GameClock, kind: PlayerEventKind) {
        self.by_player.entry(entity_id).or_default().push((clock, kind));
    }

    /// Records who entered or captured a zone on this tick. `ships` are the living ships with a
    /// known team and a position, as `(entity, team, x, z)` in world units.
    pub(crate) fn observe_caps(
        &mut self,
        clock: GameClock,
        caps: &[CapturePointState],
        ships: &[(EntityId, TeamId, f32, f32)],
        cap_label: impl Fn(&CapturePointState) -> String,
    ) {
        for cap in caps {
            let (Some(center), Some(radius)) = (cap.position, cap.radius) else {
                continue;
            };
            if !cap.is_enabled {
                continue;
            }
            let owner = (cap.team_id >= 0).then(|| TeamId::new(cap.team_id));
            let previous_owner = self.cap_owner.insert(cap.index, owner);
            let flipped_to = owner.filter(|_| previous_owner.is_some_and(|previous| previous != owner));

            for &(entity_id, team, x, z) in ships {
                let (dx, dz) = (x - center.x, z - center.z);
                let is_inside = dx * dx + dz * dz <= radius * radius;
                let key = (entity_id, cap.index);
                if !is_inside {
                    self.inside.remove(&key);
                    continue;
                }
                let entered = self.inside.insert(key);
                if entered && owner != Some(team) {
                    let kind = PlayerEventKind::CapEntered { cap_label: cap_label(cap), cap_index: cap.index };
                    self.push(entity_id, clock, kind);
                }
                if flipped_to == Some(team) {
                    let kind = PlayerEventKind::CapCaptured { cap_label: cap_label(cap), cap_index: cap.index };
                    self.push(entity_id, clock, kind);
                }
            }
        }
    }

    /// The events with their clocks counted from `battle_start`, each player's oldest first.
    pub(crate) fn finish(self, battle_start: GameClock) -> PlayerEvents {
        let by_player = self
            .by_player
            .into_iter()
            .map(|(entity_id, events)| {
                let mut events: Vec<PlayerEvent> = events
                    .into_iter()
                    .map(|(clock, kind)| PlayerEvent { clock: clock.to_elapsed(battle_start), kind })
                    .collect();
                // Stable, so two events of one moment keep the order they were seen in.
                events.sort_by_key(|event| event.clock);
                (entity_id, events)
            })
            .collect();

        PlayerEvents { by_player }
    }
}

#[cfg(test)]
mod tests {
    use wows_replays::types::WorldPos;

    use super::*;

    fn cap(team_id: i64) -> CapturePointState {
        CapturePointState {
            index: 0,
            position: Some(WorldPos::new(0.0, 0.0, 0.0)),
            radius: Some(100.0),
            control_point_type: None,
            team_id,
            invader_team: -1,
            progress: (0.0, 0.0),
            has_invaders: false,
            both_inside: false,
            is_enabled: true,
        }
    }

    fn kinds(events: &PlayerEvents, entity_id: EntityId) -> Vec<PlayerEventKind> {
        events.of(entity_id).iter().map(|event| event.kind.clone()).collect()
    }

    #[test]
    fn a_ship_enters_a_zone_it_does_not_hold_and_captures_it_while_inside() {
        let ship = EntityId::from(1u32);
        let ally = TeamId::new(0);
        let label = |_: &CapturePointState| "A".to_owned();
        let mut builder = PlayerEventsBuilder::default();

        builder.observe_caps(GameClock(10.0), &[cap(-1)], &[(ship, ally, 500.0, 0.0)], label);
        builder.observe_caps(GameClock(11.0), &[cap(-1)], &[(ship, ally, 50.0, 0.0)], label);
        builder.observe_caps(GameClock(12.0), &[cap(-1)], &[(ship, ally, 40.0, 0.0)], label);
        builder.observe_caps(GameClock(40.0), &[cap(0)], &[(ship, ally, 40.0, 0.0)], label);
        builder.observe_caps(GameClock(41.0), &[cap(0)], &[(ship, ally, 40.0, 0.0)], label);

        let events = builder.finish(GameClock(0.0));
        assert_eq!(
            kinds(&events, ship),
            vec![
                PlayerEventKind::CapEntered { cap_label: "A".to_owned(), cap_index: 0 },
                PlayerEventKind::CapCaptured { cap_label: "A".to_owned(), cap_index: 0 },
            ]
        );
        assert_eq!(events.of(ship)[0].clock, ElapsedClock(11.0));
    }

    #[test]
    fn a_ship_entering_its_own_zone_or_outside_at_the_flip_records_nothing() {
        let inside = EntityId::from(1u32);
        let outside = EntityId::from(2u32);
        let ally = TeamId::new(0);
        let label = |_: &CapturePointState| "A".to_owned();
        let mut builder = PlayerEventsBuilder::default();

        builder.observe_caps(
            GameClock(1.0),
            &[cap(0)],
            &[(inside, ally, 0.0, 0.0), (outside, ally, 900.0, 0.0)],
            label,
        );
        builder.observe_caps(
            GameClock(2.0),
            &[cap(1)],
            &[(inside, ally, 0.0, 0.0), (outside, ally, 900.0, 0.0)],
            label,
        );
        builder.observe_caps(
            GameClock(3.0),
            &[cap(0)],
            &[(inside, ally, 0.0, 0.0), (outside, ally, 900.0, 0.0)],
            label,
        );

        let events = builder.finish(GameClock(0.0));
        assert_eq!(
            kinds(&events, inside),
            vec![PlayerEventKind::CapCaptured { cap_label: "A".to_owned(), cap_index: 0 }],
            "already inside when its team lost and retook the zone, so only the recapture counts"
        );
        assert!(events.of(outside).is_empty());
    }
}
