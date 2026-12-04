//! Who destroyed whom, kept from the packet stream's kill log.

use std::time::Duration;

use wows_battle_world::report::BattleReport;
use wows_replays::analyzer::battle_controller::state::KillRecord;
use wows_replays::analyzer::decoder::DeathCause;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wowsunpack::recognized::Recognized;

/// One ship destroyed during the battle.
#[derive(Clone, Debug, PartialEq)]
pub struct Kill {
    /// `None` when no ship is responsible, such as a sea mine or terrain.
    pub killer: Option<EntityId>,
    pub victim: EntityId,
    /// `None` when the game names no cause.
    pub cause: Option<Recognized<DeathCause>>,
    /// Time since the battle started. `None` when the replay never marks the
    /// battle's start.
    pub at: Option<Duration>,
}

impl Kill {
    pub fn from_record(record: &KillRecord, battle_start: Option<GameClock>) -> Self {
        let at =
            battle_start.and_then(|start| Duration::try_from_secs_f32(record.clock.to_elapsed(start).seconds()).ok());

        Self { killer: record.killer, victim: record.victim, cause: record.cause.clone(), at }
    }

    /// Every kill the report observed, in packet order.
    pub fn list(report: &BattleReport) -> Vec<Self> {
        let battle_start = report.battle_start_clock();

        report.kills().iter().map(|record| Self::from_record(record, battle_start)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kill_is_timed_from_the_battle_start() {
        let record = KillRecord {
            clock: GameClock(152.5),
            killer: Some(EntityId::from(7u32)),
            victim: EntityId::from(9u32),
            cause: Some(Recognized::Known(DeathCause::Torpedo)),
        };

        assert_eq!(
            Kill::from_record(&record, Some(GameClock(30.0))),
            Kill {
                killer: Some(EntityId::from(7u32)),
                victim: EntityId::from(9u32),
                cause: Some(Recognized::Known(DeathCause::Torpedo)),
                at: Some(Duration::from_secs_f32(122.5)),
            }
        );
        assert_eq!(Kill::from_record(&record, None).at, None, "no start, no time");
    }
}
