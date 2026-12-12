//! What happened in the battle, as the transport steps between it and the
//! timeline lists it.

use std::collections::HashMap;
use std::ops::Range;

use wows_replay_insights::player_events::PlayerEvent;
use wows_replay_insights::player_events::PlayerEventKind;
use wows_replay_insights::player_events::PlayerEvents;
use wows_replay_insights::timeline::BattleScan;
use wows_replay_insights::timeline::EventTone;
use wows_replay_insights::timeline::ShipShotTimeline;
use wows_replay_insights::timeline::TimelineEvent;
use wows_replay_insights::timeline::TimelineFilter;
use wows_replay_insights::timeline::format_timeline_event;
use wows_replay_insights::timeline::kind_index;
use wows_replay_insights::timeline::row_text;
use wows_replay_insights::timeline::row_tone;
use wows_replay_insights::timeline::searchable_text;
use wows_replays::types::EntityId;
use wows_toolkit_viewmodel::text_filter::FilterKey;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wowsunpack::game_types::TeamId;
use wt_translations::t;

/// One row of the timeline, already worded and sided.
#[derive(Clone, Debug)]
pub struct TimelineRow {
    /// Where in the battle it happened, in seconds.
    pub at: f32,
    pub label: String,
    pub hover: String,
    pub tone: EventTone,
    /// Where the search matched `label`. A row found by a player name its label does not carry
    /// is unmarked.
    pub marks: Vec<Range<usize>>,
}

/// A battle's events and the hits each ship took, read by a second walk of
/// the replay, and which of the events the timeline shows.
pub struct BattleEvents {
    /// Whether the second walk has finished, which is what the timeline says
    /// instead of an empty list while it runs.
    read: bool,
    events: Vec<TimelineEvent>,
    /// The texts the search reads of each of `events`, folded once when the events are read.
    event_keys: Vec<[FilterKey; 5]>,
    /// Which side the reader was on, which is what makes a row friendly.
    viewer_team: Option<TeamId>,
    /// What each ship took, keyed by the entity the frame's own ship commands
    /// carry, so a ship the reader points at is looked up directly.
    shots: HashMap<EntityId, ShipShotTimeline>,
    /// Each player's own events, keyed like `shots`.
    players: PlayerEvents,
    /// Which of the events the timeline shows.
    filter: TimelineFilter,
    /// The filter's search, folded once each time it changes.
    query: FilterQuery,
}

impl BattleEvents {
    /// Nothing read yet. Empty, which is what leaves the event controls
    /// refused.
    pub fn new() -> Self {
        Self {
            read: false,
            events: Vec::new(),
            event_keys: Vec::new(),
            viewer_team: None,
            shots: HashMap::new(),
            players: PlayerEvents::default(),
            filter: TimelineFilter::default(),
            query: FilterQuery::default(),
        }
    }

    /// What the second walk read.
    pub fn from_read(
        events: Vec<TimelineEvent>,
        viewer_team: Option<TeamId>,
        shots: HashMap<EntityId, ShipShotTimeline>,
    ) -> Self {
        let event_keys = events.iter().map(|event| searchable_text(&event.kind).map(FilterKey::new)).collect();

        Self {
            read: true,
            events,
            event_keys,
            viewer_team,
            shots,
            players: PlayerEvents::default(),
            filter: TimelineFilter::default(),
            query: FilterQuery::default(),
        }
    }

    /// What [`crate::minimap_preview::extract_events`] returns.
    pub fn from_extraction(scan: BattleScan) -> Self {
        let BattleScan { timeline, shots, players } = scan;
        Self { players, ..Self::from_read(timeline.events, timeline.viewer_team, shots) }
    }

    /// These events, with `players` as each player's own.
    pub fn with_players(self, players: PlayerEvents) -> Self {
        Self { players, ..self }
    }

    pub fn is_read(&self) -> bool {
        self.read
    }

    /// Drops the events while they are read again, keeping the hits each ship took and the
    /// filter.
    pub fn forget_events(&mut self) {
        self.read = false;
        self.events.clear();
        self.event_keys.clear();
        self.players = PlayerEvents::default();
    }

    /// Every event, oldest first.
    pub fn events(&self) -> &[TimelineEvent] {
        &self.events
    }

    pub fn viewer_team(&self) -> Option<TeamId> {
        self.viewer_team
    }

    pub fn shots(&self) -> &HashMap<EntityId, ShipShotTimeline> {
        &self.shots
    }

    /// Which of the events the timeline shows.
    pub fn filter(&self) -> &TimelineFilter {
        &self.filter
    }

    /// Changes which of the events the timeline shows.
    pub fn set_filter(&mut self, apply: impl FnOnce(&mut TimelineFilter)) {
        apply(&mut self.filter);
        self.query = FilterQuery::new(&self.filter.search);
    }

    /// The events the filter admits, newest last. A timeline is read in the order things
    /// happened, so the search only drops events and never reorders them.
    pub fn visible(&self) -> Vec<&TimelineEvent> {
        let searching = self.query.is_active();

        self.events
            .iter()
            .zip(&self.event_keys)
            .filter(|(event, keys)| {
                self.filter.kinds[kind_index(&event.kind)] && (!searching || self.query.best(keys.iter()).is_some())
            })
            .map(|(event, _)| event)
            .collect()
    }

    /// The rows the timeline lists, each marked where the search matched it.
    pub fn rows(&self) -> Vec<TimelineRow> {
        self.visible()
            .into_iter()
            .map(|event| {
                let (label, hover) = row_text(&event.kind);
                // A row kept by its player name alone has nothing in its label to mark.
                let marks = self.query.ranges(&label).unwrap_or_default();
                TimelineRow {
                    at: event.clock.seconds(),
                    label,
                    hover,
                    tone: row_tone(&event.kind, self.viewer_team),
                    marks,
                }
            })
            .collect()
    }

    /// The listed events as text, one per line, for the clipboard.
    pub fn copy_text(&self) -> String {
        self.visible().into_iter().map(format_timeline_event).collect::<Vec<_>>().join("\n")
    }

    /// The listed events as a text file, each line ended.
    pub fn save_text(&self) -> String {
        self.visible().into_iter().map(|event| format!("{}\n", format_timeline_event(event))).collect()
    }

    /// The listed event at `index` of [`Self::rows`] as text.
    pub fn event_text(&self, index: usize) -> Option<String> {
        self.visible().get(index).copied().map(format_timeline_event)
    }

    /// The event before `elapsed` seconds into the battle, if there is one.
    ///
    /// Half a second back: without it, landing on
    /// an event and pressing back again would find the same one.
    pub fn previous(&self, elapsed: f32) -> Option<&TimelineEvent> {
        self.events.iter().rev().find(|event| event.clock.seconds() < elapsed - 0.5)
    }

    /// The event after `elapsed` seconds into the battle, if there is one.
    ///
    /// A millisecond on: playback that jumped to an event reads its clock back through the
    /// battle's start, which can land a hair before it and find the same event again.
    pub fn next(&self, elapsed: f32) -> Option<&TimelineEvent> {
        self.events.iter().find(|event| event.clock.seconds() > elapsed + 0.001)
    }

    /// What the player whose ship is `entity_id` did and had done to them, oldest first, as a
    /// player's card lists it. Unfiltered: the card is about one player, not the search.
    pub fn player_rows(&self, entity_id: EntityId) -> Vec<PlayerEventRow> {
        self.players.of(entity_id).iter().map(PlayerEventRow::of).collect()
    }
}

/// What marks a player's event in front of its text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PlayerEventMark {
    /// The consumable's icon, found by its ability name when the ship's fitting names one.
    Consumable {
        icon_key: Option<String>,
    },
    Kill,
    Death,
    Damage,
    Capture,
}

/// One of a player's events, worded for their card.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerEventRow {
    /// Seconds into the battle.
    pub at: f32,
    pub mark: PlayerEventMark,
    pub label: String,
    /// What a pointer resting on the row reads, empty where the label says everything.
    pub hover: String,
}

impl PlayerEventRow {
    fn of(event: &PlayerEvent) -> Self {
        let at = event.clock.seconds();
        let row = |mark: PlayerEventMark, label: std::borrow::Cow<'_, str>| Self {
            at,
            mark,
            label: label.into_owned(),
            hover: String::new(),
        };
        let consumable_mark = |icon_key: &Option<String>| PlayerEventMark::Consumable { icon_key: icon_key.clone() };

        match &event.kind {
            PlayerEventKind::ConsumableUsed { consumable } => row(
                consumable_mark(&consumable.icon_key),
                t!("ui-renderer-player_event-consumable", consumable = consumable.name.clone()),
            ),
            PlayerEventKind::SupportSent { consumable, to } => row(
                consumable_mark(&consumable.icon_key),
                t!(
                    "ui-renderer-player_event-support_sent",
                    consumable = consumable.name.clone(),
                    ship = to.ship_name.clone(),
                    player = to.player_name.clone()
                ),
            ),
            PlayerEventKind::SupportReceived { consumable, from } => row(
                consumable_mark(&consumable.icon_key),
                t!(
                    "ui-renderer-player_event-support_received",
                    consumable = consumable.name.clone(),
                    ship = from.ship_name.clone(),
                    player = from.player_name.clone()
                ),
            ),
            PlayerEventKind::Kill { victim } => row(
                PlayerEventMark::Kill,
                t!(
                    "ui-renderer-player_event-kill",
                    ship = victim.ship_name.clone(),
                    player = victim.player_name.clone()
                ),
            ),
            PlayerEventKind::Death { killer: Some(killer) } => row(
                PlayerEventMark::Death,
                t!(
                    "ui-renderer-player_event-death",
                    ship = killer.ship_name.clone(),
                    player = killer.player_name.clone()
                ),
            ),
            PlayerEventKind::Death { killer: None } => {
                row(PlayerEventMark::Death, t!("ui-renderer-player_event-death_unattributed"))
            }
            PlayerEventKind::HeavyDamage { lost, percent_lost, health_left, max_health } => Self {
                hover: t!(
                    "ui-renderer-player_event-health_left",
                    left = format!("{health_left:.0}"),
                    max = format!("{max_health:.0}")
                )
                .into_owned(),
                ..row(
                    PlayerEventMark::Damage,
                    t!(
                        "ui-renderer-player_event-heavy_damage",
                        hp = format!("{lost:.0}"),
                        percent = format!("{:.0}", percent_lost * 100.0)
                    ),
                )
            },
            PlayerEventKind::CapEntered { cap_label, .. } => {
                row(PlayerEventMark::Capture, t!("ui-renderer-player_event-cap_entered", cap = cap_label.clone()))
            }
            PlayerEventKind::CapCaptured { cap_label, .. } => {
                row(PlayerEventMark::Capture, t!("ui-renderer-player_event-cap_captured", cap = cap_label.clone()))
            }
        }
    }
}

impl Default for BattleEvents {
    fn default() -> Self {
        Self::new()
    }
}
