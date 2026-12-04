//! The player table's words for who destroyed whom.

use std::borrow::Borrow;
use std::time::Duration;

use wows_replay_insights::battle_report::Kill;
use wows_replays::analyzer::decoder::DeathCause;
use wows_replays::types::EntityId;
use wowsunpack::recognized::Recognized;
use wt_translations::keys::DEATH_CAUSE_UNKNOWN_KEY;
use wt_translations::keys::death_cause_key;
use wt_translations::t;

use crate::model::PlayerRow;

/// One kill as the table words it, from the side of the row it is shown on:
/// the victim for a kill the row made, the killer for the row's own death.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KillLine {
    /// The other ship. `None` when no ship is responsible, or no row names it.
    pub other: Option<KillParty>,
    /// The armament. `None` when the game names no cause.
    pub cause: Option<String>,
    /// Minutes and seconds into the battle. `None` when the replay never
    /// marks the battle's start.
    pub at: Option<String>,
}

impl KillLine {
    fn of(kill: &Kill, other: Option<&PlayerRow>) -> Self {
        Self {
            other: other.map(KillParty::of),
            cause: kill.cause.as_ref().map(death_cause_label),
            at: kill.at.map(battle_clock),
        }
    }
}

/// The other ship of a kill, named as its row is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KillParty {
    pub ship: String,
    /// The clan tag and the name, as the Name cell shows them.
    pub player: String,
}

impl KillParty {
    fn of(row: &PlayerRow) -> Self {
        let player = match row.clan_tag.as_deref() {
            Some(clan) => format!("{clan} {}", row.display_name),
            None => row.display_name.clone(),
        };

        Self { ship: row.ship_name.clone(), player }
    }
}

/// The ships `row` destroyed, in kill order.
pub fn frag_lines<R>(row: &PlayerRow, rows: &[R]) -> Vec<KillLine>
where
    R: Borrow<PlayerRow>,
{
    row.frags.iter().map(|kill| KillLine::of(kill, row_of(rows, Some(kill.victim)))).collect()
}

/// How `row`'s ship was destroyed. `None` for a survivor.
pub fn death_line<R>(row: &PlayerRow, rows: &[R]) -> Option<KillLine>
where
    R: Borrow<PlayerRow>,
{
    let kill = row.death.as_ref()?;

    Some(KillLine::of(kill, row_of(rows, kill.killer)))
}

/// The armament a ship was destroyed by, or the game's own name for a cause
/// this build does not know.
pub fn death_cause_label(cause: &Recognized<DeathCause>) -> String {
    match cause {
        Recognized::Known(cause) => t!(death_cause_key(*cause)).into_owned(),
        Recognized::Unknown(name) => t!(DEATH_CAUSE_UNKNOWN_KEY, name = name).into_owned(),
    }
}

fn row_of<R>(rows: &[R], entity: Option<EntityId>) -> Option<&PlayerRow>
where
    R: Borrow<PlayerRow>,
{
    let entity = entity?;

    rows.iter().map(Borrow::borrow).find(|row| row.entity_id == entity)
}

fn battle_clock(at: Duration) -> String {
    let secs = at.as_secs();

    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use wows_replays::types::Relation;

    use super::*;
    use crate::test_support::base_row;

    fn kill(killer: Option<u32>, victim: u32, cause: Option<Recognized<DeathCause>>, secs: Option<u64>) -> Kill {
        Kill {
            killer: killer.map(EntityId::from),
            victim: EntityId::from(victim),
            cause,
            at: secs.map(Duration::from_secs),
        }
    }

    #[test]
    fn each_cause_reads_as_its_armament_and_an_unknown_one_by_its_game_name() {
        assert_eq!(death_cause_label(&Recognized::Known(DeathCause::Secondaries)), "Secondary battery");
        assert_eq!(death_cause_label(&Recognized::Known(DeathCause::Flooding)), "Flooding");
        assert_eq!(death_cause_label(&Recognized::Unknown("NEW_WEAPON".to_owned())), "Unknown (NEW_WEAPON)");
    }

    #[test]
    fn a_row_lists_its_victims_in_kill_order_by_ship_and_clan_and_name() {
        let mut row = base_row(1, Relation::new(0), true);
        row.frags = vec![
            kill(Some(1), 5, Some(Recognized::Known(DeathCause::Torpedo)), Some(462)),
            kill(Some(1), 3, None, None),
            kill(Some(1), 40, Some(Recognized::Known(DeathCause::Artillery)), Some(65)),
        ];
        let victim = PlayerRow {
            ship_name: "Yamato".to_owned(),
            clan_tag: Some("[RED]".to_owned()),
            ..base_row(5, Relation::new(2), false)
        };
        let clanless = PlayerRow { ship_name: "Gearing".to_owned(), ..base_row(3, Relation::new(2), false) };

        assert_eq!(
            frag_lines(&row, &[row.clone(), clanless, victim]),
            [
                KillLine {
                    other: Some(KillParty { ship: "Yamato".to_owned(), player: "[RED] Player5".to_owned() }),
                    cause: Some("Torpedoes".to_owned()),
                    at: Some("7:42".to_owned()),
                },
                KillLine {
                    other: Some(KillParty { ship: "Gearing".to_owned(), player: "Player3".to_owned() }),
                    cause: None,
                    at: None,
                },
                // No row names entity 40.
                KillLine { other: None, cause: Some("Main battery".to_owned()), at: Some("1:05".to_owned()) },
            ]
        );
    }

    #[test]
    fn a_death_names_its_killer_or_only_its_cause() {
        let killer = PlayerRow { ship_name: "Zao".to_owned(), ..base_row(7, Relation::new(2), false) };
        let mut row = base_row(1, Relation::new(0), true);
        assert_eq!(death_line(&row, std::slice::from_ref(&killer)), None, "a survivor has no death");

        row.death = Some(kill(Some(7), 1, Some(Recognized::Known(DeathCause::Fire)), Some(600)));
        assert_eq!(
            death_line(&row, std::slice::from_ref(&killer)),
            Some(KillLine {
                other: Some(KillParty { ship: "Zao".to_owned(), player: "Player7".to_owned() }),
                cause: Some("Fire".to_owned()),
                at: Some("10:00".to_owned()),
            })
        );

        row.death = Some(kill(None, 1, Some(Recognized::Known(DeathCause::Terrain)), Some(30)));
        assert_eq!(
            death_line(&row, &[killer]),
            Some(KillLine { other: None, cause: Some("Terrain".to_owned()), at: Some("0:30".to_owned()) })
        );
    }
}
