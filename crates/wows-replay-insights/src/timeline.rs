//! Battle timeline events derived from a replay: what happened, and when.
//!
//! Lives here rather than in the app so the event list and the
//! previous/next-event controls read the same events.

use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use thiserror::Error;
use wows_battle_world::scan::WorldScanCollector;
use wows_battle_world::scan::scan_replay_world;
use wows_battle_world::view::BattleView;
use wows_core::pseudonym;
use wows_replays::ReplayFile;
use wows_replays::analyzer::battle_controller::state::ActiveConsumable;
use wows_replays::analyzer::decoder::Consumable;
use wows_replays::game_constants::GameConstants;
use wows_replays::packet2::Packet;
use wows_replays::types::ElapsedClock;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_types::ConsumableUsageParams;
use wowsunpack::game_types::TeamId;
use wowsunpack::recognized::Recognized;

use crate::consumable_label::consumable_display_name;
use crate::player_events::OtherShip;
use crate::player_events::PlayerEventKind;
use crate::player_events::PlayerEvents;
use crate::player_events::PlayerEventsBuilder;
use crate::player_events::UsedConsumable;

use wows_replays::analyzer::battle_controller::state::CapturePointState;
use wows_replays::analyzer::battle_controller::state::ControlPointType;
use wows_replays::analyzer::battle_controller::state::ResolvedShotHit;

#[derive(Clone, Debug)]
pub enum TimelineEventKind {
    HealthLost {
        ship_name: String,
        player_name: String,
        team: TeamId,
        percent_lost: f32,
        old_hp: f32,
        new_hp: f32,
        max_hp: f32,
    },
    Death {
        ship_name: String,
        player_name: String,
        team: TeamId,
        /// `None` when no known player's ship is responsible, such as a sea mine.
        killer: Option<DeathKiller>,
    },
    CapContested {
        cap_label: String,
        cap_index: usize,
        owner_team: Option<TeamId>,
    },
    CapFlipped {
        cap_label: String,
        cap_index: usize,
        capturer_team: TeamId,
    },
    CapBeingCaptured {
        cap_label: String,
        cap_index: usize,
        capturer_team: TeamId,
    },
    RadarUsed {
        ship_name: String,
        player_name: String,
        team: TeamId,
    },
    /// A ship sent a support consumable to another ship.
    SupportConsumableUsed {
        ship_name: String,
        player_name: String,
        team: TeamId,
        consumable_name: String,
        target_ship_name: String,
        target_player_name: String,
    },
    AdvantageChanged {
        label: String,
        is_friendly: bool,
    },
    Disconnected {
        ship_name: String,
        player_name: String,
        team: TeamId,
    },
}

impl TimelineEventKind {
    /// Replaces every player name with its pseudonym.
    pub fn anonymize(&mut self) {
        match self {
            Self::HealthLost { player_name, .. }
            | Self::RadarUsed { player_name, .. }
            | Self::Disconnected { player_name, .. } => anonymize_name(player_name),
            Self::SupportConsumableUsed { player_name, target_player_name, .. } => {
                anonymize_name(player_name);
                anonymize_name(target_player_name);
            }
            Self::Death { player_name, killer, .. } => {
                anonymize_name(player_name);
                if let Some(killer) = killer {
                    anonymize_name(&mut killer.player_name);
                }
            }
            // Captures and the advantage name no player.
            Self::CapContested { .. }
            | Self::CapFlipped { .. }
            | Self::CapBeingCaptured { .. }
            | Self::AdvantageChanged { .. } => {}
        }
    }
}

/// The player whose ship destroyed another.
#[derive(Clone, Debug)]
pub struct DeathKiller {
    pub ship_name: String,
    pub player_name: String,
}

#[derive(Clone, Debug)]
pub struct TimelineEvent {
    pub clock: ElapsedClock,
    pub kind: TimelineEventKind,
}
/// Health snapshot for a ship entity at a point in time.
#[derive(Clone, Debug)]
pub struct HealthSnapshot {
    pub health: f32,
    pub max_health: f32,
}

/// Pre-extracted shot hit for a target ship (full replay).
#[derive(Clone, Debug)]
pub struct PreExtractedHit {
    pub clock: GameClock,
    pub hit: ResolvedShotHit,
}

/// Per-ship shot timeline, pre-computed from the full replay.
#[derive(Clone, Debug)]
pub struct ShipShotTimeline {
    pub hits: Vec<PreExtractedHit>,
    /// Health over time, keyed by GameClock. BTreeMap allows efficient
    /// lookup of health at any game clock via range queries.
    pub health_history: std::collections::BTreeMap<GameClock, HealthSnapshot>,
    /// The hull module the ship was fitted with, as its ship config names it. `None` when the
    /// replay recorded no config for it.
    pub hull: Option<GameParamId>,
}

/// Capture points use a negative team id to mean "no team holds this".
fn cap_team(raw: i64) -> Option<TeamId> {
    (raw >= 0).then(|| TeamId::new(raw))
}

/// A zone's letter, or a flag for a team's base.
fn cap_label(cap: &CapturePointState) -> String {
    let is_base = cap
        .control_point_type
        .as_ref()
        .and_then(|r| r.known().copied())
        .map(|t| matches!(t, ControlPointType::Base | ControlPointType::BaseWithPoints | ControlPointType::MegaBase))
        .unwrap_or(false);
    if is_base { "\u{2691}".to_string() } else { ((b'A' + cap.index as u8) as char).to_string() }
}

/// An unknown player's empty name stays empty.
fn anonymize_name(name: &mut String) {
    if !name.is_empty() {
        *name = pseudonym::player_name(name);
    }
}

pub fn format_timeline_event(event: &TimelineEvent) -> String {
    let mins = event.clock.seconds() as u32 / 60;
    let secs = event.clock.seconds() as u32 % 60;
    let time = format!("{:02}:{:02}", mins, secs);
    let desc = match &event.kind {
        TimelineEventKind::HealthLost { ship_name, player_name, percent_lost, old_hp, new_hp, max_hp, .. } => {
            format!(
                "{} ({}) -{}% HP ({:.0}/{:.0} -> {:.0}/{:.0})",
                ship_name,
                player_name,
                (percent_lost * 100.0) as u32,
                old_hp,
                max_hp,
                new_hp,
                max_hp
            )
        }
        TimelineEventKind::Death { ship_name, player_name, killer, .. } => match killer {
            Some(killer) => {
                format!("{} ({}) destroyed by {} ({})", ship_name, player_name, killer.ship_name, killer.player_name)
            }
            None => format!("{} ({}) destroyed", ship_name, player_name),
        },
        TimelineEventKind::CapContested { cap_label, .. } => format!("{} contested", cap_label),
        TimelineEventKind::CapFlipped { cap_label, .. } => format!("{} captured", cap_label),
        TimelineEventKind::CapBeingCaptured { cap_label, .. } => format!("{} being captured", cap_label),
        TimelineEventKind::RadarUsed { ship_name, player_name, .. } => {
            format!("{} ({}) used radar", ship_name, player_name)
        }
        TimelineEventKind::SupportConsumableUsed {
            ship_name,
            player_name,
            consumable_name,
            target_ship_name,
            target_player_name,
            ..
        } => {
            format!("{ship_name} ({player_name}) sent {consumable_name} to {target_ship_name} ({target_player_name})")
        }
        TimelineEventKind::AdvantageChanged { label, .. } => label.clone(),
        TimelineEventKind::Disconnected { ship_name, player_name, .. } => {
            format!("{} ({}) disconnected", ship_name, player_name)
        }
    };
    format!("[{}] {}", time, desc)
}

/// Parse the entire replay and extract significant game events for the timeline.
/// Returns `(events, battle_start)` where `battle_start` is the absolute game clock
/// Result from the combined timeline + shot extraction pass.
#[derive(Clone, Debug)]
pub struct TimelineExtractionResult {
    pub events: Vec<TimelineEvent>,
    pub battle_start: GameClock,
    pub battle_end: Option<GameClock>,
    pub viewer_team: Option<TeamId>,
}

/// Failure reconstructing a replay from its raw bytes on the extraction thread.
#[derive(Debug, Error)]
pub enum TimelineExtractionError {
    #[error("failed to reconstruct the replay: {source}")]
    Reconstruction {
        #[source]
        source: wows_replays::ParseError,
    },
}

/// Lazy background-extraction state for the inspector's Match Timeline window.
#[derive(Debug)]
pub enum TimelineState {
    NotRequested,
    Extracting,
    Ready(Arc<TimelineExtractionResult>),
    Failed(TimelineExtractionError),
}

impl TimelineState {
    /// True only when no extraction has been requested yet. Guards against
    /// starting a second multi-second parse while one is already running, or
    /// re-parsing something already cached.
    pub fn should_start(&self) -> bool {
        matches!(self, TimelineState::NotRequested)
    }
}

struct TimelineEventsCollector<'a> {
    game_metadata: &'a GameMetadataProvider,
    events: Vec<TimelineEvent>,
    ship_names: HashMap<EntityId, String>,
    player_names: HashMap<EntityId, String>,
    teams: HashMap<EntityId, TeamId>,
    viewer_team: Option<TeamId>,
    players_populated: bool,
    health_windows: HashMap<EntityId, (GameClock, f32)>,
    health_histories: HashMap<EntityId, std::collections::BTreeMap<GameClock, HealthSnapshot>>,
    last_health: HashMap<EntityId, f32>,
    last_kill_count: usize,
    cap_prev_contested: HashMap<usize, bool>,
    cap_prev_team: HashMap<usize, Option<TeamId>>,
    cap_prev_invader_team: HashMap<usize, Option<TeamId>>,
    radar_counts: HashMap<EntityId, usize>,
    /// How many activations of each ship have been looked at for support uses.
    consumables_seen: HashMap<EntityId, usize>,
    players: PlayerEventsBuilder,
    prev_advantage: wows_core::advantage::TeamAdvantage,
    advantage_check_clock: GameClock,
    battle_start: GameClock,
    battle_end: Option<GameClock>,
}

impl<'a> TimelineEventsCollector<'a> {
    fn new(game_metadata: &'a GameMetadataProvider) -> Self {
        Self {
            game_metadata,
            events: Vec::new(),
            ship_names: HashMap::new(),
            player_names: HashMap::new(),
            teams: HashMap::new(),
            viewer_team: None,
            players_populated: false,
            health_windows: HashMap::new(),
            health_histories: HashMap::new(),
            last_health: HashMap::new(),
            last_kill_count: 0,
            cap_prev_contested: HashMap::new(),
            cap_prev_team: HashMap::new(),
            cap_prev_invader_team: HashMap::new(),
            radar_counts: HashMap::new(),
            consumables_seen: HashMap::new(),
            players: PlayerEventsBuilder::default(),
            prev_advantage: wows_core::advantage::TeamAdvantage::Even,
            advantage_check_clock: GameClock(0.0),
            battle_start: GameClock(0.0),
            battle_end: None,
        }
    }

    /// Records `activation` by `caster`: on the timeline when it was aimed at another player's
    /// ship, and among the caster's own events, and the target's, either way.
    fn record_activation(&mut self, caster: EntityId, activation: &ActiveConsumable, view: &BattleView<'_>) {
        let consumable = self.consumable_ability(caster, &activation.consumable, view);
        let target = match activation.usage_params {
            Some(ConsumableUsageParams::Entity { target_id, .. }) => u32::try_from(target_id).ok().map(EntityId::from),
            _ => None,
        };
        let clock = activation.activated_at;
        let Some(target) = target else {
            self.players.push(caster, clock, PlayerEventKind::ConsumableUsed { consumable });
            return;
        };

        if let (Some(team), Some(ship_name), Some(player_name), Some(target_ship_name), Some(target_player_name)) = (
            self.teams.get(&caster).copied(),
            self.ship_names.get(&caster),
            self.player_names.get(&caster),
            self.ship_names.get(&target),
            self.player_names.get(&target),
        ) {
            let kind = TimelineEventKind::SupportConsumableUsed {
                ship_name: ship_name.clone(),
                player_name: player_name.clone(),
                team,
                consumable_name: consumable.name.clone(),
                target_ship_name: target_ship_name.clone(),
                target_player_name: target_player_name.clone(),
            };
            self.events.push(TimelineEvent { clock: ElapsedClock(clock.seconds()), kind });
        }

        match (target != caster).then(|| self.other_ship(target).zip(self.other_ship(caster))).flatten() {
            Some((to, from)) => {
                let received = PlayerEventKind::SupportReceived { consumable: consumable.clone(), from };
                self.players.push(target, clock, received);
                self.players.push(caster, clock, PlayerEventKind::SupportSent { consumable, to });
            }
            None => self.players.push(caster, clock, PlayerEventKind::ConsumableUsed { consumable }),
        }
    }

    /// `entity_id`'s ship and player, when it is a player's ship.
    fn other_ship(&self, entity_id: EntityId) -> Option<OtherShip> {
        Some(OtherShip {
            entity_id,
            ship_name: self.ship_names.get(&entity_id)?.clone(),
            player_name: self.player_names.get(&entity_id)?.clone(),
        })
    }

    /// The name `caster`'s fitted ability of this consumable type is shown under, and the
    /// ability its icon is found by; else the raw consumable type and no icon.
    fn consumable_ability(
        &self,
        caster: EntityId,
        consumable: &Recognized<Consumable>,
        view: &BattleView<'_>,
    ) -> UsedConsumable {
        let raw = match consumable {
            Recognized::Known(consumable) => consumable.name(),
            Recognized::Unknown(raw) => raw.as_str(),
        };
        let unnamed = || UsedConsumable { name: raw.to_owned(), icon_key: None };
        let Some(props) = view.vehicle_props(caster) else {
            return unnamed();
        };

        for ability_id in props.ship_config().abilities().iter().flatten() {
            let Some(param) = GameParamProvider::game_param_by_id(self.game_metadata, *ability_id) else {
                continue;
            };
            let Some(ability) = param.ability() else {
                continue;
            };
            if ability.categories().values().any(|category| category.consumable_type_raw() == raw) {
                return UsedConsumable {
                    name: consumable_display_name(param.name(), raw, self.game_metadata),
                    icon_key: Some(param.name().to_owned()),
                };
            }
        }

        unnamed()
    }
}

impl WorldScanCollector for TimelineEventsCollector<'_> {
    fn observe_pre(&mut self, packet: &Packet<'_, '_>, prev_clock: GameClock, view: &BattleView<'_>) {
        if packet.clock != prev_clock && prev_clock.seconds() > 0.0 {
            if !self.players_populated {
                let players = view.player_entities();
                if !players.is_empty() {
                    for (entity_id, player) in players {
                        // Without a translation, name the ship by its GameParam name.
                        let ship_name = self
                            .game_metadata
                            .localized_name_from_param(player.vehicle())
                            .unwrap_or_else(|| player.vehicle().name().to_string());
                        self.ship_names.insert(*entity_id, ship_name);
                        self.player_names.insert(*entity_id, player.initial_state().username().to_string());

                        let team = TeamId::new(player.initial_state().team_id());
                        self.teams.insert(*entity_id, team);

                        if player.relation().is_self() {
                            self.viewer_team = Some(team);
                        }
                    }
                    self.players_populated = true;
                }
            }

            let clock = prev_clock;

            for (entity_id, props) in view.vehicle_props_all() {
                let current_health = props.health();
                let Some(max_health) = props.max_health() else {
                    continue;
                };

                if let Some((window_start, health_at_start)) = self.health_windows.get_mut(&entity_id) {
                    if clock - *window_start >= 3.0 {
                        let loss = (*health_at_start - current_health) / max_health;
                        if loss > 0.25
                            && let Some(team) = self.teams.get(&entity_id).copied()
                        {
                            let sname = self.ship_names.get(&entity_id).cloned().unwrap_or_default();
                            let pname = self.player_names.get(&entity_id).cloned().unwrap_or_default();
                            self.events.push(TimelineEvent {
                                clock: ElapsedClock(clock.seconds()),
                                kind: TimelineEventKind::HealthLost {
                                    ship_name: sname,
                                    player_name: pname,
                                    team,
                                    percent_lost: loss,
                                    old_hp: *health_at_start,
                                    new_hp: current_health,
                                    max_hp: max_health,
                                },
                            });
                            let lost = *health_at_start - current_health;
                            self.players.push(
                                entity_id,
                                clock,
                                PlayerEventKind::HeavyDamage {
                                    lost,
                                    percent_lost: loss,
                                    health_left: current_health,
                                    max_health,
                                },
                            );
                        }
                        *window_start = clock;
                        *health_at_start = current_health;
                    }
                } else if props.is_alive() {
                    self.health_windows.insert(entity_id, (clock, current_health));
                }
            }

            let kills = view.kills();
            if kills.len() > self.last_kill_count {
                for kill in &kills[self.last_kill_count..] {
                    let Some(team) = self.teams.get(&kill.victim).copied() else {
                        continue;
                    };
                    let victim_ship = self.ship_names.get(&kill.victim).cloned().unwrap_or_default();
                    let victim_player = self.player_names.get(&kill.victim).cloned().unwrap_or_default();
                    let killer = kill.killer.and_then(|killer| {
                        Some(DeathKiller {
                            ship_name: self.ship_names.get(&killer)?.clone(),
                            player_name: self.player_names.get(&killer)?.clone(),
                        })
                    });
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(kill.clock.seconds()),
                        kind: TimelineEventKind::Death {
                            ship_name: victim_ship,
                            player_name: victim_player,
                            team,
                            killer,
                        },
                    });
                    let killer = kill.killer.and_then(|killer| self.other_ship(killer));
                    if let Some(killer) = &killer
                        && let Some(victim) = self.other_ship(kill.victim)
                    {
                        self.players.push(killer.entity_id, kill.clock, PlayerEventKind::Kill { victim });
                    }
                    self.players.push(kill.victim, kill.clock, PlayerEventKind::Death { killer });
                }
                self.last_kill_count = kills.len();
            }

            let caps = view.capture_points();
            for cap in &caps {
                let cap_idx = cap.index;
                let cap_label = cap_label(cap);

                let prev_contested = self.cap_prev_contested.get(&cap_idx).copied().unwrap_or(false);
                if cap.both_inside && !prev_contested {
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(clock.seconds()),
                        kind: TimelineEventKind::CapContested {
                            cap_label: cap_label.clone(),
                            cap_index: cap_idx,
                            owner_team: cap_team(cap.team_id),
                        },
                    });
                }
                self.cap_prev_contested.insert(cap_idx, cap.both_inside);

                let prev_invader = self.cap_prev_invader_team.get(&cap_idx).copied().flatten();
                if let Some(capturer_team) = cap_team(cap.invader_team)
                    && prev_invader.is_none()
                    && !cap.both_inside
                {
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(clock.seconds()),
                        kind: TimelineEventKind::CapBeingCaptured {
                            cap_label: cap_label.clone(),
                            cap_index: cap_idx,
                            capturer_team,
                        },
                    });
                }
                self.cap_prev_invader_team.insert(cap_idx, cap_team(cap.invader_team));

                let current_team = cap_team(cap.team_id);
                if let Some(&prev_team) = self.cap_prev_team.get(&cap_idx)
                    && current_team != prev_team
                    && let Some(capturer_team) = current_team
                {
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(clock.seconds()),
                        kind: TimelineEventKind::CapFlipped { cap_label, cap_index: cap_idx, capturer_team },
                    });
                }
                self.cap_prev_team.insert(cap_idx, current_team);
            }

            let positions = view.positions();
            let ships: Vec<(EntityId, TeamId, f32, f32)> = view
                .vehicle_props_all()
                .into_iter()
                .filter(|(_, props)| props.is_alive())
                .filter_map(|(entity_id, _)| {
                    let team = self.teams.get(&entity_id).copied()?;
                    let at = positions.get(&entity_id)?.pos;
                    Some((entity_id, team, at.x, at.z))
                })
                .collect();
            self.players.observe_caps(clock, &caps, &ships, cap_label);

            for (entity_id, consumables) in view.active_consumables() {
                let radar_count =
                    consumables.iter().filter(|c| c.consumable == Recognized::Known(Consumable::Radar)).count();
                let prev_count = self.radar_counts.get(&entity_id).copied().unwrap_or(0);
                if radar_count > prev_count
                    && let Some(team) = self.teams.get(&entity_id).copied()
                {
                    let sname = self.ship_names.get(&entity_id).cloned().unwrap_or_default();
                    let pname = self.player_names.get(&entity_id).cloned().unwrap_or_default();
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(clock.seconds()),
                        kind: TimelineEventKind::RadarUsed { ship_name: sname, player_name: pname, team },
                    });
                }
                self.radar_counts.insert(entity_id, radar_count);

                // Activations are only ever appended, so the ones past the last count are new.
                let seen = self.consumables_seen.insert(entity_id, consumables.len()).unwrap_or(0);
                for activation in consumables.iter().skip(seen) {
                    self.record_activation(entity_id, activation, view);
                }
            }

            if clock - self.advantage_check_clock >= 3.0 && self.players_populated {
                use wows_core::advantage;
                use wows_core::advantage::ScoringParams;
                use wows_core::advantage::TeamAdvantage;
                use wows_core::advantage::TeamState;

                self.advantage_check_clock = clock;

                // Advantage is computed relative to the viewer's team, so there is nothing
                // meaningful to report until that team is known.
                let Some(viewer_team) = self.viewer_team else {
                    return;
                };
                let swap = viewer_team.raw() == 1;

                let players = view.player_entities();
                let all_vehicle_props = view.vehicle_props_all();

                let mut teams = [
                    TeamState {
                        score: 0,
                        uncontested_caps: 0,
                        total_hp: 0.0,
                        max_hp: 0.0,
                        ships_alive: 0,
                        ships_total: 0,
                        ships_known: 0,
                        destroyers: Default::default(),
                        cruisers: Default::default(),
                        battleships: Default::default(),
                        submarines: Default::default(),
                        carriers: Default::default(),
                    },
                    TeamState {
                        score: 0,
                        uncontested_caps: 0,
                        total_hp: 0.0,
                        max_hp: 0.0,
                        ships_alive: 0,
                        ships_total: 0,
                        ships_known: 0,
                        destroyers: Default::default(),
                        cruisers: Default::default(),
                        battleships: Default::default(),
                        submarines: Default::default(),
                        carriers: Default::default(),
                    },
                ];

                let scores = view.team_scores();
                if scores.len() >= 2 {
                    teams[0].score = scores[0].score;
                    teams[1].score = scores[1].score;
                }

                for cp in view.capture_points() {
                    if !cp.is_enabled || cp.has_invaders {
                        continue;
                    }
                    if cp.team_id == 0 {
                        teams[0].uncontested_caps += 1;
                    } else if cp.team_id == 1 {
                        teams[1].uncontested_caps += 1;
                    }
                }

                for (entity_id, player) in players {
                    let team = player.initial_state().team_id() as usize;
                    if team > 1 {
                        continue;
                    }
                    teams[team].ships_total += 1;
                    if let Some(props) = all_vehicle_props.get(entity_id) {
                        teams[team].ships_known += 1;
                        if let Some(max_health) = props.max_health() {
                            teams[team].max_hp += max_health;
                        }
                        if props.is_alive() {
                            teams[team].ships_alive += 1;
                            teams[team].total_hp += props.health();
                        }
                    }
                }

                let scoring = view
                    .scoring_rules()
                    .map(|r| ScoringParams {
                        team_win_score: r.team_win_score,
                        hold_reward: r.hold_reward,
                        hold_period: r.hold_period,
                    })
                    .unwrap_or(ScoringParams { team_win_score: 1000, hold_reward: 3, hold_period: 5.0 });

                let result = advantage::calculate_advantage(&teams[0], &teams[1], &scoring, view.time_left());

                let current = if swap {
                    match result.advantage {
                        TeamAdvantage::Team0(level) => TeamAdvantage::Team1(level),
                        TeamAdvantage::Team1(level) => TeamAdvantage::Team0(level),
                        other => other,
                    }
                } else {
                    result.advantage
                };

                if current != self.prev_advantage {
                    let level_label = |adv: &TeamAdvantage| -> Option<(&str, bool)> {
                        match adv {
                            TeamAdvantage::Team0(level) => Some((level.label(), true)),
                            TeamAdvantage::Team1(level) => Some((level.label(), false)),
                            TeamAdvantage::Even => None,
                        }
                    };

                    let label = match (level_label(&self.prev_advantage), level_label(&current)) {
                        (None, Some((new_label, _))) => {
                            format!("{} advantage gained", new_label)
                        }
                        (Some((old_label, _)), None) => {
                            format!("{} advantage lost", old_label)
                        }
                        (Some((_old_label, old_friendly)), Some((new_label, new_friendly)))
                            if old_friendly == new_friendly =>
                        {
                            let old_val = match &self.prev_advantage {
                                TeamAdvantage::Team0(l) | TeamAdvantage::Team1(l) => Some(*l),
                                _ => None,
                            };
                            let new_val = match &current {
                                TeamAdvantage::Team0(l) | TeamAdvantage::Team1(l) => Some(*l),
                                _ => None,
                            };
                            if let (Some(o), Some(n)) = (old_val, new_val) {
                                if (n as u8) < (o as u8) {
                                    format!("{} advantage gained", new_label)
                                } else {
                                    format!("Dropped to {} advantage", new_label)
                                }
                            } else {
                                format!("{} advantage", new_label)
                            }
                        }
                        (Some(_), Some((new_label, _))) => {
                            format!("{} advantage gained", new_label)
                        }
                        _ => String::new(),
                    };

                    if !label.is_empty() {
                        let is_friendly = match &current {
                            TeamAdvantage::Team0(_) => true,
                            TeamAdvantage::Team1(_) => false,
                            TeamAdvantage::Even => matches!(&self.prev_advantage, TeamAdvantage::Team1(_)),
                        };
                        self.events.push(TimelineEvent {
                            clock: ElapsedClock(clock.seconds()),
                            kind: TimelineEventKind::AdvantageChanged { label, is_friendly },
                        });
                    }
                    self.prev_advantage = current;
                }
            }
        }
    }

    fn observe(&mut self, packet: &Packet<'_, '_>, _prev_clock: GameClock, view: &BattleView<'_>) {
        for (entity_id, props) in view.vehicle_props_all() {
            let current_hp = props.health();
            let Some(max_hp) = props.max_health() else {
                continue;
            };
            let prev_hp = self.last_health.get(&entity_id).copied();
            if prev_hp.is_none() || (current_hp - prev_hp.unwrap()).abs() > 0.1 {
                self.last_health.insert(entity_id, current_hp);
                self.health_histories
                    .entry(entity_id)
                    .or_default()
                    .insert(packet.clock, HealthSnapshot { health: current_hp, max_health: max_hp });
            }
        }
    }

    fn finish(&mut self, view: &BattleView<'_>) {
        use wows_replays::analyzer::battle_controller::ConnectionChangeKind;
        for (entity_id, player) in view.player_entities() {
            for info in player.connection_change_info().iter() {
                if info.event_kind() == ConnectionChangeKind::Disconnected
                    && !info.had_death_event()
                    && let Some(team) = self.teams.get(entity_id).copied()
                {
                    let sname = self.ship_names.get(entity_id).cloned().unwrap_or_default();
                    let pname = self.player_names.get(entity_id).cloned().unwrap_or_default();
                    self.events.push(TimelineEvent {
                        clock: ElapsedClock(info.at_game_duration().as_secs_f32()),
                        kind: TimelineEventKind::Disconnected { ship_name: sname, player_name: pname, team },
                    });
                }
            }
        }
        self.battle_start = view.battle_start_clock().unwrap_or(GameClock(0.0));
        self.battle_end = view.battle_end_clock();
    }
}

struct ShotTimelineCollector {
    timelines: HashMap<EntityId, ShipShotTimeline>,
    /// Each ship's hull module, read once the battle has been walked, when every config has
    /// arrived.
    hulls: HashMap<EntityId, GameParamId>,
}

impl ShotTimelineCollector {
    fn new() -> Self {
        Self { timelines: HashMap::new(), hulls: HashMap::new() }
    }
}

impl WorldScanCollector for ShotTimelineCollector {
    fn observe(&mut self, _packet: &Packet<'_, '_>, _prev_clock: GameClock, view: &BattleView<'_>) {
        for hit in view.shot_hits() {
            if let Some(timeline) = self.timelines.get_mut(&hit.victim_entity_id) {
                timeline.hits.push(PreExtractedHit { clock: hit.clock, hit: hit.clone() });
            } else {
                let mut tl = ShipShotTimeline {
                    hits: Vec::with_capacity(100),
                    health_history: std::collections::BTreeMap::new(),
                    hull: None,
                };
                tl.hits.push(PreExtractedHit { clock: hit.clock, hit: hit.clone() });
                self.timelines.insert(hit.victim_entity_id, tl);
            }
        }
    }

    fn finish(&mut self, view: &BattleView<'_>) {
        self.hulls = view
            .vehicle_props_all()
            .into_iter()
            .filter_map(|(entity_id, props)| Some((entity_id, props.ship_config().hull()?)))
            .collect();
    }
}

/// What the renderer's walk of a replay reads: the timeline, the hits each ship took, and each
/// player's own events.
#[derive(Clone, Debug)]
pub struct BattleScan {
    pub timeline: TimelineExtractionResult,
    pub shots: HashMap<EntityId, ShipShotTimeline>,
    pub players: PlayerEvents,
}

pub fn extract_timeline_and_shots(
    replay_file: &ReplayFile,
    game_metadata: &GameMetadataProvider,
    game_constants: Option<&GameConstants>,
) -> BattleScan {
    let replay_version = Version::from_client_exe(&replay_file.meta.clientVersionFromExe);
    let mut timeline_col = TimelineEventsCollector::new(game_metadata);
    let mut shot_col = ShotTimelineCollector::new();

    {
        let cols: &mut [&mut dyn WorldScanCollector] = &mut [&mut timeline_col, &mut shot_col];
        scan_replay_world(
            &replay_file.meta,
            game_metadata,
            game_constants.unwrap_or(&*wows_replays::game_constants::DEFAULT_GAME_CONSTANTS),
            replay_version,
            replay_file,
            cols,
        );
    }

    let health_histories = std::mem::take(&mut timeline_col.health_histories);
    let (timeline, players) = finish_timeline_collector(timeline_col);

    for (eid, hh) in &health_histories {
        shot_col.timelines.entry(*eid).or_insert_with(|| ShipShotTimeline {
            hits: Vec::new(),
            health_history: hh.clone(),
            hull: None,
        });
        if let Some(tl) = shot_col.timelines.get_mut(eid)
            && tl.health_history.is_empty()
        {
            tl.health_history = hh.clone();
        }
    }
    for (eid, timeline) in &mut shot_col.timelines {
        timeline.hull = shot_col.hulls.get(eid).copied();
    }

    tracing::info!(
        "extract_timeline_and_shots: {} ships, {} total hits",
        shot_col.timelines.len(),
        shot_col.timelines.values().map(|t| t.hits.len()).sum::<usize>(),
    );

    BattleScan { timeline, shots: shot_col.timelines, players }
}

fn finish_timeline_collector(mut col: TimelineEventsCollector<'_>) -> (TimelineExtractionResult, PlayerEvents) {
    let battle_start = col.battle_start;
    for event in &mut col.events {
        let abs = GameClock(event.clock.seconds());
        event.clock = abs.to_elapsed(battle_start);
    }
    col.events.sort_by_key(|a| a.clock);
    let timeline = TimelineExtractionResult {
        events: col.events,
        battle_start,
        battle_end: col.battle_end,
        viewer_team: col.viewer_team,
    };
    (timeline, col.players.finish(battle_start))
}

/// Scan `replay_file` for timeline events only, skipping the per-ship shot
/// collection that the renderer needs but the inspector does not.
pub fn extract_timeline_events(
    replay_file: &ReplayFile,
    game_metadata: &GameMetadataProvider,
    game_constants: Option<&GameConstants>,
) -> TimelineExtractionResult {
    let replay_version = Version::from_client_exe(&replay_file.meta.clientVersionFromExe);
    let mut timeline_col = TimelineEventsCollector::new(game_metadata);

    {
        let cols: &mut [&mut dyn WorldScanCollector] = &mut [&mut timeline_col];
        scan_replay_world(
            &replay_file.meta,
            game_metadata,
            game_constants.unwrap_or(&*wows_replays::game_constants::DEFAULT_GAME_CONSTANTS),
            replay_version,
            replay_file,
            cols,
        );
    }

    finish_timeline_collector(timeline_col).0
}

/// Identity used to recognise the same real-world event seen by two clients.
/// Clocks are bucketed to whole seconds because two recordings of one battle
/// time the same moment slightly differently.
fn dedup_key(event: &TimelineEvent) -> (u8, String, i64) {
    let bucket = event.clock.seconds().round() as i64;
    match &event.kind {
        TimelineEventKind::HealthLost { ship_name, player_name, .. } => {
            (0, format!("{ship_name}/{player_name}"), bucket)
        }
        TimelineEventKind::Death { ship_name, player_name, .. } => (1, format!("{ship_name}/{player_name}"), bucket),
        TimelineEventKind::CapContested { cap_index, .. } => (2, cap_index.to_string(), bucket),
        TimelineEventKind::CapFlipped { cap_index, .. } => (3, cap_index.to_string(), bucket),
        TimelineEventKind::CapBeingCaptured { cap_index, .. } => (4, cap_index.to_string(), bucket),
        TimelineEventKind::RadarUsed { ship_name, player_name, .. } => {
            (5, format!("{ship_name}/{player_name}"), bucket)
        }
        TimelineEventKind::AdvantageChanged { label, .. } => (6, label.clone(), bucket),
        TimelineEventKind::Disconnected { ship_name, player_name, .. } => {
            (7, format!("{ship_name}/{player_name}"), bucket)
        }
        TimelineEventKind::SupportConsumableUsed { ship_name, player_name, target_ship_name, .. } => {
            (8, format!("{ship_name}/{player_name}->{target_ship_name}"), bucket)
        }
    }
}

/// Union the primary scan with alternate-perspective scans of the same battle.
///
/// The primary is inserted first and wins every collision, so its strings and
/// ordering stay authoritative. Alternate `AdvantageChanged` events are dropped
/// outright: the advantage calculation swaps team indices so index 0 is the
/// scanning client's team, and its label is baked from that perspective, so
/// keeping both streams would emit contradictory events at one timestamp.
pub fn merge_timelines(
    primary: TimelineExtractionResult,
    alts: Vec<TimelineExtractionResult>,
) -> TimelineExtractionResult {
    let TimelineExtractionResult { mut events, battle_start, battle_end, viewer_team } = primary;

    let mut seen: HashSet<(u8, String, i64)> = events.iter().map(dedup_key).collect();

    for alt in alts {
        for event in alt.events {
            if matches!(event.kind, TimelineEventKind::AdvantageChanged { .. }) {
                continue;
            }
            if seen.insert(dedup_key(&event)) {
                events.push(event);
            }
        }
    }

    events.sort_by_key(|a| a.clock);

    TimelineExtractionResult { events, battle_start, battle_end, viewer_team }
}
/// How many kinds of event there are, which is what a filter has a switch per.
pub const KIND_COUNT: usize = 9;

/// A stable index per kind, which is what keys a filter's switches.
pub fn kind_index(kind: &TimelineEventKind) -> usize {
    match kind {
        TimelineEventKind::HealthLost { .. } => 0,
        TimelineEventKind::Death { .. } => 1,
        TimelineEventKind::CapContested { .. } => 2,
        TimelineEventKind::CapFlipped { .. } => 3,
        TimelineEventKind::CapBeingCaptured { .. } => 4,
        TimelineEventKind::RadarUsed { .. } => 5,
        TimelineEventKind::AdvantageChanged { .. } => 6,
        TimelineEventKind::Disconnected { .. } => 7,
        TimelineEventKind::SupportConsumableUsed { .. } => 8,
    }
}

/// The translation key naming the kind at `index`.
pub fn kind_label_key(index: usize) -> &'static str {
    match index {
        0 => "ui-replay-timeline_kind_health_lost",
        1 => "ui-replay-timeline_kind_death",
        2 => "ui-replay-timeline_kind_cap_contested",
        3 => "ui-replay-timeline_kind_cap_flipped",
        4 => "ui-replay-timeline_kind_cap_being_captured",
        5 => "ui-replay-timeline_kind_radar",
        6 => "ui-replay-timeline_kind_advantage",
        7 => "ui-replay-timeline_kind_disconnected",
        _ => "ui-replay-timeline_kind_support_consumable",
    }
}

/// The pieces of text a search looks through. Kinds with fewer leave the rest empty.
pub fn searchable_text(kind: &TimelineEventKind) -> [&str; 5] {
    match kind {
        TimelineEventKind::HealthLost { ship_name, player_name, .. }
        | TimelineEventKind::Death { ship_name, player_name, .. }
        | TimelineEventKind::RadarUsed { ship_name, player_name, .. }
        | TimelineEventKind::Disconnected { ship_name, player_name, .. } => [ship_name, player_name, "", "", ""],
        TimelineEventKind::SupportConsumableUsed {
            ship_name,
            player_name,
            consumable_name,
            target_ship_name,
            target_player_name,
            ..
        } => [ship_name, player_name, consumable_name, target_ship_name, target_player_name],
        TimelineEventKind::CapContested { cap_label, .. }
        | TimelineEventKind::CapFlipped { cap_label, .. }
        | TimelineEventKind::CapBeingCaptured { cap_label, .. } => [cap_label, "", "", "", ""],
        TimelineEventKind::AdvantageChanged { label, .. } => [label, "", "", "", ""],
    }
}

/// Which events a reader is looking at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineFilter {
    pub kinds: [bool; KIND_COUNT],
    pub search: String,
}

impl Default for TimelineFilter {
    fn default() -> Self {
        Self { kinds: [true; KIND_COUNT], search: String::new() }
    }
}

impl TimelineFilter {
    pub fn matches(&self, event: &TimelineEvent) -> bool {
        if !self.kinds[kind_index(&event.kind)] {
            return false;
        }
        if self.search.is_empty() {
            return true;
        }
        let needle = self.search.to_lowercase();
        searchable_text(&event.kind).iter().any(|text| text.to_lowercase().contains(&needle))
    }
}

/// Whose event a row is, which is what decides the colour each front end
/// paints it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventTone {
    Friendly,
    Enemy,
    Neutral,
}

/// Whose event this is, from the viewer's side.
///
/// Without a known viewer team every ship reads as an opponent, which is the
/// safer default: it never claims an enemy is an ally.
pub fn row_tone(kind: &TimelineEventKind, viewer_team: Option<TeamId>) -> EventTone {
    let side = |team: TeamId| match viewer_team {
        Some(viewer) if viewer == team => EventTone::Friendly,
        _ => EventTone::Enemy,
    };
    match kind {
        TimelineEventKind::HealthLost { team, .. }
        | TimelineEventKind::Death { team, .. }
        | TimelineEventKind::RadarUsed { team, .. }
        | TimelineEventKind::SupportConsumableUsed { team, .. }
        | TimelineEventKind::Disconnected { team, .. } => side(*team),
        TimelineEventKind::CapFlipped { capturer_team, .. }
        | TimelineEventKind::CapBeingCaptured { capturer_team, .. } => side(*capturer_team),
        TimelineEventKind::CapContested { owner_team, .. } => owner_team.map(side).unwrap_or(EventTone::Neutral),
        // Advantage events are viewer-relative and carry no absolute team.
        TimelineEventKind::AdvantageChanged { is_friendly, .. } => {
            if *is_friendly {
                EventTone::Friendly
            } else {
                EventTone::Enemy
            }
        }
    }
}

/// What a row says, and what a pointer resting on it says. The hover is empty
/// where the row already says everything.
pub fn row_text(kind: &TimelineEventKind) -> (String, String) {
    match kind {
        TimelineEventKind::HealthLost { ship_name, player_name, percent_lost, old_hp, new_hp, max_hp, .. } => (
            format!("{} -{}% HP", ship_name, (percent_lost * 100.0) as u32),
            format!("{} ({})\n{:.0}/{:.0} -> {:.0}/{:.0} HP", ship_name, player_name, old_hp, max_hp, new_hp, max_hp),
        ),
        TimelineEventKind::Death { ship_name, player_name, killer, .. } => {
            let hover = match killer {
                Some(killer) => {
                    format!("{} ({})\nKilled by {} ({})", ship_name, player_name, killer.ship_name, killer.player_name)
                }
                None => format!("{} ({})", ship_name, player_name),
            };
            (format!("{} destroyed", ship_name), hover)
        }
        TimelineEventKind::CapContested { cap_label, .. } => (format!("{} contested", cap_label), String::new()),
        TimelineEventKind::CapFlipped { cap_label, .. } => (format!("{} captured", cap_label), String::new()),
        TimelineEventKind::CapBeingCaptured { cap_label, .. } => {
            (format!("{} being captured", cap_label), String::new())
        }
        TimelineEventKind::RadarUsed { ship_name, player_name, .. } => {
            (format!("{} used radar", ship_name), format!("{} ({})", ship_name, player_name))
        }
        TimelineEventKind::AdvantageChanged { label, .. } => (label.clone(), String::new()),
        TimelineEventKind::Disconnected { ship_name, player_name, .. } => {
            (format!("{} disconnected", ship_name), format!("{} ({})", ship_name, player_name))
        }
        TimelineEventKind::SupportConsumableUsed {
            ship_name,
            player_name,
            consumable_name,
            target_ship_name,
            target_player_name,
            ..
        } => (
            format!("{ship_name} sent {consumable_name} to {target_ship_name}"),
            format!("{ship_name} ({player_name})\n{target_ship_name} ({target_player_name})"),
        ),
    }
}

#[cfg(test)]
mod merge_tests {
    use super::*;

    fn death(secs: f32, ship: &str, team: i64) -> TimelineEvent {
        TimelineEvent {
            clock: ElapsedClock(secs),
            kind: TimelineEventKind::Death {
                ship_name: ship.to_owned(),
                player_name: "p".to_owned(),
                team: TeamId::new(team),
                killer: None,
            },
        }
    }

    fn advantage(secs: f32, label: &str) -> TimelineEvent {
        TimelineEvent {
            clock: ElapsedClock(secs),
            kind: TimelineEventKind::AdvantageChanged { label: label.to_owned(), is_friendly: true },
        }
    }

    fn result(events: Vec<TimelineEvent>, viewer_team: i64) -> TimelineExtractionResult {
        TimelineExtractionResult {
            events,
            battle_start: GameClock(0.0),
            battle_end: None,
            viewer_team: Some(TeamId::new(viewer_team)),
        }
    }

    #[test]
    fn identical_events_from_both_perspectives_collapse_to_one() {
        let merged = merge_timelines(
            result(vec![death(100.0, "Yamato", 1)], 0),
            vec![result(vec![death(100.0, "Yamato", 1)], 1)],
        );
        assert_eq!(merged.events.len(), 1);
    }

    #[test]
    fn near_simultaneous_duplicates_collapse_but_distinct_ones_do_not() {
        // Two clients time the same kill slightly differently; 0.4s apart is
        // the same event, 2.0s apart is not.
        let merged = merge_timelines(
            result(vec![death(100.0, "Yamato", 1)], 0),
            vec![result(vec![death(100.4, "Yamato", 1), death(102.0, "Yamato", 1)], 1)],
        );
        assert_eq!(merged.events.len(), 2);
    }

    #[test]
    fn events_only_the_alt_saw_are_kept() {
        let merged = merge_timelines(
            result(vec![death(100.0, "Yamato", 1)], 0),
            vec![result(vec![death(150.0, "Gearing", 0)], 1)],
        );
        assert_eq!(merged.events.len(), 2);
    }

    #[test]
    fn alt_advantage_events_are_dropped() {
        // Advantage is computed relative to the scanning client, so the alt's
        // stream would contradict the primary's at the same timestamps.
        let merged = merge_timelines(
            result(vec![advantage(100.0, "Major advantage gained")], 0),
            vec![result(vec![advantage(100.0, "Dropped to Major advantage")], 1)],
        );
        assert_eq!(merged.events.len(), 1);
        match &merged.events[0].kind {
            TimelineEventKind::AdvantageChanged { label, .. } => {
                assert_eq!(label, "Major advantage gained");
            }
            other => panic!("expected AdvantageChanged, got {other:?}"),
        }
    }

    #[test]
    fn output_is_sorted_by_clock() {
        let merged = merge_timelines(
            result(vec![death(300.0, "A", 0)], 0),
            vec![result(vec![death(100.0, "B", 1), death(200.0, "C", 1)], 1)],
        );
        let clocks: Vec<f32> = merged.events.iter().map(|e| e.clock.seconds()).collect();
        assert_eq!(clocks, vec![100.0, 200.0, 300.0]);
    }

    #[test]
    fn primary_viewer_team_is_preserved() {
        let merged = merge_timelines(result(vec![], 0), vec![result(vec![], 1)]);
        assert_eq!(merged.viewer_team, Some(TeamId::new(0)));
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;

    fn ready_state() -> TimelineState {
        TimelineState::Ready(Arc::new(TimelineExtractionResult {
            events: Vec::new(),
            battle_start: GameClock(0.0),
            battle_end: None,
            viewer_team: None,
        }))
    }

    fn failed_state() -> TimelineState {
        TimelineState::Failed(TimelineExtractionError::Reconstruction {
            source: wows_replays::ParseError::IncompleteReplay,
        })
    }

    #[test]
    fn should_start_only_when_not_requested() {
        assert!(TimelineState::NotRequested.should_start());
        assert!(!TimelineState::Extracting.should_start());
        assert!(!ready_state().should_start());
        assert!(!failed_state().should_start());
    }
}

impl ShipShotTimeline {
    /// The hits this ship had taken by `clock`.
    ///
    /// The scan that fills a timeline walks the battle forwards, so the hits
    /// are in clock order and the answer is a prefix of them.
    pub fn hits_through(&self, clock: GameClock) -> &[PreExtractedHit] {
        let taken = self.hits.partition_point(|hit| hit.clock.seconds() <= clock.seconds());
        &self.hits[..taken]
    }

    /// The hits that landed between `after` and `clock`.
    ///
    /// What a viewport that has already drawn everything up to `after` needs,
    /// so a step forward costs the hits it gained rather than all of them.
    pub fn hits_between(&self, after: GameClock, clock: GameClock) -> &[PreExtractedHit] {
        let from = self.hits.partition_point(|hit| hit.clock.seconds() <= after.seconds());
        let to = self.hits.partition_point(|hit| hit.clock.seconds() <= clock.seconds());
        self.hits.get(from..to.max(from)).unwrap_or(&[])
    }

    /// What this ship's health was at `clock`.
    ///
    /// The last reading at or before it, because health is only recorded when
    /// it changes. `None` before the first reading, which is a ship that has
    /// not been seen yet.
    pub fn health_at(&self, clock: GameClock) -> Option<&HealthSnapshot> {
        self.health_history.range(..=clock).next_back().map(|(_, snapshot)| snapshot)
    }
}

#[cfg(test)]
mod shot_timeline_tests {
    use super::*;

    fn timeline() -> ShipShotTimeline {
        let mut health_history = std::collections::BTreeMap::new();
        health_history.insert(GameClock(10.0), HealthSnapshot { health: 15400.0, max_health: 15400.0 });
        health_history.insert(GameClock(40.0), HealthSnapshot { health: 10358.0, max_health: 15400.0 });
        ShipShotTimeline { hits: Vec::new(), health_history, hull: None }
    }

    /// Health reads the last value at or before the clock, because it is only
    /// recorded when it changes.
    #[test]
    fn health_holds_its_last_reading() {
        let timeline = timeline();
        assert!(timeline.health_at(GameClock(5.0)).is_none(), "before the ship was seen");
        assert_eq!(timeline.health_at(GameClock(10.0)).expect("a reading").health, 15400.0);
        assert_eq!(timeline.health_at(GameClock(39.0)).expect("a reading").health, 15400.0, "still the old one");
        assert_eq!(timeline.health_at(GameClock(40.0)).expect("a reading").health, 10358.0);
        assert_eq!(timeline.health_at(GameClock(600.0)).expect("a reading").health, 10358.0, "and it holds");
    }

    /// An empty timeline answers without reaching past its own end.
    #[test]
    fn an_empty_timeline_has_nothing_to_give() {
        let timeline = timeline();
        assert!(timeline.hits_through(GameClock(100.0)).is_empty());
        assert!(timeline.hits_between(GameClock(0.0), GameClock(100.0)).is_empty());
    }

    /// Asking for a window that runs backwards gives nothing rather than
    /// panicking on the slice.
    #[test]
    fn a_backwards_window_is_empty() {
        let timeline = timeline();
        assert!(timeline.hits_between(GameClock(90.0), GameClock(10.0)).is_empty());
    }
}
