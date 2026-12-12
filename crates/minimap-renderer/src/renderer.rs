use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use image::RgbaImage;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::AmmoType;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::Meters;
use wowsunpack::game_params::types::PlaneCategory;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_params::types::WorldDistance;

use wows_replays::analyzer::decoder::BattleStage;
use wows_replays::analyzer::decoder::BuoyancyState;
use wows_replays::analyzer::decoder::Recognized;
use wows_replays::analyzer::decoder::TorpedoData;
use wows_replays::analyzer::decoder::WeaponType;
use wowsunpack::game_types::BattleResult;
use wowsunpack::game_types::ConsumableUsageParams;
use wowsunpack::game_types::DamageStatCategory;
use wowsunpack::game_types::DamageStatWeapon;

use wows_battle_world::EntityTrack;
use wows_battle_world::PositionTimeline;
use wows_battle_world::SalvoFlightTimes;
use wows_battle_world::SampledPos;
use wows_battle_world::aim::AimCandidate;
use wows_battle_world::aim::infer_aim_target;
use wows_battle_world::components::BuffRecord;
use wows_battle_world::view::BattleView;
use wows_core::pseudonym;
use wows_replay_insights::build::ResolvedBuild;
use wows_replays::analyzer::battle_controller::ChatChannel;
use wows_replays::analyzer::battle_controller::ConnectionChangeKind;
use wows_replays::analyzer::battle_controller::GameMessage;
use wows_replays::analyzer::battle_controller::Player;
use wows_replays::analyzer::battle_controller::state::ActiveConsumable;
use wows_replays::analyzer::battle_controller::state::ConsumableInventory;
use wows_replays::analyzer::battle_controller::state::ControlPointType;
use wows_replays::analyzer::battle_controller::state::DeadShip;
use wows_replays::analyzer::battle_controller::state::KillRecord;
use wows_replays::analyzer::decoder::Consumable;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wows_replays::types::PlaneId;
use wows_replays::types::Relation;
use wows_replays::types::TeamId;
use wows_replays::types::TimeRemaining;
use wows_replays::types::WorldPos;

use crate::activity_feed;
use crate::assets::GameFonts;
use crate::draw_command::ActivityFeedEntry;
use crate::draw_command::ActivityFeedKind;
use crate::draw_command::AimTarget;
use crate::draw_command::AimWeapon;
use crate::draw_command::BatteryFraction;
use crate::draw_command::BuildingIconType;
use crate::draw_command::BuildingRelation;
use crate::draw_command::ChatEntry;
use crate::draw_command::ConsumableAvailability;
use crate::draw_command::DamageBreakdownEntry;
use crate::draw_command::DrawCommand;
use crate::draw_command::EndingBadge;
use crate::draw_command::FontHint;
use crate::draw_command::HitPoints;
use crate::draw_command::KillFeedArrival;
use crate::draw_command::KillFeedEntry;
use crate::draw_command::PingMarkArcs;
use crate::draw_command::RibbonCount;
use crate::draw_command::RosterBadge;
use crate::draw_command::RosterRow;
use crate::draw_command::RowShade;
use crate::draw_command::STATS_RIBBON_CELL_W;
use crate::draw_command::STATS_RIBBON_ROW_H;
use crate::draw_command::SUBMARINE_PALETTE;
use crate::draw_command::Seconds;
use crate::draw_command::SharedText;
use crate::draw_command::ShipConfigCircleKind;
use crate::draw_command::ShipVisibility;
use crate::draw_command::Sinking;
use crate::draw_command::SupportBuff;
use crate::draw_command::SupportPhase;
use crate::draw_command::TargetCertainty;
use crate::map_data;
use crate::shared_text::TextInterner;
use crate::timing::PlaybackRate;
use crate::trail::BakedTrails;
use crate::trail::hue_to_rgb;
use crate::transition;
use crate::transition::History;
use crate::transition::Lerp;
use crate::transition::Presence;
use crate::transition::RowPlace;
use crate::transition::Track;

use crate::HUD_HEIGHT;
use crate::MINIMAP_SIZE;
use crate::STATS_PANEL_WIDTH;

// How long various effects persist in game-seconds
const TRACER_LEN: f32 = 0.12; // fraction of total shot path length, at the largest caliber
// Caliber (mm) at or above which a tracer draws full length; smaller calibers scale down.
const MAX_TRACER_CALIBER_MM: f32 = 460.0;
// Floor on the caliber length ratio so small-caliber tracers stay visible.
const MIN_TRACER_LEN_RATIO: f32 = 0.3;
const KILL_FEED_DURATION: f32 = 10.0;

/// Gaps larger than this between consecutive samples imply a spotting break /
/// AOI exit, so we snap (hold nearest) instead of interpolating across them.
const MAX_SAMPLE_GAP: f32 = 2.0;

fn submarine_depth_meters(waterline: f32, state: Option<BuoyancyState>) -> Meters {
    let measured = waterline.abs();
    if measured.is_finite() && measured > 0.0 {
        return Meters::new(measured);
    }
    let depth = match state {
        Some(BuoyancyState::Periscope) => 6.0,
        Some(BuoyancyState::SemiDeepWater) => 30.0,
        Some(BuoyancyState::DeepWater | BuoyancyState::DeepWaterInvul) => 60.0,
        _ => 0.0,
    };
    Meters::new(depth)
}

/// Interpolate one sorted (clock, value) track at `clock`. Lerps the bracketing
/// pair when within `MAX_SAMPLE_GAP`; returns `None` outside the track's range,
/// or when the bracket gap exceeds the threshold (a spotting break) so the
/// caller can fall back to another source.
fn interp_track<T: Copy>(samples: &[(GameClock, T)], clock: GameClock, lerp: impl Fn(T, T, f32) -> T) -> Option<T> {
    if samples.is_empty() {
        return None;
    }
    if clock.0 < samples[0].0.0 || clock.0 > samples[samples.len() - 1].0.0 {
        return None;
    }
    let hi = samples.partition_point(|s| s.0.0 <= clock.0);
    if hi == 0 {
        return Some(samples[0].1);
    }
    let (ca, va) = samples[hi - 1];
    if clock.0 == ca.0 {
        return Some(va);
    }
    if hi >= samples.len() {
        return Some(va);
    }
    let (cb, vb) = samples[hi];
    let dt = cb.0 - ca.0;
    if dt <= 0.0 || dt > MAX_SAMPLE_GAP {
        return None;
    }
    let t = (clock.0 - ca.0) / dt;
    Some(lerp(va, vb, t))
}

/// Interpolate an entity's position, preferring the dense world track and
/// falling back to the sparse minimap track only where world coverage is absent
/// (e.g. a ship spotted by radar while outside the recording player's AOI).
pub(crate) fn interpolate_track(track: &EntityTrack, clock: GameClock) -> Option<SampledPos> {
    if let Some(w) = interp_track(&track.world, clock, |a, b, t| a.lerp(b, t)) {
        return Some(SampledPos::World(w));
    }
    if let Some(m) = interp_track(&track.minimap, clock, |a, b, t| a.lerp(b, t)) {
        return Some(SampledPos::Minimap(m));
    }
    None
}

/// Seconds a shell is in flight, used to pace its tracer along origin->target.
/// Prefer the server's authoritative time-to-impact; the muzzle-speed estimate
/// ignores drag deceleration and lands the tracer early at long range.
fn tracer_flight_duration(distance: f32, speed: f32, server_time_left: f32) -> f32 {
    if server_time_left > 0.0 {
        server_time_left
    } else if speed > 0.0 {
        distance / speed
    } else {
        3.0
    }
}

/// Resolve a salvo's tracer flight duration from learned impact times: pick the
/// same shooter's nearest-in-time salvo (exact match when this salvo itself
/// hit), else fall back to `fallback` (the serverTimeLeft/muzzle estimate).
pub(crate) fn resolve_salvo_flight(times: Option<&Vec<(GameClock, f32)>>, fired_at: GameClock, fallback: f32) -> f32 {
    let Some(list) = times else { return fallback };
    let mut best: Option<(f32, f32)> = None;
    for &(fa, fl) in list {
        let dt = (fa.0 - fired_at.0).abs();
        if best.map(|b| dt < b.0).unwrap_or(true) {
            best = Some((dt, fl));
        }
    }
    best.map(|b| b.1).unwrap_or(fallback)
}

// Visual constants
const SMOKE_COLOR: [u8; 3] = [200, 200, 200];
const SMOKE_ALPHA: f32 = 0.5;
const HP_BAR_FULL_COLOR: [u8; 3] = [0, 255, 0];
const HP_BAR_MID_COLOR: [u8; 3] = [255, 255, 0];
const HP_BAR_LOW_COLOR: [u8; 3] = [255, 0, 0];
const HP_BAR_BG_COLOR: [u8; 3] = [50, 50, 50];
const HP_BAR_BG_ALPHA: f32 = 0.7;
const UNDETECTED_OPACITY: f32 = 0.4;
const TEAM0_COLOR: [u8; 3] = [76, 232, 170]; // Green
const TEAM1_COLOR: [u8; 3] = [254, 77, 42]; // Red

/// Pure availability decision from observed facts. `Active` (while running, if
/// alive) takes precedence; otherwise `Ready` only when a charge remains AND
/// the consumable is not mid-reload; else `Unavailable` (reloading or empty).
fn availability_from(
    is_dead: bool,
    active_now: bool,
    reloading: bool,
    charge_remaining: bool,
) -> ConsumableAvailability {
    if !is_dead && active_now {
        ConsumableAvailability::Active
    } else if charge_remaining && !reloading {
        ConsumableAvailability::Ready
    } else {
        ConsumableAvailability::Unavailable
    }
}

fn is_heal_consumable(c: &Recognized<Consumable>) -> bool {
    matches!(c.known(), Some(Consumable::RepairParty) | Some(Consumable::RegenerateHealth))
}

/// HP span of the heal's bright region for an entity. While a heal is running
/// this is the restore still owed by the current activation
/// (`rate * work_time_left`), so the bright region's far edge (`current HP +
/// span`) holds at the activation's target HP as the ship heals up to it.
/// With no heal running it is a full charge's worth (`rate * work_time`) as a
/// preview. `rate = units + speed * max_health`. `None` when the ship has no
/// heal slot or the rate params are absent.
fn heal_bright_amount(
    active: &HashMap<EntityId, Vec<ActiveConsumable>>,
    inventories: &HashMap<EntityId, Vec<ConsumableInventory>>,
    entity_id: EntityId,
    clock: GameClock,
    max_health: f32,
) -> Option<f32> {
    let slot = inventories.get(&entity_id).into_iter().flatten().find(|s| is_heal_consumable(&s.consumable))?;
    let speed = slot.regen_hp_speed?;
    let units = slot.regen_hp_speed_units.unwrap_or(0.0);
    let rate = units + speed * max_health;
    let work_left = active
        .get(&entity_id)
        .into_iter()
        .flatten()
        .filter(|a| is_heal_consumable(&a.consumable))
        .filter_map(|a| a.ends_at())
        .map(|end| end - clock)
        .rfind(|t| *t > 0.0);
    Some((rate * work_left.unwrap_or(slot.work_time)).max(0.0))
}

/// Availability of the consumable(s) matched by `matches` for an entity,
/// estimating reload cooldown locally from the latest activation:
/// Active during work, Unavailable during the following reload_time window,
/// then Ready if a charge remains else Unavailable.
///
/// Reload is a local estimate (the server broadcasts only activation events,
/// not a cooldown countdown); it runs long for ships that refund consumables
/// early, until their next activation packet arrives.
fn consumable_availability(
    active: &HashMap<EntityId, Vec<ActiveConsumable>>,
    inventories: &HashMap<EntityId, Vec<ConsumableInventory>>,
    entity_id: EntityId,
    clock: GameClock,
    is_dead: bool,
    matches: impl Fn(&Recognized<Consumable>) -> bool,
) -> ConsumableAvailability {
    // Latest matching activation (the `active` list is appended chronologically).
    let last = active.get(&entity_id).into_iter().flatten().filter(|a| matches(&a.consumable)).last();
    let slot = inventories.get(&entity_id).into_iter().flatten().find(|s| matches(&s.consumable));
    let reload_time = slot.map(|s| s.reload_time).unwrap_or(0.0);
    let charge_remaining = slot.is_some_and(|s| {
        let r = s.charges_remaining();
        r.is_unlimited() || r.finite().is_some_and(|n| n > 0)
    });
    let (active_now, reloading) = match last {
        Some(a) => {
            // Without a duration the activation is the only time known, so
            // the reload is counted from it.
            let work_end = a.ends_at().unwrap_or(a.activated_at).seconds();
            let now = clock.seconds();
            (now < work_end, now >= work_end && now < work_end + reload_time)
        }
        None => (false, false),
    };
    availability_from(is_dead, active_now, reloading, charge_remaining)
}

/// Per-consumable radius circle color, with friendly/enemy variants.
fn consumable_radius_color(consumable: &Recognized<Consumable>, is_friendly: bool) -> [u8; 3] {
    match (consumable.known(), is_friendly) {
        (Some(Consumable::Radar), true) => [40, 80, 200],  // Dark blue
        (Some(Consumable::Radar), false) => [180, 40, 50], // Maroon
        (Some(Consumable::HydroacousticSearch), true) => [40, 180, 170], // Teal
        (Some(Consumable::HydroacousticSearch), false) => [200, 90, 30], // Dark orange
        (Some(Consumable::Hydrophone), true) => [70, 110, 180], // Slate blue
        (Some(Consumable::Hydrophone), false) => [170, 70, 50], // Rust
        (Some(Consumable::SubmarineSurveillance), true) => [60, 60, 190], // Indigo
        (Some(Consumable::SubmarineSurveillance), false) => [160, 30, 60], // Dark crimson
        (_, true) => TEAM0_COLOR,
        (_, false) => TEAM1_COLOR,
    }
}

/// A ship's selected weapon, as far as its armament colour goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Armament {
    /// Main battery, coloured by the loaded shell.
    MainBattery(AmmoType),
    Secondaries,
    Torpedoes,
    Planes,
    Pinger,
}

impl Armament {
    /// Single source of truth for the ship-name armament colour and the
    /// replay table's damage-type colours, so they cannot drift apart.
    pub fn color(&self) -> [u8; 3] {
        match self {
            Self::MainBattery(ammo) => ammo_type_color(ammo),
            Self::Secondaries => ammo_type_color(&AmmoType::HE),
            Self::Torpedoes => [100, 255, 160],
            Self::Planes => [200, 160, 255],
            Self::Pinger => [100, 220, 255],
        }
    }
}

/// Color for a shell ammo type, shared by the armament color and the
/// shell-tracer tip.
fn ammo_type_color(ammo: &AmmoType) -> [u8; 3] {
    match ammo {
        AmmoType::AP => [140, 200, 255],
        AmmoType::HE => [255, 180, 80],
        AmmoType::SAP => [255, 100, 100],
        AmmoType::Unknown(_) => [140, 200, 255],
    }
}

/// Map a `DamageStatWeapon` to a short display group label for stats breakdown.
pub fn weapon_group_label(weapon: &Recognized<DamageStatWeapon>) -> &'static str {
    match weapon.known() {
        Some(DamageStatWeapon::MainAp | DamageStatWeapon::MainAiAp) => "AP",
        Some(DamageStatWeapon::MainHe | DamageStatWeapon::MainAiHe) => "HE",
        Some(DamageStatWeapon::MainCs) => "SAP",
        Some(DamageStatWeapon::AtbaAp | DamageStatWeapon::AtbaHe | DamageStatWeapon::AtbaCs) => "SEC",
        Some(
            DamageStatWeapon::Torpedo
            | DamageStatWeapon::TorpedoAcc
            | DamageStatWeapon::TorpedoDeep
            | DamageStatWeapon::TorpedoAlter
            | DamageStatWeapon::TorpedoMag
            | DamageStatWeapon::TorpedoAccOff
            | DamageStatWeapon::TorpedoPhoton,
        ) => "TORP",
        Some(DamageStatWeapon::Burn) => "FIRE",
        Some(DamageStatWeapon::Flood) => "FLOOD",
        Some(
            DamageStatWeapon::BomberAp
            | DamageStatWeapon::BomberHe
            | DamageStatWeapon::SkipHe
            | DamageStatWeapon::SkipAp
            | DamageStatWeapon::BomberApAsup
            | DamageStatWeapon::BomberHeAsup
            | DamageStatWeapon::SkipHeAsup
            | DamageStatWeapon::SkipApAsup
            | DamageStatWeapon::BomberApAlter
            | DamageStatWeapon::BomberHeAlter
            | DamageStatWeapon::SkipHeAlter
            | DamageStatWeapon::SkipApAlter
            | DamageStatWeapon::BomberApTc
            | DamageStatWeapon::BomberHeTc
            | DamageStatWeapon::SkipHeTc
            | DamageStatWeapon::SkipApTc,
        ) => "BOMB",
        Some(
            DamageStatWeapon::RocketHe
            | DamageStatWeapon::RocketAp
            | DamageStatWeapon::RocketHeAsup
            | DamageStatWeapon::RocketApAsup
            | DamageStatWeapon::RocketHeAlter
            | DamageStatWeapon::RocketApAlter
            | DamageStatWeapon::RocketHeTc
            | DamageStatWeapon::RocketApTc,
        ) => "ROCKET",
        Some(
            DamageStatWeapon::DepthCharge
            | DamageStatWeapon::DepthChargeAsup
            | DamageStatWeapon::DepthChargeAlter
            | DamageStatWeapon::DepthChargeTc,
        ) => "DC",
        Some(DamageStatWeapon::Ram) => "RAM",
        Some(DamageStatWeapon::Missile) => "MISSILE",
        _ => "OTHER",
    }
}

// Re-export for backward compatibility — canonical definition is in config.rs
pub use crate::config::RenderOptions;

struct SquadronInfo {
    icon_base: String,
    icon_dir: &'static str,
    /// True for consumable-spawned planes (catapult fighters, spotter planes)
    is_consumable: bool,
}

/// What a ship's support consumable puts on the ship it is sent to.
struct SupportAbility {
    /// The ability's param name, which keys its consumable icon.
    icon_key: String,
    /// The buff it puts on another ship.
    buff: Option<GameParamId>,
    /// The buff it puts on the caster's own ship.
    buff_on_self: Option<GameParamId>,
}

/// A support consumable one ship sent to another, before it is paired with the
/// buff it put on the ship.
struct SentSupport {
    activated_at: GameClock,
    caster: EntityId,
    icon_key: String,
}

/// A support consumable one ship sent to another, as it stands at the frame's
/// clock.
struct Support {
    caster: EntityId,
    target: EntityId,
    activated_at: GameClock,
    icon_key: String,
    phase: SupportPhase,
}

impl Support {
    /// What is left of its buff: `None` for one with no time limit or one
    /// still on its way.
    fn remaining(&self) -> Option<Seconds> {
        match self.phase {
            SupportPhase::Timed { remaining, .. } => Some(remaining),
            SupportPhase::Delivery | SupportPhase::Unlimited => None,
        }
    }
}

/// What a ship's one map badge shows out of `supports`, all sent to that ship
/// in the order they were sent, and the supports working on the ship,
/// soonest-ending first.
///
/// The badge shows the support that ends soonest, as its arc is the next to
/// run out; a ship whose supports are all on their way shows the first sent.
/// `None` for no supports.
fn badge_supports(supports: &[Support]) -> Option<(&Support, Vec<&Support>)> {
    let ends_in = |support: &Support| match support.phase {
        SupportPhase::Timed { remaining, .. } => remaining.value(),
        SupportPhase::Unlimited | SupportPhase::Delivery => f32::INFINITY,
    };
    let mut active: Vec<&Support> = supports.iter().filter(|support| support.phase != SupportPhase::Delivery).collect();
    // Stable, so supports ending together keep the order they were sent in.
    active.sort_by(|left, right| ends_in(left).total_cmp(&ends_in(right)));
    let shown = active.first().copied().or_else(|| supports.first())?;

    Some((shown, active))
}

/// A submarine's sonar mark on a ship, as it stands at the frame's clock.
struct LivePingMark {
    target: EntityId,
    owner: EntityId,
    hits: u8,
    marked_at: GameClock,
    lifetime: Seconds,
    expires_at: GameClock,
    /// Where the ping came from, clockwise from the ship's bow.
    source_bearing: f32,
    color: [u8; 3],
}

/// How a live ship's icon was last drawn, for the fade when it sinks.
#[derive(Debug, Clone, Copy)]
struct ShipLook {
    color: Option<[u8; 3]>,
    visibility: ShipVisibility,
    opacity: f32,
}

/// Tells a roster badge apart from the others on its row from frame to frame.
#[derive(Debug, Clone, PartialEq)]
enum BadgeKey {
    Support { caster: EntityId, icon_key: SharedText },
    PingMark { color: [u8; 3] },
}

impl BadgeKey {
    fn of(badge: &RosterBadge) -> Self {
        match badge {
            RosterBadge::Support(support) => {
                Self::Support { caster: support.caster_id, icon_key: support.icon_key.clone() }
            }
            RosterBadge::PingMark { color, .. } => Self::PingMark { color: *color },
        }
    }
}

/// A consumable's icon key and what a hover over it reads, looked up once.
#[derive(Clone)]
struct ConsumableText {
    icon_key: SharedText,
    /// `None` when the game has no translation for it.
    name: Option<SharedText>,
    /// Empty when the game has no translation for it.
    description: SharedText,
}

/// What the renderer remembers between frames so that its commands carry the
/// state changes a rasterizer eases. Every change starts at the clock of the
/// first frame that drew it.
#[derive(Default)]
struct Animation {
    map_health: HashMap<EntityId, History<f32>>,
    roster_health: HashMap<EntityId, History<f32>>,
    roster_places: HashMap<EntityId, History<RowPlace>>,
    /// Roster rows the last frame drew alive.
    roster_alive: HashSet<EntityId>,
    roster_sunk: HashMap<EntityId, GameClock>,
    /// Consumables running in the last frame, by ship and icon.
    consumables_running: HashSet<(EntityId, SharedText)>,
    consumables_activated: HashMap<(EntityId, SharedText), GameClock>,
    /// Live ships the last frame drew.
    ships_drawn: HashMap<EntityId, ShipLook>,
    sinkings: HashMap<EntityId, Sinking>,
    /// The friendly and the enemy score.
    scores: [Option<History<f32>>; 2],
    /// The kill feed's entries in the last frame, by victim and clock; `None`
    /// before any frame drew the feed.
    kill_feed: Option<Vec<(EntityId, GameClock)>>,
    kill_feed_arrival: Option<KillFeedArrival>,
    ping_marks: Presence<(EntityId, EntityId), DrawCommand>,
    support_badges: Presence<EntityId, DrawCommand>,
    roster_badges: Presence<(EntityId, BadgeKey), (EntityId, RosterBadge)>,
}

impl Animation {
    /// The score bar's two fills.
    fn scores(&mut self, at: GameClock, scores: [f32; 2], retention: f32) -> [Option<Track<f32>>; 2] {
        let mut tracks = [None, None];
        for ((history, score), track) in self.scores.iter_mut().zip(scores).zip(&mut tracks) {
            match history {
                Some(history) => {
                    history.observe(at, score, retention);
                    *track = history.track();
                }
                None => *history = Some(History::new(score)),
            }
        }

        tracks
    }

    /// Records the live ships a frame drew. One drawn alive again (a respawn)
    /// sinks afresh next time.
    fn drew_ships(&mut self, drawn: HashMap<EntityId, ShipLook>) {
        self.sinkings.retain(|entity_id, _| !drawn.contains_key(entity_id));
        self.ships_drawn = drawn;
    }

    /// The fade of `entity_id`'s live icon into its dead marker, for a ship
    /// the frames before drew alive.
    fn sinking(&mut self, entity_id: EntityId, at: GameClock, retention: f32) -> Option<Sinking> {
        if let Some(sinking) = self.sinkings.get(&entity_id) {
            return (at - sinking.at <= retention).then_some(*sinking);
        }
        let look = self.ships_drawn.get(&entity_id)?;
        let sinking = Sinking { at, color: look.color, visibility: look.visibility, opacity: look.opacity };
        self.sinkings.insert(entity_id, sinking);

        Some(sinking)
    }

    /// How the kill feed's entries, `keys` oldest first, last changed.
    fn kill_feed(
        &mut self,
        at: GameClock,
        keys: Vec<(EntityId, GameClock)>,
        retention: f32,
    ) -> Option<KillFeedArrival> {
        if let Some(previous) = &self.kill_feed {
            let added = keys.iter().filter(|key| !previous.contains(key)).count() as u32;
            let moved_up = keys
                .iter()
                .find(|key| previous.contains(key))
                .and_then(|first| previous.iter().position(|key| key == first))
                .unwrap_or(0) as u32;
            if added > 0 || moved_up > 0 {
                self.kill_feed_arrival = Some(KillFeedArrival { at, added, moved_up });
            }
        }
        self.kill_feed = Some(keys);

        self.kill_feed_arrival.filter(|arrival| at - arrival.at <= retention)
    }

    /// Fills in how each row of both rosters, laid out in panels `width` by
    /// `height`, moves, fills, fades and lights.
    fn rosters(
        &mut self,
        at: GameClock,
        mut sides: [&mut [RosterRow]; 2],
        width: f32,
        height: f32,
        retention: f32,
        fade_retention: f32,
    ) {
        let mut alive = HashSet::new();
        let mut running = HashSet::new();
        let mut current_badges = Vec::new();
        for rows in &sides {
            for row in rows.iter() {
                current_badges.extend(
                    row.badges
                        .iter()
                        .map(|badge| ((row.entity_id, BadgeKey::of(badge)), (row.entity_id, badge.clone()))),
                );
            }
        }

        for rows in sides.iter_mut() {
            let is_dead: Vec<bool> = rows.iter().map(|row| row.is_dead).collect();
            let (_, layouts) = crate::panel_math::roster::rows(width, height, &is_dead);
            for (row, layout) in rows.iter_mut().zip(&layouts) {
                let entity_id = row.entity_id;
                let known = self.roster_places.contains_key(&entity_id);
                let place = RowPlace { top: layout.area.y, height: layout.area.h };
                row.place = observed(&mut self.roster_places, entity_id, at, place, retention);
                row.health =
                    row.hp.and_then(|hp| observed(&mut self.roster_health, entity_id, at, hp.fraction(), retention));

                if row.is_dead {
                    if !self.roster_sunk.contains_key(&entity_id) && self.roster_alive.contains(&entity_id) {
                        self.roster_sunk.insert(entity_id, at);
                    }
                } else {
                    // A row alive again (a respawn) sinks afresh next time.
                    self.roster_sunk.remove(&entity_id);
                    alive.insert(entity_id);
                }
                row.sunk_at = self.roster_sunk.get(&entity_id).copied().filter(|sunk| at - *sunk <= retention);

                for consumable in &mut row.consumables {
                    let key = (entity_id, consumable.icon_key.clone());
                    let is_running = consumable.active_remaining_secs.is_some();
                    if is_running && known && !self.consumables_running.contains(&key) {
                        self.consumables_activated.insert(key.clone(), at);
                    }
                    consumable.activated_at =
                        self.consumables_activated.get(&key).copied().filter(|lit| at - *lit <= retention);
                    if is_running {
                        running.insert(key);
                    }
                }
            }
        }
        self.roster_alive = alive;
        self.consumables_running = running;

        let drawn = self.roster_badges.update(at, current_badges, fade_retention);
        for ((entity_id, badge), fade) in drawn {
            let Some(row) = sides.iter_mut().flat_map(|rows| rows.iter_mut()).find(|row| row.entity_id == entity_id)
            else {
                continue;
            };
            if !fade.is_ended() {
                row.badge_fades.push(fade);
            } else if !row.is_dead {
                row.ending_badges.push(EndingBadge { badge, fade });
            }
        }
    }
}

/// The track of the value `key` draws as `value` in the frame at `at`; `None`
/// for a value first drawn now or not easing.
fn observed<K: Eq + std::hash::Hash, T: Lerp + PartialEq>(
    histories: &mut HashMap<K, History<T>>,
    key: K,
    at: GameClock,
    value: T,
    retention: f32,
) -> Option<Track<T>> {
    match histories.entry(key) {
        std::collections::hash_map::Entry::Occupied(mut entry) => {
            entry.get_mut().observe(at, value, retention);
            entry.get().track()
        }
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(History::new(value));
            None
        }
    }
}

/// `commands`, each the element keyed beside it, faded by `presence` as of the
/// frame at `at`, with the elements that ended after them.
fn faded<K: PartialEq + Clone>(
    presence: &mut Presence<K, DrawCommand>,
    at: GameClock,
    commands: Vec<(K, DrawCommand)>,
    retention: f32,
) -> Vec<DrawCommand> {
    presence
        .update(at, commands, retention)
        .into_iter()
        .map(|(mut command, new_fade)| {
            match &mut command {
                DrawCommand::PingedShip { fade, .. } => *fade = new_fade,
                DrawCommand::SupportBadge { fade, active, .. } => {
                    *fade = new_fade;
                    // An ended badge reads as nothing under a pointer.
                    if new_fade.is_ended() {
                        active.clear();
                    }
                }
                // Only the commands above come and go with a fade.
                _ => {}
            }
            command
        })
        .collect()
}

/// Streaming minimap renderer.
///
/// Reads live state from `BattleControllerState` at each frame boundary
/// and emits `DrawCommand`s to a `RenderTarget`. No timelines are stored.
pub struct MinimapRenderer<'a> {
    // Config (immutable after construction)
    map_info: Option<map_data::MapInfo>,
    game_params: &'a GameMetadataProvider,
    version: Version,
    pub options: RenderOptions,

    // Caches populated lazily from controller state
    squadron_info: HashMap<PlaneId, SquadronInfo>,
    player_species: HashMap<EntityId, SharedText>,
    /// Each submarine's place in the color handout and its color, assigned
    /// once from the roster sorted by team and entity id.
    submarine_colors: HashMap<EntityId, (u8, [u8; 3])>,
    player_names: HashMap<EntityId, SharedText>,
    ship_param_ids: HashMap<EntityId, GameParamId>,
    ship_display_names: HashMap<EntityId, SharedText>,
    player_relations: HashMap<EntityId, Relation>,
    /// Each player's team, which says who opposes whom in any number of teams.
    player_teams: HashMap<EntityId, TeamId>,
    /// Per-ship consumable icon names: (entity_id, Consumable) -> PCY name (e.g. "PCY015_SpeedBoosterPremium")
    ship_ability_icons: HashMap<(EntityId, Recognized<Consumable>), SharedText>,
    /// Per-ship consumable variants for detection radius lookup: (entity_id, Consumable) -> (ability_name, variant_name)
    ship_ability_variants: HashMap<(EntityId, Recognized<Consumable>), (String, String)>,
    /// Detection radius per ship consumable, resolved from the ship's equipped
    /// abilities: (entity_id, Consumable) -> radius. Fallback for when the
    /// default-ability-slot variant lookup is unavailable (e.g. old replays).
    ship_ability_radii: HashMap<(EntityId, Recognized<Consumable>), Meters>,
    /// Modifier-adjusted dive capacity by submarine, in seconds.
    submarine_battery_capacity: HashMap<EntityId, f32>,
    /// Per-player clan tag: entity_id -> clan tag string
    player_clan_tags: HashMap<EntityId, SharedText>,
    /// Per-player clan color: entity_id -> RGB color (None = use team color)
    player_clan_colors: HashMap<EntityId, Option<[u8; 3]>>,
    /// Track which entities we've already resolved ability icons for
    resolved_entities: HashSet<EntityId>,
    /// Entity IDs of players in the recording player's division (excluding self).
    division_mates: HashSet<EntityId>,
    players_populated: bool,
    /// Raw team_id of the recording player (0 or 1). Used to map cap point/building
    /// team_ids to relative colors (friendly vs enemy).
    self_team_id: Option<i64>,

    /// Position history per entity for trail rendering: (position, game_clock, speed_raw)
    position_history: HashMap<EntityId, Vec<(map_data::MinimapPos, GameClock, u16)>>,

    /// Game fonts for CJK fallback selection on chat messages.
    fonts: Option<GameFonts>,

    /// Flag icons for base-type capture points, keyed by "ally"/"enemy"/"neutral".
    flag_icons: HashMap<String, Arc<RgbaImage>>,

    /// Ship silhouette for the self player's stats panel.
    self_silhouette: Option<Arc<RgbaImage>>,
    /// Cached self player entity ID (populated from controller state).
    self_entity_id: Option<EntityId>,

    /// Static per-entity facts scanned from all merged replay streams at
    /// session load. Lets the roster show max HP, ship config, and inventory
    /// for ships that haven't surfaced via the primary perspective yet.
    /// Empty for single-replay sessions until populated.
    vehicle_facts: HashMap<EntityId, wows_replays::analyzer::battle_controller::merged::VehicleFacts>,

    /// Per-entity merged damage events from all perspectives. Lets the
    /// roster show damage dealt by teammates against enemies that the
    /// primary perspective never spotted. Empty until populated.
    damage_events: HashMap<EntityId, Vec<wows_replays::analyzer::battle_controller::DamageEvent>>,

    /// True when this renderer is driving a session with one or more alt
    /// perspectives merged in. Enables the spotted outline on enemy icons,
    /// which conveys real information only when enemy positions are visible
    /// even before the primary spots them. In single-replay mode the enemy
    /// icon's mere presence already implies detection, so the outline is
    /// suppressed to avoid visual noise.
    has_merged_perspectives: bool,

    /// Continuous render clock for live playback, set per frame. When present it
    /// drives smooth timing instead of the packet clock; None for timelapse/video
    /// where each frame is a discrete sample.
    render_clock: Option<GameClock>,

    /// Future-aware per-entity position samples for interpolation. None falls
    /// back to discrete packet positions.
    position_timeline: Option<Arc<PositionTimeline>>,

    /// Real per-salvo flight times learned from impacts, for tracer pacing.
    salvo_flight_times: Option<Arc<SalvoFlightTimes>>,

    /// Paces the activity feed's reflow animation in displayed time.
    playback_rate: PlaybackRate,

    animation: Animation,

    /// The text the commands carry, one copy per distinct text, so the frames
    /// a track keeps share their names and labels. Kept across
    /// [`Self::reset`], as text does not change with the clock.
    texts: TextInterner,
    /// Consumable names and descriptions by icon key, translated once.
    consumable_texts: HashMap<String, ConsumableText>,
}

impl<'a> MinimapRenderer<'a> {
    pub fn new(
        map_info: Option<map_data::MapInfo>,
        game_params: &'a GameMetadataProvider,
        version: Version,
        options: RenderOptions,
    ) -> Self {
        Self {
            map_info,
            game_params,
            version,
            options,
            squadron_info: HashMap::new(),
            player_species: HashMap::new(),
            submarine_colors: HashMap::new(),
            player_names: HashMap::new(),
            ship_param_ids: HashMap::new(),
            ship_display_names: HashMap::new(),
            player_relations: HashMap::new(),
            player_teams: HashMap::new(),
            ship_ability_icons: HashMap::new(),
            ship_ability_variants: HashMap::new(),
            ship_ability_radii: HashMap::new(),
            submarine_battery_capacity: HashMap::new(),
            player_clan_tags: HashMap::new(),
            player_clan_colors: HashMap::new(),
            resolved_entities: HashSet::new(),
            division_mates: HashSet::new(),
            players_populated: false,
            self_team_id: None,
            position_history: HashMap::new(),
            fonts: None,
            flag_icons: HashMap::new(),
            self_silhouette: None,
            self_entity_id: None,
            vehicle_facts: HashMap::new(),
            damage_events: HashMap::new(),
            has_merged_perspectives: false,
            render_clock: None,
            position_timeline: None,
            salvo_flight_times: None,
            // Until told otherwise, frames are shown as fast as the game ran.
            playback_rate: PlaybackRate::REAL_TIME,
            animation: Animation::default(),
            texts: TextInterner::default(),
            consumable_texts: HashMap::new(),
        }
    }

    /// Set the continuous render clock for the next frame. Live playback calls
    /// this each frame so motion is smoothed toward real time; timelapse/video
    /// leaves it unset and renders at the packet clock.
    pub fn set_render_clock(&mut self, clock: GameClock) {
        self.render_clock = Some(clock);
    }

    /// How much game time each second of displayed output covers.
    pub fn set_playback_rate(&mut self, rate: PlaybackRate) {
        self.playback_rate = rate;
    }

    /// How long a change, and an ended element, stay in the commands, in game
    /// seconds; `None` with animations off.
    fn retentions(&self) -> Option<(f32, f32)> {
        self.options
            .animations
            .then(|| (transition::retention(self.playback_rate), transition::fade_retention(self.playback_rate)))
    }

    /// Install the shared position timeline used to smooth motion between packets.
    pub fn set_position_timeline(&mut self, timeline: Arc<PositionTimeline>) {
        self.position_timeline = Some(timeline);
    }

    /// Install per-salvo flight times pre-scanned from impacts, for tracer pacing.
    pub fn set_salvo_flight_times(&mut self, times: Arc<SalvoFlightTimes>) {
        self.salvo_flight_times = Some(times);
    }

    fn interpolated_pos(&self, entity_id: EntityId, render_clock: GameClock) -> Option<SampledPos> {
        let track = self.position_timeline.as_ref()?.get(&entity_id)?;
        interpolate_track(track, render_clock)
    }

    /// Resolve a ship's minimap pixel position the same way the ship icon is
    /// drawn: interpolated when a render clock is set, else the latest discrete
    /// world position, else the quantized minimap position.
    fn resolve_ship_px(
        &self,
        entity_id: EntityId,
        map_info: &map_data::MapInfo,
        ship_positions: &HashMap<EntityId, &wows_battle_world::components::Transform3d>,
        minimap_positions: &HashMap<EntityId, &wows_battle_world::components::MinimapPlacement>,
    ) -> Option<map_data::MinimapPos> {
        match self.render_clock.and_then(|rc| self.interpolated_pos(entity_id, rc)) {
            Some(SampledPos::World(p)) => Some(map_info.world_to_minimap(p, MINIMAP_SIZE)),
            Some(SampledPos::Minimap(n)) => Some(map_info.normalized_to_minimap(&n, MINIMAP_SIZE)),
            None => {
                if let Some(w) = ship_positions.get(&entity_id) {
                    Some(map_info.world_to_minimap(w.pos, MINIMAP_SIZE))
                } else {
                    minimap_positions.get(&entity_id).map(|mm| map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE))
                }
            }
        }
    }

    /// Mark whether this renderer is driving a merged session (primary plus
    /// one or more alt perspectives). Call before the first frame; affects
    /// whether enemy ship icons get the spotted outline.
    pub fn set_merged_perspectives(&mut self, has_alts: bool) {
        self.has_merged_perspectives = has_alts;
    }

    /// Set the ship silhouette image for the self player's stats panel.
    pub fn set_self_silhouette(&mut self, silhouette: RgbaImage) {
        self.self_silhouette = Some(Arc::new(silhouette));
    }

    /// Install a pre-scanned per-entity facts cache. Driven by
    /// `wows_replays::analyzer::battle_controller::merged::scan_vehicle_facts`
    /// once per session. Roster emission falls back to these values when the
    /// live `VehicleEntity` for a ship hasn't surfaced yet (common in merged
    /// replays for ships the primary perspective never spots).
    pub fn set_vehicle_facts(
        &mut self,
        facts: HashMap<EntityId, wows_replays::analyzer::battle_controller::merged::VehicleFacts>,
    ) {
        self.vehicle_facts = facts;
    }

    /// Install a pre-merged per-entity damage event list. Driven by
    /// `wows_battle_world::merged::gather_damage_events`.
    /// Used by the roster to surface damage that the primary perspective
    /// alone couldn't observe (teammates vs unspotted enemies).
    pub fn set_damage_events(
        &mut self,
        events: HashMap<EntityId, Vec<wows_replays::analyzer::battle_controller::DamageEvent>>,
    ) {
        self.damage_events = events;
    }

    /// Set the flag icons for base-type capture points.
    pub fn set_flag_icons(&mut self, icons: HashMap<String, RgbaImage>) {
        self.flag_icons = icons.into_iter().map(|(key, icon)| (key, Arc::new(icon))).collect();
    }

    /// Set the game fonts for CJK fallback selection on chat messages.
    pub fn set_fonts(&mut self, fonts: GameFonts) {
        self.fonts = Some(fonts);
    }

    /// Reset all cached state, allowing the renderer to be reused after a seek.
    pub fn reset(&mut self) {
        self.squadron_info.clear();
        self.player_species.clear();
        self.player_names.clear();
        self.ship_param_ids.clear();
        self.ship_display_names.clear();
        self.player_relations.clear();
        self.player_teams.clear();
        self.ship_ability_icons.clear();
        self.ship_ability_variants.clear();
        self.ship_ability_radii.clear();
        self.player_clan_tags.clear();
        self.player_clan_colors.clear();
        self.resolved_entities.clear();
        self.division_mates.clear();
        self.players_populated = false;
        self.self_team_id = None;
        self.position_history.clear();
        // Note: self_silhouette is an asset, not frame state — preserved across reset.
        self.self_entity_id = None;
        self.animation = Animation::default();
    }

    /// Populate player info from controller state (once).
    ///
    /// Uses `player_entities` (populated from onArenaStateReceived packet parsing).
    pub fn populate_players(&mut self, controller: &BattleView<'_>) {
        if self.players_populated {
            return;
        }

        let players = controller.player_entities();
        if players.is_empty() {
            return;
        }

        let names = self.options.player_names;
        for (entity_id, player) in players {
            self.player_relations.insert(*entity_id, player.relation());
            self.player_teams.insert(*entity_id, TeamId::new(player.initial_state().team_id()));
            if let Some(species) = player.vehicle().species().and_then(|s| s.known()) {
                self.player_species.insert(*entity_id, self.texts.intern(species.name()));
            }

            let player_name = {
                let raw_name = player.initial_state().username();
                if player.is_bot() && raw_name.starts_with("IDS_") {
                    self.game_params
                        .localized_name_from_id(&TranslationKey::new(raw_name))
                        .unwrap_or_else(|| raw_name.to_string())
                } else {
                    raw_name.to_string()
                }
            };
            self.player_names.insert(*entity_id, self.texts.intern(&names.player_name(&player_name)));
            // Cache clan info
            let clan_tag = player.initial_state().clan();
            if !clan_tag.is_empty() {
                self.player_clan_tags.insert(*entity_id, self.texts.intern(&names.clan_tag(clan_tag)));
            }
            let clan_color_raw = player.initial_state().clan_color();
            let clan_color = if clan_color_raw != 0 {
                Some([
                    ((clan_color_raw & 0xFF0000) >> 16) as u8,
                    ((clan_color_raw & 0xFF00) >> 8) as u8,
                    (clan_color_raw & 0xFF) as u8,
                ])
            } else {
                None
            };
            self.player_clan_colors.insert(*entity_id, clan_color);
            self.ship_param_ids.insert(*entity_id, player.vehicle().id());
            if let Some(name) = self.game_params.localized_name_from_param(player.vehicle()) {
                self.ship_display_names.insert(*entity_id, self.texts.intern(&name));
            }

            // Cache consumable variants for detection radius lookup.
            // Iterate ship ability slots, look up each ability's consumableType from GameParams.
            let ship_id = player.vehicle().id();
            let ship_param = GameParamProvider::game_param_by_id(self.game_params, ship_id);
            if let Some(vehicle) = ship_param.as_ref().and_then(|p| p.vehicle())
                && let Some(abilities) = vehicle.abilities()
            {
                for slot in abilities {
                    for (ability_name, variant_name) in slot {
                        let Some(param) = GameParamProvider::game_param_by_name(self.game_params, ability_name) else {
                            continue;
                        };
                        let Some(ability) = param.ability() else {
                            continue;
                        };

                        let Some(cat) = ability.categories().values().next() else {
                            continue;
                        };
                        let consumable = cat.consumable_type(self.version);

                        self.ship_ability_variants
                            .insert((*entity_id, consumable), (ability_name.clone(), variant_name.clone()));
                    }
                }
            }
        }
        // Sorted rather than taken in map order, so the colors stay put for
        // the whole replay and every perspective of it.
        let mut submarines: Vec<(i64, EntityId)> = players
            .iter()
            .filter(|(_, player)| player.vehicle().species().and_then(|s| s.known()) == Some(&Species::Submarine))
            .map(|(entity_id, player)| (player.initial_state().team_id(), *entity_id))
            .collect();
        submarines.sort_unstable();
        self.submarine_colors = submarines
            .into_iter()
            .enumerate()
            .map(|(order, (_, entity_id))| {
                (entity_id, (order as u8, SUBMARINE_PALETTE[order % SUBMARINE_PALETTE.len()]))
            })
            .collect();
        // Determine the recording player's raw team_id and entity_id
        if self.self_team_id.is_none() {
            for (entity_id, player) in players {
                if player.relation().is_self() {
                    self.self_entity_id = Some(*entity_id);
                    if let Some(props) = controller.vehicle_props(*entity_id) {
                        self.self_team_id = Some(props.team_id() as i64);
                    }
                    break;
                }
            }
        }

        // Cache division mate entity IDs (skip in clan battles where the whole team is one div)
        if !controller.battle_type().known().is_some_and(|bt| bt.is_clan_battle()) {
            let self_state = players.values().find(|p| p.relation().is_self()).map(|p| p.initial_state());
            if let Some(self_state) = self_state {
                for (entity_id, player) in players {
                    if self_state.is_division_mate(player.initial_state()) {
                        self.division_mates.insert(*entity_id);
                    }
                }
            }
        }

        self.players_populated = true;
    }

    /// Resolve per-ship ability icon names from entity vehicle data.
    ///
    /// For each vehicle entity, reads `ship_config().abilities()` (equipped GameParam IDs),
    /// looks up each ability in GameParams to get its `consumable_type` and `name`,
    /// and maps `(EntityId, Consumable)` → PCY name for icon lookup.
    pub fn update_ship_abilities(&mut self, controller: &BattleView<'_>) {
        for (entity_id, props) in controller.vehicle_props_all() {
            if self.resolved_entities.contains(&entity_id) {
                continue;
            }
            let abilities = props.ship_config().abilities();
            if abilities.is_empty() {
                continue;
            }
            self.resolved_entities.insert(entity_id);
            for ability_id in abilities.iter().flatten().copied() {
                let Some(param) = GameParamProvider::game_param_by_id(self.game_params, ability_id) else {
                    continue;
                };
                let Some(ability) = param.ability() else {
                    continue;
                };
                // Get consumable_type from the first category
                let Some(cat) = ability.categories().values().next() else {
                    continue;
                };
                let consumable_type = cat.consumable_type_raw().to_string();
                let consumable = Consumable::from_consumable_type(&consumable_type, self.version);
                // Cache the detection radius from the equipped ability so radar/hydro
                // activation circles render even when the default-ability-slot
                // variant lookup is unavailable.
                if let Some(radius) = ability.categories().values().find_map(|c| c.detection_radius()) {
                    self.ship_ability_radii.insert((entity_id, consumable.clone()), radius);
                }
                self.ship_ability_icons.insert((entity_id, consumable), self.texts.intern(param.name()));
            }
        }
    }

    /// Get the icon key for a consumable on a specific ship.
    ///
    /// Uses the per-ship ability mapping if available, falling back to the
    /// hardcoded base PCY name.
    fn consumable_icon_key(&mut self, entity_id: EntityId, consumable: Recognized<Consumable>) -> Option<SharedText> {
        if let Some(name) = self.ship_ability_icons.get(&(entity_id, consumable.clone())) {
            return Some(name.clone());
        }
        let base = consumable.into_known().and_then(consumable_to_base_icon_key)?;
        Some(self.texts.intern(base))
    }

    /// The icon key, name and description of the consumable `icon_key`
    /// names.
    fn consumable_text(&mut self, icon_key: &str) -> ConsumableText {
        if let Some(text) = self.consumable_texts.get(icon_key) {
            return text.clone();
        }
        let text = ConsumableText {
            icon_key: self.texts.intern(icon_key),
            name: wowsunpack::game_params::translations::translate_consumable(icon_key, self.game_params)
                .map(|name| self.texts.intern(&name)),
            description: self.texts.intern(
                &wowsunpack::game_params::translations::translate_consumable_description(icon_key, self.game_params)
                    .unwrap_or_default(),
            ),
        };
        self.consumable_texts.insert(icon_key.to_owned(), text.clone());
        text
    }

    /// The ability `caster` sends `consumable` with, when it is a support that
    /// buffs the ship it is sent to: the exact equipped variant when the
    /// ship's ability slots name it, else a variant of the equipped ability.
    fn support_ability(&self, caster: EntityId, consumable: &Recognized<Consumable>) -> Option<SupportAbility> {
        let key = (caster, consumable.clone());
        let (ability_name, variant_name) = match self.ship_ability_variants.get(&key) {
            Some((ability_name, variant_name)) => (ability_name.as_str(), Some(variant_name)),
            None => (self.ship_ability_icons.get(&key)?.as_str(), None),
        };
        let param = GameParamProvider::game_param_by_name(self.game_params, ability_name)?;
        let ability = param.ability()?;
        let category = match variant_name {
            Some(variant_name) => ability.get_category(variant_name)?,
            None => ability
                .categories()
                .values()
                .find(|category| category.consumable_type(self.version) == *consumable && category.buff().is_some())?,
        };
        // A hidden buff is one the game never shows the player, so neither is it
        // shown here.
        let buff_id = |name: Option<&str>| {
            GameParamProvider::game_param_by_name(self.game_params, name?)
                .filter(|buff| !buff.modifier_param().is_some_and(|modifier| modifier.hidden()))
                .map(|buff| buff.id())
        };
        let buff = buff_id(category.buff());
        let buff_on_self = buff_id(category.buff_on_self());
        if buff.is_none() && buff_on_self.is_none() {
            return None;
        }

        Some(SupportAbility { icon_key: param.name().to_owned(), buff, buff_on_self })
    }

    /// The sonar marks standing at `clock`, by marked ship and then, one ring
    /// per submarine, innermost first in color order, so a stack keeps its
    /// order from frame to frame.
    fn live_ping_marks(&self, controller: &BattleView<'_>, clock: GameClock) -> Vec<LivePingMark> {
        let mut marks: Vec<(u8, LivePingMark)> = controller
            .ping_marks()
            .iter()
            .filter(|(_, mark)| mark.marked_at <= clock && clock < mark.expires_at)
            .filter_map(|(key, mark)| {
                let &(order, color) = self.submarine_colors.get(&key.owner)?;
                Some((
                    order,
                    LivePingMark {
                        target: key.target,
                        owner: key.owner,
                        hits: mark.hits,
                        marked_at: mark.marked_at,
                        lifetime: mark.lifetime,
                        expires_at: mark.expires_at,
                        source_bearing: mark.source_bearing.value(),
                        color,
                    },
                ))
            })
            .collect();
        marks.sort_by_key(|(order, mark)| (mark.target, *order));

        marks.into_iter().map(|(_, mark)| mark).collect()
    }

    /// Support consumables sent from one ship to another that are on their way
    /// or whose buff is on the ship, ordered by ship and then by when each was
    /// sent.
    ///
    /// Activations are paired one to one with the records of their buff on the
    /// target ([`pair_supports_with_buffs`]), so two casters sending the same
    /// buff to one ship each get their own. A support is on its way until its
    /// record appears, for at most `DELIVERY_LIMIT`, and works until the
    /// server takes the buff off the ship's list, its countdown held at zero
    /// if that comes late.
    fn supports(&self, controller: &BattleView<'_>, clock: GameClock) -> Vec<Support> {
        const DELIVERY_LIMIT: f32 = 30.0;

        let mut sent: HashMap<(EntityId, GameParamId), Vec<SentSupport>> = HashMap::new();
        for (caster, activations) in controller.active_consumables() {
            for activation in &activations {
                let Some(ConsumableUsageParams::Entity { target_id, .. }) = activation.usage_params else {
                    continue;
                };
                let Ok(target) = u32::try_from(target_id).map(EntityId::from) else {
                    continue;
                };
                if activation.activated_at > clock {
                    continue;
                }
                let is_vehicle =
                    self.player_relations.contains_key(&target) || controller.vehicle_props(target).is_some();
                if !is_vehicle {
                    continue;
                }
                let Some(ability) = self.support_ability(caster, &activation.consumable) else {
                    continue;
                };
                let buff = if target == caster { ability.buff_on_self } else { ability.buff };
                let Some(buff) = buff else {
                    continue;
                };
                sent.entry((target, buff)).or_default().push(SentSupport {
                    activated_at: activation.activated_at,
                    caster,
                    icon_key: ability.icon_key,
                });
            }
        }

        let mut supports = Vec::new();
        for ((target, buff), mut activations) in sent {
            activations.sort_by_key(|support| (support.activated_at, support.caster));
            let records: Vec<&BuffRecord> =
                controller.ship_buff_history(target).iter().filter(|record| record.buff.params_id == buff).collect();
            let sent_at: Vec<GameClock> = activations.iter().map(|support| support.activated_at).collect();
            let landings = pair_supports_with_buffs(&sent_at, &records, DELIVERY_LIMIT);
            for (SentSupport { activated_at, caster, icon_key }, landed) in activations.into_iter().zip(landings) {
                let phase = match landed {
                    Some(record) if record.removed_at.is_some() => continue,
                    Some(record) => match (record.buff.duration, record.buff.ends_at()) {
                        (Some(duration), Some(end)) => {
                            SupportPhase::Timed { remaining: Seconds::new((end - clock).max(0.0)), duration }
                        }
                        _ => SupportPhase::Unlimited,
                    },
                    None if clock - activated_at < DELIVERY_LIMIT => SupportPhase::Delivery,
                    None => continue,
                };
                supports.push(Support { caster, target, activated_at, icon_key, phase });
            }
        }
        supports.sort_by_key(|support| (support.target, support.activated_at, support.caster));

        supports
    }

    /// The color a ship is drawn in, which is what its supports are drawn in.
    fn caster_color(&self, caster: EntityId) -> [u8; 3] {
        let relation = self.player_relations.get(&caster).copied().unwrap_or(Relation::new(2));
        ship_color_rgb(relation, self.division_mates.contains(&caster))
    }

    /// A player's ship and name as the rosters show them, the name anonymized
    /// as the options ask.
    fn roster_names(&mut self, entity_id: EntityId, player: &Player) -> (SharedText, SharedText) {
        let ship_name = match self.ship_display_names.get(&entity_id) {
            Some(name) => name.clone(),
            None => {
                let name = self
                    .game_params
                    .localized_name_from_param(player.vehicle())
                    .unwrap_or_else(|| player.vehicle().name().to_string());
                self.texts.intern(&name)
            }
        };
        let player_name = match self.player_names.get(&entity_id) {
            Some(name) => name.clone(),
            None => {
                let raw = player.initial_state().username();
                let name = if player.is_bot() && raw.starts_with("IDS_") {
                    self.game_params
                        .localized_name_from_id(&TranslationKey::new(raw))
                        .unwrap_or_else(|| raw.to_string())
                } else {
                    raw.to_string()
                };
                self.texts.intern(&self.options.player_names.player_name(&name))
            }
        };

        (ship_name, player_name)
    }

    /// `support` as its badges carry it, with what a hover over one reads.
    fn support_buff(&mut self, controller: &BattleView<'_>, support: &Support) -> SupportBuff {
        let (caster_ship, caster_player) = match controller.player_entities().get(&support.caster) {
            Some(player) => self.roster_names(support.caster, player),
            None => (
                self.ship_display_names.get(&support.caster).cloned().unwrap_or_default(),
                self.player_names.get(&support.caster).cloned().unwrap_or_default(),
            ),
        };
        let text = self.consumable_text(&support.icon_key);

        SupportBuff {
            caster_id: support.caster,
            name: text.name.unwrap_or_else(|| text.icon_key.clone()),
            description: text.description,
            icon_key: text.icon_key,
            caster_ship,
            caster_player,
            color: self.caster_color(support.caster),
            remaining: support.remaining(),
        }
    }

    /// Look up detection radius for a consumable on a specific ship from GameParams.
    ///
    /// Returns radius in meters, or None if not a detection consumable
    /// or if the lookup fails.
    fn get_consumable_radius(&self, entity_id: EntityId, consumable: Recognized<Consumable>) -> Option<Meters> {
        // Preferred: the exact equipped variant cached from the ship's default
        // ability slots (populate_players).
        if let Some((ability_name, variant_name)) = self.ship_ability_variants.get(&(entity_id, consumable.clone()))
            && let Some(param) = GameParamProvider::game_param_by_name(self.game_params, ability_name)
            && let Some(ability) = param.ability()
            && let Some(cat) = ability.get_category(variant_name)
            && let Some(radius) = cat.detection_radius()
        {
            return Some(radius);
        }
        // The equipped-ability scan is available even when the slot variant
        // lookup is not, including old replays.
        if let Some(radius) = self.ship_ability_radii.get(&(entity_id, consumable.clone())).copied() {
            return Some(radius);
        }
        // Some old replays do not expose the equipped slot. The base ability
        // still provides a correct ring instead of omitting the active effect.
        let key = consumable.into_known().and_then(consumable_to_base_icon_key)?;
        let param = GameParamProvider::game_param_by_name(self.game_params, key)?;
        param.ability()?.categories().values().find_map(|category| category.detection_radius())
    }

    /// Resolve a radar/hydro consumable's detection radius via the ship's range
    /// data, the same source the static ship-config circles use. A final
    /// fallback for when the per-ship ability caches carry no radius.
    fn consumable_radius_from_ranges(
        &self,
        controller: &BattleView<'_>,
        entity_id: EntityId,
        consumable: Recognized<Consumable>,
    ) -> Option<Meters> {
        let consumable = consumable.into_known()?;
        if !matches!(consumable, Consumable::Radar | Consumable::HydroacousticSearch) {
            return None;
        }
        let &ship_param_id = self.ship_param_ids.get(&entity_id)?;
        let ship_param = GameParamProvider::game_param_by_id(self.game_params, ship_param_id)?;
        let vehicle = ship_param.vehicle()?;
        let hull_name = controller.vehicle_props(entity_id).and_then(|props| {
            let hull_id = props.ship_config().hull()?;
            GameParamProvider::game_param_by_id(self.game_params, hull_id).map(|p| p.name().to_string())
        });
        let ranges = vehicle.resolve_ranges(Some(self.game_params), hull_name.as_deref(), self.version);
        match consumable {
            Consumable::Radar => ranges.radar_m,
            Consumable::HydroacousticSearch => ranges.hydro_m,
            _ => None,
        }
    }

    /// Update squadron info for any new planes in the controller.
    pub fn update_squadron_info(&mut self, controller: &BattleView<'_>) {
        // Clean up stale entries for removed planes so reused IDs get fresh data
        let active = controller.active_planes();
        self.squadron_info.retain(|id, _| active.contains_key(id));

        for (plane_id, plane) in active {
            if self.squadron_info.contains_key(&plane_id) {
                continue;
            }
            let param = GameParamProvider::game_param_by_id(self.game_params, plane.params_id);
            let aircraft = param.as_ref().and_then(|p| p.aircraft());
            let species = param.as_ref().and_then(|p| p.species()).and_then(|sp| sp.known().cloned());
            let ammo_type = aircraft.and_then(|a| a.ammo_type());
            let category =
                aircraft.map(|a| a.effective_category(species.as_ref())).unwrap_or(PlaneCategory::Consumable);
            let is_consumable = matches!(category, PlaneCategory::Consumable);
            let icon_base = species
                .map(|sp| species_to_icon_base(sp, is_consumable, ammo_type))
                .unwrap_or_else(|| "fighter".to_string());
            let icon_dir = match &category {
                PlaneCategory::Airsupport => "airsupport",
                PlaneCategory::Consumable => "consumables",
                PlaneCategory::Controllable => "controllable",
            };
            let is_consumable = is_consumable && !matches!(category, PlaneCategory::Airsupport);
            self.squadron_info.insert(plane_id, SquadronInfo { icon_base, icon_dir, is_consumable });
        }
    }

    /// Get the armament color for a ship based on its selected weapon/ammo.
    fn get_armament_color(&self, entity_id: &EntityId, controller: &BattleView<'_>) -> Option<[u8; 3]> {
        let props = controller.vehicle_props(*entity_id)?;
        let weapon = props.selected_weapon()?.known()?;
        let selected_ammo = controller.selected_ammo();
        let armament = match weapon {
            WeaponType::Artillery => {
                let ammo_param_id = selected_ammo.get(entity_id)?;
                let param = GameParamProvider::game_param_by_id(self.game_params, *ammo_param_id)?;
                let projectile = param.projectile()?;
                Armament::MainBattery(AmmoType::from_game_str(projectile.ammo_type()?))
            }
            WeaponType::Torpedoes => Armament::Torpedoes,
            WeaponType::Planes => Armament::Planes,
            WeaponType::Pinger => Armament::Pinger,
            WeaponType::Secondaries => Armament::Secondaries,
        };

        Some(armament.color())
    }

    fn submarine_depth(&self, entity_id: EntityId, controller: &BattleView<'_>) -> Option<Meters> {
        let props = controller.vehicle_props(entity_id)?;
        Some(submarine_depth_meters(
            props.buoyancy_current_waterline(),
            props.buoyancy_current_state().known().copied(),
        ))
    }

    fn submarine_battery_fraction(
        &mut self,
        entity_id: EntityId,
        controller: &BattleView<'_>,
    ) -> Option<BatteryFraction> {
        let charge = controller.vehicle_props(entity_id)?.state().battery()?.energy().value();
        let capacity = match self.submarine_battery_capacity.get(&entity_id).copied() {
            Some(capacity) => capacity,
            None => {
                let capacity = self.submarine_configured_capacity(entity_id, controller)?;
                self.submarine_battery_capacity.insert(entity_id, capacity);
                capacity
            }
        };
        BatteryFraction::from_charge(charge, capacity)
    }

    fn submarine_configured_capacity(&self, entity_id: EntityId, controller: &BattleView<'_>) -> Option<f32> {
        let props = controller.vehicle_props(entity_id)?;
        let ship_id = self.ship_param_ids.get(&entity_id).copied().or_else(|| props.ship_config().ship_params_id())?;
        let ship_param = GameParamProvider::game_param_by_id(self.game_params, ship_id)?;
        let species = *ship_param.species()?.known()?;
        let hull_id = props.ship_config().hull()?;
        let hull_param = GameParamProvider::game_param_by_id(self.game_params, hull_id)?;
        let base_capacity = ship_param.vehicle()?.ttx_components()?.hull(hull_param.name())?.battery_capacity?;
        let cfg = props.ship_config();
        let crew = props.crew_modifiers_compact_params();
        let build = ResolvedBuild::from_ids(
            ship_id,
            cfg.units(),
            cfg.modernization(),
            crew.params_id(),
            crew.learned_skills().for_species(&species),
            cfg.exteriors(),
            cfg.abilities(),
            species,
            self.version,
            self.game_params,
        )?;
        Some(base_capacity * build.modifiers.coefficient("batteryCapacityCoeff"))
    }

    /// Record a position in the trail history for an entity.
    pub fn record_position(
        &mut self,
        entity_id: EntityId,
        pos: map_data::MinimapPos,
        clock: GameClock,
        speed_raw: u16,
    ) {
        let history = self.position_history.entry(entity_id).or_default();
        if let Some(last) = history.last()
            && (last.0.x - pos.x).abs() < 0.25
            && (last.0.y - pos.y).abs() < 0.25
        {
            return;
        }
        history.push((pos, clock, speed_raw));
    }

    /// Record ship positions from controller state without emitting draw commands.
    /// Called during replay parsing to accumulate trail history.
    /// The `filter` closure is called for each entity ID; only entities for which
    /// it returns `true` will have their positions recorded.
    pub fn record_positions(
        &mut self,
        controller: &BattleView<'_>,
        clock: GameClock,
        filter: impl Fn(&EntityId) -> bool,
    ) {
        let Some(map_info) = self.map_info.clone() else {
            return;
        };
        let ship_positions = controller.positions();
        let minimap_positions = controller.minimap_positions();
        for (entity_id, transform) in &ship_positions {
            if !filter(entity_id) {
                continue;
            }
            let px = map_info.world_to_minimap(transform.pos, MINIMAP_SIZE);
            let speed_raw = controller.vehicle_props(*entity_id).map(|p| p.server_speed_raw()).unwrap_or(0);
            self.record_position(*entity_id, px, clock, speed_raw);
        }
        for (entity_id, mm) in &minimap_positions {
            if !filter(entity_id) {
                continue;
            }
            if !ship_positions.contains_key(entity_id) {
                let px = map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE);
                let speed_raw = controller.vehicle_props(*entity_id).map(|p| p.server_speed_raw()).unwrap_or(0);
                self.record_position(*entity_id, px, clock, speed_raw);
            }
        }
    }

    /// Records the trail positions of every ship that is visible and afloat at `clock`, which is
    /// what a playback step adds to the trails.
    pub fn record_visible_positions(&mut self, controller: &BattleView<'_>, clock: GameClock) {
        let dead_ships = controller.dead_ships();
        let minimap_positions = controller.minimap_positions();
        self.record_positions(controller, clock, |entity_id| {
            if dead_ships.get(entity_id).is_some_and(|dead| clock >= dead.clock) {
                return false;
            }
            minimap_positions.get(entity_id).is_some_and(|placement| placement.visible)
        });
    }

    /// Hands over the positions recorded so far as a baked track's trails, emptying the history.
    /// `dead_ships` says when each sunk ship went down.
    pub fn take_trails(&mut self, dead_ships: &HashMap<EntityId, DeadShip>) -> BakedTrails {
        let history = std::mem::take(&mut self.position_history);

        BakedTrails::from_history(
            history,
            |entity_id| self.player_names.get(&entity_id).cloned(),
            |entity_id| dead_ships.get(&entity_id).map(|dead| dead.clock),
        )
    }

    /// Calculate team advantage from current controller state.
    ///
    /// The result is normalized so that team0 = friendly (replay owner's team)
    /// and team1 = enemy. When the replay owner is on internal team 1, all
    /// per-team values are swapped. See TEAM_ADVANTAGE_SCORING.md for details.
    fn calculate_team_advantage(&self, controller: &BattleView<'_>) -> crate::advantage::AdvantageResult {
        use crate::advantage::ScoringParams;
        use crate::advantage::TeamState;
        use crate::advantage::calculate_advantage;
        use crate::advantage::swap_breakdown;

        let players = controller.player_entities();
        let swap = self.self_team_id == Some(1);

        let mut teams = [TeamState::new(), TeamState::new()];

        // Scores
        let scores = controller.team_scores();
        if scores.len() >= 2 {
            teams[0].score = scores[0].score;
            teams[1].score = scores[1].score;
        }

        // Count uncontested caps per team
        for cp in controller.capture_points() {
            if !cp.is_enabled || cp.has_invaders {
                continue;
            }
            if cp.team_id == 0 {
                teams[0].uncontested_caps += 1;
            } else if cp.team_id == 1 {
                teams[1].uncontested_caps += 1;
            }
        }

        // Aggregate ship HP, counts, and per-class data
        for (entity_id, player) in players {
            let team = player.initial_state().team_id() as usize;
            if team > 1 {
                continue;
            }
            teams[team].ships_total += 1;

            // Determine ship class for per-class tracking
            let species = self.player_species.get(entity_id).map(|s| s.as_str());
            let class_count = match species {
                Some("Destroyer") => Some(&mut teams[team].destroyers),
                Some("Cruiser") => Some(&mut teams[team].cruisers),
                Some("Battleship") => Some(&mut teams[team].battleships),
                Some("Submarine") => Some(&mut teams[team].submarines),
                Some("AirCarrier") => Some(&mut teams[team].carriers),
                _ => None,
            };
            if let Some(cc) = class_count {
                cc.total += 1;
            }

            if let Some(props) = controller.vehicle_props(*entity_id) {
                let max_health = props.max_health();
                teams[team].ships_known += 1;
                if let Some(max_health) = max_health {
                    teams[team].max_hp += max_health;
                }
                if props.is_alive() {
                    teams[team].ships_alive += 1;
                    teams[team].total_hp += props.health();
                    // Update per-class alive counts and HP
                    let class_count = match species {
                        Some("Destroyer") => Some(&mut teams[team].destroyers),
                        Some("Cruiser") => Some(&mut teams[team].cruisers),
                        Some("Battleship") => Some(&mut teams[team].battleships),
                        Some("Submarine") => Some(&mut teams[team].submarines),
                        Some("AirCarrier") => Some(&mut teams[team].carriers),
                        _ => None,
                    };
                    if let Some(cc) = class_count {
                        cc.alive += 1;
                        cc.hp += props.health();
                        if let Some(max_health) = max_health {
                            cc.max_hp += max_health;
                        }
                    }
                }
            }
        }

        let scoring = controller.scoring_rules().map(|r| ScoringParams {
            team_win_score: r.team_win_score,
            hold_reward: r.hold_reward,
            hold_period: r.hold_period,
        });
        let scoring = scoring.unwrap_or(ScoringParams { team_win_score: 1000, hold_reward: 3, hold_period: 5.0 });

        let mut result = calculate_advantage(&teams[0], &teams[1], &scoring, controller.time_left());

        // Normalize perspective: swap so team0 = friendly, team1 = enemy
        if swap {
            result.advantage = match result.advantage {
                crate::advantage::TeamAdvantage::Team0(level) => crate::advantage::TeamAdvantage::Team1(level),
                crate::advantage::TeamAdvantage::Team1(level) => crate::advantage::TeamAdvantage::Team0(level),
                other => other,
            };
            swap_breakdown(&mut result.breakdown);
        }
        result
    }

    /// Kill feed line for `kill`, with both ships resolved to their display data.
    fn kill_feed_entry(&self, kill: &KillRecord) -> KillFeedEntry {
        let killer_name = kill.killer.map(|killer| {
            self.player_names.get(&killer).cloned().unwrap_or_else(|| SharedText::from(format!("#{killer}")))
        });
        let victim_name = self
            .player_names
            .get(&kill.victim)
            .cloned()
            .unwrap_or_else(|| SharedText::from(format!("#{}", kill.victim)));
        let killer_relation =
            kill.killer.and_then(|killer| self.player_relations.get(&killer).copied()).unwrap_or(Relation::new(2));
        let victim_relation = self.player_relations.get(&kill.victim).copied().unwrap_or(Relation::new(2));
        let killer_is_division_mate = kill.killer.is_some_and(|killer| self.division_mates.contains(&killer));

        KillFeedEntry {
            killer_name,
            killer_species: kill.killer.and_then(|killer| self.player_species.get(&killer).cloned()),
            killer_ship_name: kill.killer.and_then(|killer| self.ship_display_names.get(&killer).cloned()),
            killer_color: ship_color_rgb(killer_relation, killer_is_division_mate),
            killer_is_friendly: killer_relation.is_self() || killer_relation.is_ally(),
            victim_name,
            victim_species: self.player_species.get(&kill.victim).cloned(),
            victim_ship_name: self.ship_display_names.get(&kill.victim).cloned(),
            victim_color: ship_color_rgb(victim_relation, self.division_mates.contains(&kill.victim)),
            victim_is_friendly: victim_relation.is_self() || victim_relation.is_ally(),
            cause: kill.cause.clone(),
        }
    }

    /// A chat sender's name as `options.player_names` shows it. A player
    /// sender reads the name cache, so a bot's pseudonym follows its
    /// translated name as the other labels do. A sender with no relation is a
    /// system source, whose label stays.
    fn chat_sender_name(&mut self, msg: &GameMessage) -> SharedText {
        if !self.options.player_names.is_pseudonym() || msg.sender_relation.is_none() {
            return self.texts.intern(&msg.sender_name);
        }

        match msg.player.as_ref().and_then(|player| self.player_names.get(&player.initial_state().entity_id())) {
            Some(name) => name.clone(),
            None => self.texts.intern(&pseudonym::player_name(&msg.sender_name)),
        }
    }

    /// The line `msg` shows as in the chat overlay and the activity feed, at
    /// `opacity`.
    fn chat_entry(&mut self, msg: &GameMessage, opacity: f32) -> ChatEntry {
        let sender_entity = msg.player.as_ref().map(|p| p.initial_state().entity_id());
        let is_div_mate = sender_entity.map(|eid| self.division_mates.contains(&eid)).unwrap_or(false);
        let team_color = msg.sender_relation.map(|r| ship_color_rgb(r, is_div_mate)).unwrap_or([255, 255, 255]);
        let (clan_tag, clan_color, ship_species, ship_name) = if let Some(player) = &msg.player {
            let state = player.initial_state();
            let tag = self.texts.intern(&self.options.player_names.clan_tag(state.clan()));
            let color_raw = state.clan_color();
            let color = if color_raw != 0 {
                Some([
                    ((color_raw & 0xFF0000) >> 16) as u8,
                    ((color_raw & 0xFF00) >> 8) as u8,
                    (color_raw & 0xFF) as u8,
                ])
            } else {
                None
            };
            let species = player.vehicle().species().and_then(species_key).map(|species| self.texts.intern(&species));
            let name = match self.ship_display_names.get(&state.entity_id()) {
                Some(name) => Some(name.clone()),
                None => {
                    self.game_params.localized_name_from_param(player.vehicle()).map(|name| self.texts.intern(&name))
                }
            };
            (tag, color, species, name)
        } else {
            (SharedText::default(), None, None, None)
        };
        let message_color = match msg.channel {
            ChatChannel::Division => [255, 215, 0], // gold
            ChatChannel::Team => [140, 255, 140],   // light green
            ChatChannel::Global => [255, 255, 255], // white
            _ => [200, 200, 200],                   // gray fallback
        };
        let font_hint = self
            .fonts
            .as_ref()
            .and_then(|f| f.font_hint_for_text(&msg.message))
            .map(FontHint::Fallback)
            .unwrap_or(FontHint::Primary);

        ChatEntry {
            clan_tag,
            clan_color,
            player_name: self.chat_sender_name(msg),
            team_color,
            ship_species,
            ship_name,
            message: self.texts.intern(&msg.message),
            message_color,
            opacity,
            font_hint,
        }
    }

    /// Produce draw commands for the current frame from controller state.
    pub fn draw_frame(&mut self, controller: &BattleView<'_>) -> Vec<DrawCommand> {
        let Some(map_info) = self.map_info.clone() else {
            return Vec::new();
        };

        // During live playback the continuous render clock paces motion between
        // packets; timelapse/video leaves it unset and uses the packet clock.
        let clock = self.render_clock.unwrap_or_else(|| controller.clock());
        let mut commands = Vec::new();

        // 1. Score bar
        let max_score = controller.scoring_rules().map(|r| r.team_win_score as i32).unwrap_or(1000);
        if self.options.show_score {
            let scores = controller.team_scores();
            if scores.len() >= 2 {
                // Show friendly score on left (green), enemy on right (red)
                let swap = self.self_team_id == Some(1);
                let (friendly_idx, enemy_idx) = if swap { (1, 0) } else { (0, 1) };

                // Score timers: time to win from cap income
                let (team0_timer, team1_timer) = if self.options.show_score_timer {
                    let result = self.calculate_team_advantage(controller);
                    let bd = &result.breakdown;
                    let friendly_pps = if swap { bd.team1_pps } else { bd.team0_pps };
                    let enemy_pps = if swap { bd.team0_pps } else { bd.team1_pps };
                    let mut timer = |score: i64, pps: f64| {
                        format_score_timer(score, max_score as i64, pps).map(|timer| self.texts.intern(&timer))
                    };
                    (timer(scores[friendly_idx].score, friendly_pps), timer(scores[enemy_idx].score, enemy_pps))
                } else {
                    (None, None)
                };

                // Team advantage indicator
                let (advantage, advantage_breakdown) = if self.options.show_advantage {
                    let result = self.calculate_team_advantage(controller);
                    let adv = match result.advantage {
                        crate::advantage::TeamAdvantage::Team0(level) => Some((level, 0u8)),
                        crate::advantage::TeamAdvantage::Team1(level) => Some((level, 1u8)),
                        crate::advantage::TeamAdvantage::Even => None,
                    };
                    (adv, Some(result.breakdown))
                } else {
                    (None, None)
                };

                let team0 = scores[friendly_idx].score as i32;
                let team1 = scores[enemy_idx].score as i32;
                let [team0_track, team1_track] = match self.retentions() {
                    Some((retention, _)) => self
                        .animation
                        .scores(clock, [team0 as f32, team1 as f32], retention)
                        .map(|track| track.map(Arc::new)),
                    None => [None, None],
                };
                commands.push(DrawCommand::ScoreBar {
                    team0,
                    team1,
                    team0_color: TEAM0_COLOR,
                    team1_color: TEAM1_COLOR,
                    max_score,
                    team0_timer,
                    team1_timer,
                    advantage,
                    team0_track,
                    team1_track,
                });

                if let Some(breakdown) = advantage_breakdown {
                    commands.push(DrawCommand::TeamAdvantage {
                        level: advantage.map(|(level, _)| level),
                        color: match advantage {
                            Some((_, 0)) => TEAM0_COLOR,
                            Some((_, _)) => TEAM1_COLOR,
                            None => [255, 255, 255],
                        },
                        breakdown,
                    });
                }
            }
        }

        // 1b. Team buff indicators (arms race)
        {
            let captured = controller.captured_buffs();
            if !captured.is_empty() {
                let swap = self.self_team_id == Some(1);
                let friendly_team = if swap { 1i64 } else { 0i64 };

                // Aggregate: (team_id, marker_name) -> (count, sorting)
                let mut buff_counts: HashMap<(i64, String), (u32, Option<i64>)> = HashMap::new();
                for buff in captured {
                    let drop_info =
                        GameParamProvider::game_param_by_id(self.game_params, buff.params_id).and_then(|p| {
                            let d = p.drop_data()?;
                            Some((d.marker_name_active()?.to_string(), d.sorting()))
                        });
                    if let Some((marker_name, sorting)) = drop_info {
                        let entry = buff_counts.entry((buff.team_id, marker_name)).or_insert((0, sorting));
                        entry.0 += 1;
                    }
                }

                // Split into friendly and enemy, sorted by sorting; drops without one come first.
                let mut friendly_buffs: Vec<(SharedText, u32)> = Vec::new();
                let mut enemy_buffs: Vec<(SharedText, u32)> = Vec::new();
                let mut friendly_sorted: Vec<_> =
                    buff_counts.iter().filter(|((team, _), _)| *team == friendly_team).collect();
                friendly_sorted.sort_by_key(|(_, (_, sorting))| *sorting);
                for ((_, marker), (count, _)) in &friendly_sorted {
                    friendly_buffs.push((self.texts.intern(marker), *count));
                }

                let mut enemy_sorted: Vec<_> =
                    buff_counts.iter().filter(|((team, _), _)| *team != friendly_team).collect();
                enemy_sorted.sort_by_key(|(_, (_, sorting))| *sorting);
                for ((_, marker), (count, _)) in &enemy_sorted {
                    enemy_buffs.push((self.texts.intern(marker), *count));
                }

                if !friendly_buffs.is_empty() || !enemy_buffs.is_empty() {
                    commands.push(DrawCommand::TeamBuffs { friendly_buffs, enemy_buffs });
                }
            }
        }

        // 2. Capture points (drawn early so they're behind everything)
        if self.options.show_capture_points {
            for cp in controller.capture_points() {
                if !cp.is_enabled {
                    continue;
                }
                let (Some(pos), Some(radius)) = (cp.position, cp.radius) else {
                    continue;
                };
                let px = map_info.world_to_minimap(pos, MINIMAP_SIZE);
                let px_radius = (radius / map_info.space_size as f32 * MINIMAP_SIZE as f32) as i32;
                let color = cap_point_color(cp.team_id, self.self_team_id);
                let is_base = cp
                    .control_point_type
                    .as_ref()
                    .and_then(|r| r.known().copied())
                    .map(|t| {
                        matches!(
                            t,
                            ControlPointType::Base | ControlPointType::BaseWithPoints | ControlPointType::MegaBase
                        )
                    })
                    .unwrap_or(false);
                let label = if is_base {
                    // Flag character, drawn when there is no flag icon.
                    self.texts.intern("\u{2691}")
                } else {
                    let letter = (b'A' + cp.index as u8) as char;
                    self.texts.intern(letter.encode_utf8(&mut [0; 4]))
                };
                let flag_icon = if is_base {
                    let key = cap_point_flag_key(cp.team_id, self.self_team_id);
                    self.flag_icons.get(key).cloned()
                } else {
                    None
                };
                let progress = cp.progress.0 as f32;
                let invader_color = if cp.has_invaders && cp.invader_team >= 0 {
                    Some(cap_point_color(cp.invader_team, self.self_team_id))
                } else {
                    None
                };
                commands.push(DrawCommand::CapturePoint {
                    pos: px,
                    radius: px_radius.max(5),
                    color,
                    alpha: 0.15,
                    label,
                    progress,
                    invader_color,
                    flag_icon,
                });
            }
        }

        // 2a. Buff zones (arms race powerups, drawn behind ships)
        if self.options.show_capture_points {
            for bz in controller.buff_zones().values() {
                if !bz.is_active {
                    continue;
                }
                let Some(radius) = bz.radius else {
                    continue;
                };
                let px = map_info.world_to_minimap(bz.position, MINIMAP_SIZE);
                let px_radius = (radius / map_info.space_size as f32 * MINIMAP_SIZE as f32) as i32;
                let color = cap_point_color(bz.team_id, self.self_team_id);
                let marker_name = bz.drop_params_id.and_then(|id| {
                    let param = GameParamProvider::game_param_by_id(self.game_params, id)?;
                    let drop = param.drop_data()?;
                    let name = if bz.team_id >= 0 { drop.marker_name_active() } else { drop.marker_name_inactive() };
                    name.map(|name| self.texts.intern(name))
                });
                commands.push(DrawCommand::BuffZone {
                    pos: px,
                    radius: px_radius.max(5),
                    color,
                    alpha: 0.15,
                    marker_name,
                });
            }
        }

        // 2b. Position trails (drawn early so they appear behind everything else)
        if self.options.show_trails || self.options.show_speed_trails {
            let dead_ships = controller.dead_ships();
            for (entity_id, history) in &self.position_history {
                if history.len() < 2 {
                    continue;
                }
                // Skip dead ship trails if disabled
                if !self.options.show_dead_trails
                    && let Some(dead) = dead_ships.get(entity_id)
                    && clock >= dead.clock
                {
                    continue;
                }

                let player_name = self.player_names.get(entity_id).cloned();

                if self.options.show_speed_trails {
                    // Speed trail: color by serverSpeedRaw relative to observed max
                    let max_speed = history.iter().map(|(_, _, s)| *s as f32).fold(0.0f32, f32::max);

                    let points: Vec<_> = history
                        .iter()
                        .map(|(pos, _, speed_raw)| {
                            let frac =
                                if max_speed > 0.0 { (*speed_raw as f32 / max_speed).clamp(0.0, 1.0) } else { 0.0 };
                            // Cold (blue) = 0 speed, Hot (red) = max speed
                            let color = hue_to_rgb(240.0 * (1.0 - frac));
                            (*pos, color)
                        })
                        .collect();
                    commands.push(DrawCommand::PositionTrail { entity_id: *entity_id, player_name, points });
                } else {
                    // Time trail: blue (oldest) → red (newest)
                    let len = history.len();
                    let points: Vec<_> = history
                        .iter()
                        .enumerate()
                        .map(|(i, (pos, _, _))| {
                            let frac = i as f32 / (len - 1) as f32;
                            let color = hue_to_rgb(240.0 * (1.0 - frac));
                            (*pos, color)
                        })
                        .collect();
                    commands.push(DrawCommand::PositionTrail { entity_id: *entity_id, player_name, points });
                }
            }
        }

        // 3. Artillery shot tracers
        if self.options.show_tracers {
            for shot in controller.active_shots() {
                let owner = shot.salvo.owner_id;
                // Color the salvo by its owner's actual relation. Skip rather than guess
                // when the owner is not in the arena roster -- a wrong-colored tracer is
                // worse than none.
                let Some(relation) = self.player_relations.get(&owner).copied() else {
                    continue;
                };
                let color = ship_color_rgb(relation, self.division_mates.contains(&owner));
                // Resolve the salvo's projectile once (all shots share it): caliber sets
                // the tracer length (larger guns draw longer) and ammo type tints the tip.
                let salvo_param = GameParamProvider::game_param_by_id(self.game_params, shot.salvo.params_id);
                let projectile = salvo_param.as_ref().and_then(|p| p.projectile());
                let tracer_len = match projectile.and_then(|p| p.bullet_diametr()) {
                    Some(diametr_m) => {
                        let ratio = ((diametr_m * 1000.0) / MAX_TRACER_CALIBER_MM).clamp(MIN_TRACER_LEN_RATIO, 1.0);
                        TRACER_LEN * ratio
                    }
                    // Caliber genuinely unavailable: keep the full-length tracer so the
                    // salvo stays visible rather than shrinking to the floor.
                    None => TRACER_LEN,
                };
                let tip_color = if self.options.show_armament {
                    projectile.and_then(|p| p.ammo_type()).map(|ammo| ammo_type_color(&AmmoType::from_game_str(ammo)))
                } else {
                    None
                };
                // Secondary fire rides the same receiveArtilleryShots path as the main
                // battery; the only discriminator is whether the shell is one of the
                // owner ship's ATBA ammo. Dim those so they read as secondaries. When the
                // owner or its ammo set cannot be resolved (unknown ship, or builds whose
                // data predates secondary_battery_ammo) this stays false and the salvo
                // renders as main battery, matching pre-classification behavior.
                let is_secondary = controller
                    .vehicle_props(owner)
                    .and_then(|v| v.ship_config().ship_params_id())
                    .is_some_and(|ship_id| {
                        wowsunpack::game_params::types::is_secondary_ammo(
                            self.game_params,
                            ship_id,
                            shot.salvo.params_id,
                        )
                    });
                for shot_data in &shot.salvo.shots {
                    let origin = shot_data.origin;
                    let target = shot_data.target;
                    let dx = target.x - origin.x;
                    let dz = target.z - origin.z;
                    let distance = (dx * dx + dz * dz).sqrt();
                    let fallback = tracer_flight_duration(distance, shot_data.speed, shot_data.server_time_left);
                    let owner_times = self.salvo_flight_times.as_ref().and_then(|t| t.get(&owner));
                    let flight_duration = resolve_salvo_flight(owner_times, shot.fired_at, fallback);

                    let elapsed = clock - shot.fired_at;
                    if elapsed < 0.0 || elapsed > flight_duration {
                        continue;
                    }
                    let frac = elapsed / flight_duration;
                    let head = origin.lerp(target, frac);
                    let tail = origin.lerp(target, (frac - tracer_len).max(0.0));
                    let head_minimap = map_info.world_to_minimap(head, MINIMAP_SIZE);
                    let from = map_info.world_to_minimap(tail, MINIMAP_SIZE);
                    if is_secondary {
                        commands.push(DrawCommand::SecondaryShotTracer { from, to: head_minimap, color });
                        if let Some(tip) = tip_color {
                            commands.push(DrawCommand::SecondaryShotTracerTip { at: head_minimap, color: tip });
                        }
                    } else {
                        commands.push(DrawCommand::ShotTracer { from, to: head_minimap, color });
                        if let Some(tip) = tip_color {
                            commands.push(DrawCommand::ShotTracerTip { at: head_minimap, color: tip });
                        }
                    }
                }
            }
        }

        // 3. Torpedoes
        if self.options.show_torpedoes {
            let half_space = map_info.space_size as f32 / 2.0;
            for torp in controller.active_torpedoes() {
                let elapsed = clock - torp.updated_at;
                if elapsed < 0.0 {
                    continue;
                }
                let world = torpedo_position(&torp.torpedo, elapsed);
                if world.x.abs() > half_space || world.z.abs() > half_space {
                    continue;
                }
                let owner = torp.torpedo.owner_id;
                // Color by the owner's actual relation; skip rather than guess when the
                // owner is not in the arena roster.
                let Some(relation) = self.player_relations.get(&owner).copied() else {
                    continue;
                };
                let is_div = self.division_mates.contains(&owner);
                let color = ship_color_rgb(relation, is_div);
                commands.push(DrawCommand::Torpedo { pos: map_info.world_to_minimap(world, MINIMAP_SIZE), color });
            }
        }

        // 3b. Submarine sonar waves
        if self.options.show_pingers {
            for wave in controller.pinger_waves() {
                let Some(front) = wave.front_at(clock) else {
                    continue;
                };
                let owner = wave.shot.owner_id;
                // Skip rather than guess when the owner is not a submarine of the roster.
                let Some(&(_, color)) = self.submarine_colors.get(&owner) else {
                    continue;
                };
                commands.push(DrawCommand::PingerWave {
                    owner_id: owner,
                    shot_id: wave.shot.shot_id,
                    origin: map_info.world_to_minimap(wave.shot.position, MINIMAP_SIZE),
                    front: map_info.world_to_minimap(front, MINIMAP_SIZE),
                    color,
                });
            }
        }

        // 4. Smoke screens
        if self.options.show_smoke {
            for smoke in controller.smoke_screens().values() {
                let Some(radius) = smoke.radius else {
                    continue;
                };
                let px_radius = (radius.value() / map_info.space_size as f32 * MINIMAP_SIZE as f32) as i32;
                for point in &smoke.points {
                    let px = map_info.world_to_minimap(*point, MINIMAP_SIZE);
                    commands.push(DrawCommand::Smoke {
                        pos: px,
                        radius: px_radius.max(3),
                        color: SMOKE_COLOR,
                        alpha: SMOKE_ALPHA,
                    });
                }
            }
        }

        // 5. Weather zones
        if self.options.show_weather {
            for zone in controller.local_weather_zones() {
                let Some(radius) = zone.radius else {
                    continue;
                };
                let px = map_info.world_to_minimap(zone.position, MINIMAP_SIZE);
                let px_radius = (radius / map_info.space_size as f32 * MINIMAP_SIZE as f32) as i32;
                commands.push(DrawCommand::WeatherZone { pos: px, radius: px_radius.max(5) });
            }
        }

        // 6. Buildings
        if self.options.show_buildings {
            for building in controller.buildings().values() {
                if building.is_hidden {
                    continue;
                }
                let px = map_info.world_to_minimap(building.position, MINIMAP_SIZE);

                // Determine relation (ally/enemy/neutral) relative to recording player
                let team = building.team_id.raw();
                let is_ally = self.self_team_id.is_some_and(|t| t == team);
                let is_neutral = team < 0;

                let relation = if !building.is_alive {
                    BuildingRelation::Dead
                } else if building.is_suppressed {
                    if is_neutral {
                        BuildingRelation::SuppressedNeutral
                    } else if is_ally {
                        BuildingRelation::SuppressedAlly
                    } else {
                        BuildingRelation::SuppressedEnemy
                    }
                } else if is_neutral {
                    BuildingRelation::Neutral
                } else if is_ally {
                    BuildingRelation::Ally
                } else {
                    BuildingRelation::Enemy
                };

                let color = if building.is_alive {
                    cap_point_color(building.team_id.raw(), self.self_team_id)
                } else {
                    [40, 40, 40]
                };

                // Look up building species from GameParams
                let icon_type = building
                    .params_id
                    .and_then(|params_id| GameParamProvider::game_param_by_id(self.game_params, params_id))
                    .and_then(|p| p.species().cloned())
                    .and_then(|s| s.known().cloned())
                    .and_then(|s| species_to_building_icon_type(&s));

                commands.push(DrawCommand::Building {
                    pos: px,
                    color,
                    is_alive: building.is_alive,
                    icon_type,
                    relation,
                });
            }
        }

        // 6. Ships
        let ship_positions = controller.positions();
        let minimap_positions = controller.minimap_positions();

        // Collect all entity IDs that have either world or minimap positions
        let mut all_ship_ids: Vec<EntityId> = ship_positions.keys().chain(minimap_positions.keys()).copied().collect();
        all_ship_ids.sort();
        all_ship_ids.dedup();

        let dead_ships = controller.dead_ships();

        // Lazily resolve species for non-player vehicle entities (e.g. NPC enemies
        // in Operations) by looking up ship_params_id from shipConfig in GameParams.
        for entity_id in &all_ship_ids {
            if !self.player_species.contains_key(entity_id)
                && let Some(props) = controller.vehicle_props(*entity_id)
                && let Some(ship_id) = props.ship_config().ship_params_id()
                && let Some(param) = GameParamProvider::game_param_by_id(self.game_params, ship_id)
                && let Some(species) = param.species().and_then(|s| s.known())
            {
                self.player_species.insert(*entity_id, self.texts.intern(species.name()));
            }
        }

        // Camera/look direction wedges (from targetLocalPos EntityProperty).
        // Pushed before every ship so each icon covers them.
        if self.options.show_camera_direction {
            let target_yaws = controller.target_yaws();
            for (entity_id, &world_yaw) in &target_yaws {
                if let Some(dead) = dead_ships.get(entity_id)
                    && clock >= dead.clock
                {
                    continue;
                }
                // An undetected ship's aim data is stale.
                let detected = minimap_positions.get(entity_id).map(|m| m.visible).unwrap_or(false);
                if !detected {
                    continue;
                }
                let Some(px) = self.resolve_ship_px(*entity_id, &map_info, &ship_positions, &minimap_positions) else {
                    continue;
                };
                // targetLocalPos yaw is compass bearing (0=north, CW positive).
                // Convert to screen math coords: screen_yaw = PI/2 - compass_yaw
                let screen_yaw = std::f32::consts::FRAC_PI_2 - world_yaw;
                let relation = self.player_relations.get(entity_id).copied().unwrap_or(Relation::new(2));
                let color = ship_color_rgb(relation, self.division_mates.contains(entity_id));
                commands.push(DrawCommand::CameraDirection {
                    entity_id: *entity_id,
                    pos: px,
                    yaw: screen_yaw,
                    color,
                    length: crate::ICON_SIZE as i32,
                });
            }
        }

        // Where each detected ship aims, for a viewer to show for the ship a reader points at.
        // An undetected or sunk ship's aim data is stale.
        let living_seen = |entity_id: &EntityId| {
            !dead_ships.get(entity_id).is_some_and(|dead| clock >= dead.clock)
                && minimap_positions.get(entity_id).is_some_and(|mm| mm.visible)
        };
        let seen_ships: Vec<(EntityId, WorldPos)> = if self.options.bake_ship_aim {
            all_ship_ids
                .iter()
                .filter(|entity_id| living_seen(entity_id))
                .filter_map(|entity_id| ship_positions.get(entity_id).map(|transform| (*entity_id, transform.pos)))
                .collect()
        } else {
            Vec::new()
        };
        for &(entity_id, origin) in &seen_ships {
            let Some(aim) = controller.aim(entity_id) else { continue };
            // A ship with torpedoes selected aims them, so a stale main battery aim is not shown.
            let weapon = match controller.vehicle_props(entity_id).and_then(|props| props.selected_weapon()) {
                Some(Recognized::Known(WeaponType::Torpedoes)) => WeaponType::Torpedoes,
                _ => WeaponType::Artillery,
            };
            let gun_marker = aim.gun_marker.filter(|_| weapon == WeaponType::Artillery);
            let relative = aim.aim_for(weapon);
            let Some(point) = gun_marker.or_else(|| relative.map(|relative| relative.point_from(origin))) else {
                continue;
            };
            let Some(from) = self.resolve_ship_px(entity_id, &map_info, &ship_positions, &minimap_positions) else {
                continue;
            };
            // The aim point is relative to the ship, so it is placed off the icon rather than off
            // the ship's last position fix, which an interpolated icon has moved on from.
            let origin_px = map_info.world_to_minimap(origin, MINIMAP_SIZE);
            let point_px = map_info.world_to_minimap(point, MINIMAP_SIZE);
            let to =
                map_data::MinimapPos { x: from.x + point_px.x - origin_px.x, y: from.y + point_px.y - origin_px.y };
            let target = match aim.lock_target(weapon) {
                Some(locked) => Some((locked, TargetCertainty::Locked)),
                None => relative
                    .and_then(|relative| {
                        infer_aim_target(origin, relative, aim_candidates(entity_id, &seen_ships, &self.player_teams))
                    })
                    .map(|inferred| (inferred, TargetCertainty::Estimated)),
            };
            let target = target.and_then(|(target, certainty)| {
                let pos = self.resolve_ship_px(target, &map_info, &ship_positions, &minimap_positions)?;
                Some(AimTarget { entity_id: target, pos, certainty })
            });
            let relation = self.player_relations.get(&entity_id).copied().unwrap_or(Relation::new(2));
            commands.push(DrawCommand::ShipAim {
                entity_id,
                from,
                to,
                color: ship_color_rgb(relation, self.division_mates.contains(&entity_id)),
                weapon: match weapon {
                    WeaponType::Torpedoes => AimWeapon::Torpedoes,
                    _ => AimWeapon::MainBattery,
                },
                locked: aim.is_locked(weapon),
                // Packet positions are 15 m units (`WorldDistance`), not the 30 m `distance_xz` assumes.
                distance: WorldDistance::new((point.x - origin.x).hypot(point.z - origin.z)).to_meters(),
                target,
            });
        }

        // Dead markers stay above direction wedges and below live ships and their labels.
        for (entity_id, dead) in dead_ships {
            if clock >= dead.clock {
                let px = if let Some(world_pos) = dead.position {
                    map_info.world_to_minimap(world_pos, MINIMAP_SIZE)
                } else if let Some(mm_pos) = &dead.minimap_position {
                    map_info.normalized_to_minimap(mm_pos, MINIMAP_SIZE)
                } else {
                    continue;
                };
                let species = self.player_species.get(entity_id).cloned();
                // Use last known heading from minimap positions
                let yaw = minimap_positions
                    .get(entity_id)
                    .map(|mm| std::f32::consts::FRAC_PI_2 - mm.heading.to_radians().value())
                    .or_else(|| ship_positions.get(entity_id).map(|t| t.yaw.value()))
                    .unwrap_or(0.0);
                let relation = self.player_relations.get(entity_id).copied().unwrap_or(Relation::new(2));
                let player_name =
                    if self.options.show_player_names { self.player_names.get(entity_id).cloned() } else { None };
                let ship_name =
                    if self.options.show_ship_names { self.ship_display_names.get(entity_id).cloned() } else { None };
                let sinking =
                    self.retentions().and_then(|(retention, _)| self.animation.sinking(*entity_id, clock, retention));
                commands.push(DrawCommand::DeadShip {
                    entity_id: *entity_id,
                    pos: px,
                    yaw,
                    species,
                    color: None,
                    is_self: relation.is_self(),
                    player_name,
                    ship_name,
                    sinking,
                });
            }
        }

        // Sonar marks sit under the marked ship's icon, where the ship is drawn.
        if self.options.show_pingers {
            // Marks on one ship whose arcs would cross move out past the arcs
            // already placed, in color order, so each stays readable.
            let mut placed: Vec<(f32, u8)> = Vec::new();
            let mut previous_target = None;
            let mut marks = Vec::new();
            for mark in self.live_ping_marks(controller, clock) {
                if previous_target != Some(mark.target) {
                    placed.clear();
                }
                previous_target = Some(mark.target);
                let ring = placed
                    .iter()
                    .filter(|(bearing, _)| PingMarkArcs::overlap(*bearing, mark.source_bearing))
                    .map(|(_, outside)| *outside)
                    .max()
                    .unwrap_or(0);
                placed.push((mark.source_bearing, ring.saturating_add(mark.hits)));
                if dead_ships.get(&mark.target).is_some_and(|dead| clock >= dead.clock) {
                    continue;
                }
                let detected = minimap_positions.get(&mark.target).is_some_and(|mm| mm.visible);
                let pos = if detected {
                    self.resolve_ship_px(mark.target, &map_info, &ship_positions, &minimap_positions)
                } else {
                    minimap_positions.get(&mark.target).map(|mm| map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE))
                };
                let Some(pos) = pos else {
                    continue;
                };
                // The icon's heading, worked out as the ship loop below does.
                let Some(yaw) = minimap_positions
                    .get(&mark.target)
                    .map(|mm| std::f32::consts::FRAC_PI_2 - mm.heading.to_radians().value())
                    .or_else(|| ship_positions.get(&mark.target).map(|t| t.yaw.value()))
                else {
                    continue;
                };
                let command = DrawCommand::PingedShip {
                    entity_id: mark.target,
                    owner_id: mark.owner,
                    pos,
                    yaw,
                    source_bearing: mark.source_bearing,
                    ring,
                    hits: mark.hits,
                    remaining: Seconds::new(mark.expires_at - clock),
                    lifetime: mark.lifetime,
                    age: Seconds::new(clock - mark.marked_at),
                    color: mark.color,
                    fade: transition::Fade::SETTLED,
                };
                marks.push(((mark.target, mark.owner), command));
            }
            match self.retentions() {
                Some((_, fade_retention)) => {
                    commands.extend(faded(&mut self.animation.ping_marks, clock, marks, fade_retention));
                }
                None => commands.extend(marks.into_iter().map(|(_, command)| command)),
            }
        }

        // Support deliveries run under the ships; their badges go on top with
        // the other consumable icons.
        let supports = if self.options.show_consumables { self.supports(controller, clock) } else { Vec::new() };
        let support_ship_px = |entity_id: EntityId| {
            if dead_ships.get(&entity_id).is_some_and(|dead| clock >= dead.clock) {
                return None;
            }
            if !minimap_positions.get(&entity_id).is_some_and(|mm| mm.visible) {
                return None;
            }
            self.resolve_ship_px(entity_id, &map_info, &ship_positions, &minimap_positions)
        };
        // A drop plane shows up beside the ship it serves rather than at the
        // caster, so the line runs from the caster.
        for support in supports.iter().filter(|support| support.phase == SupportPhase::Delivery) {
            let (Some(from), Some(to)) = (support_ship_px(support.caster), support_ship_px(support.target)) else {
                continue;
            };
            commands.push(DrawCommand::SupportDelivery {
                caster_id: support.caster,
                target_id: support.target,
                from,
                to,
                color: self.caster_color(support.caster),
            });
        }
        // One badge per ship, however many supports it has, so a busy ship
        // stays readable; a hover lists the rest.
        let badged: Vec<(&Support, Vec<&Support>, map_data::MinimapPos)> = supports
            .chunk_by(|left, right| left.target == right.target)
            .filter_map(|ship_supports| {
                let (shown, active) = badge_supports(ship_supports)?;
                Some((shown, active, support_ship_px(shown.target)?))
            })
            .collect();
        let mut support_badges = Vec::with_capacity(badged.len());
        for (shown, active, pos) in badged {
            let support = Arc::new(self.support_buff(controller, shown));
            let active = active.into_iter().map(|support| self.support_buff(controller, support)).collect();
            support_badges.push((
                shown.target,
                DrawCommand::SupportBadge {
                    entity_id: shown.target,
                    pos,
                    support,
                    phase: shown.phase,
                    active,
                    fade: transition::Fade::SETTLED,
                },
            ));
        }
        let support_badges = match self.retentions() {
            Some((_, fade_retention)) if self.options.show_consumables => {
                faded(&mut self.animation.support_badges, clock, support_badges, fade_retention)
            }
            _ => support_badges.into_iter().map(|(_, command)| command).collect(),
        };

        let retentions = self.retentions();
        let mut ships_drawn = HashMap::new();
        for entity_id in &all_ship_ids {
            // Render any entity that we know is a ship (from arena state, vehicle
            // entity, or previously resolved species) OR that has a minimap position
            // (e.g. reinforcement wave bots in Operations that never entered the AOI).
            let is_known_ship = self.player_relations.contains_key(entity_id)
                || self.player_species.contains_key(entity_id)
                || controller.vehicle_props(*entity_id).is_some()
                || minimap_positions.contains_key(entity_id);
            if !is_known_ship {
                continue;
            }

            // Dead ships are emitted in the marker layer.
            if let Some(dead) = dead_ships.get(entity_id)
                && clock >= dead.clock
            {
                continue;
            }

            let relation = self.player_relations.get(entity_id).copied().unwrap_or(Relation::new(2));
            let color = ship_color_rgb(relation, self.division_mates.contains(entity_id));
            let species = self.player_species.get(entity_id).cloned();
            let player_name =
                if self.options.show_player_names { self.player_names.get(entity_id).cloned() } else { None };
            let ship_name =
                if self.options.show_ship_names { self.ship_display_names.get(entity_id).cloned() } else { None };

            let name_color =
                if self.options.show_armament { self.get_armament_color(entity_id, controller) } else { None };

            let minimap = minimap_positions.get(entity_id);
            let world = ship_positions.get(entity_id);
            let detected = minimap.map(|m| m.visible).unwrap_or(false);

            let vis_flags = controller.vehicle_props(*entity_id).and_then(|p| p.visibility_flags());

            // Get health fraction from entity
            let health_fraction = controller
                .vehicle_props(*entity_id)
                .and_then(|p| p.max_health().map(|max| (p.health() / max).clamp(0.0, 1.0)));
            let has_hp_bar = self.options.show_hp_bars && health_fraction.is_some();

            // Compute yaw: prefer minimap heading (more accurate for icon rotation)
            let minimap_yaw = minimap.map(|mm| std::f32::consts::FRAC_PI_2 - mm.heading.to_radians().value());
            let world_yaw = world.map(|t| t.yaw.value());

            // On friendlies and self the outline shows when the enemy can see
            // them. On enemies it is only meaningful in merged sessions, where
            // enemy icons render continuously from alt-perspective data;
            // without that, an enemy icon's mere presence already implies
            // detection and the outline is redundant. Builds with no
            // visibilityFlags property draw no outline rather than a wrong one.
            let is_spotted = vis_flags.is_some_and(|f| f.is_detected());
            let show_outline_for_relation = !relation.is_enemy() || self.has_merged_perspectives;
            let is_detected_teammate = is_spotted && show_outline_for_relation;

            let is_disconnected = is_player_disconnected_at(controller, *entity_id, clock);

            if detected {
                let yaw = minimap_yaw.or(world_yaw).unwrap_or(0.0);
                if let Some(mm) = minimap {
                    let px = self
                        .resolve_ship_px(*entity_id, &map_info, &ship_positions, &minimap_positions)
                        .unwrap_or_else(|| map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE));
                    let speed_raw = controller.vehicle_props(*entity_id).map(|p| p.server_speed_raw()).unwrap_or(0);
                    self.record_position(*entity_id, px, clock, speed_raw);
                    ships_drawn.insert(
                        *entity_id,
                        ShipLook { color: Some(color), visibility: ShipVisibility::Visible, opacity: 1.0 },
                    );
                    commands.push(DrawCommand::Ship {
                        entity_id: *entity_id,
                        pos: px,
                        yaw,
                        species: species.clone(),
                        color: Some(color),
                        visibility: ShipVisibility::Visible,
                        opacity: 1.0,
                        is_self: relation.is_self(),
                        player_name: player_name.clone(),
                        ship_name: ship_name.clone(),
                        is_detected_teammate,
                        is_disconnected,
                        name_color,
                    });
                    if has_hp_bar && let Some(frac) = health_fraction {
                        let fill_color = hp_bar_color(frac);
                        let health = retentions.and_then(|(retention, _)| {
                            observed(&mut self.animation.map_health, *entity_id, clock, frac, retention)
                        });
                        commands.push(DrawCommand::HealthBar {
                            entity_id: *entity_id,
                            pos: px,
                            fraction: frac,
                            fill_color,
                            background_color: HP_BAR_BG_COLOR,
                            background_alpha: HP_BAR_BG_ALPHA,
                            health,
                        });
                    }
                    if self.options.show_submarine_status
                        && species.as_deref() == Some("Submarine")
                        && let Some(depth) = self.submarine_depth(*entity_id, controller)
                    {
                        let battery = self.submarine_battery_fraction(*entity_id, controller);
                        commands.push(DrawCommand::SubmarineStatus {
                            entity_id: *entity_id,
                            pos: px,
                            battery,
                            depth,
                            has_hp_bar,
                        });
                    }
                    if self.options.show_pingers
                        && let Some(&(_, color)) = self.submarine_colors.get(entity_id)
                    {
                        commands.push(DrawCommand::SubmarineColor { entity_id: *entity_id, pos: px, color });
                    }
                }
            } else {
                // Undetected — use minimap position (last known)
                let yaw = minimap_yaw.or(world_yaw).unwrap_or(0.0);
                let px = if let Some(mm) = minimap {
                    map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE)
                } else {
                    continue;
                };
                ships_drawn.insert(
                    *entity_id,
                    ShipLook { color: None, visibility: ShipVisibility::Undetected, opacity: UNDETECTED_OPACITY },
                );
                commands.push(DrawCommand::Ship {
                    entity_id: *entity_id,
                    pos: px,
                    yaw,
                    species: species.clone(),
                    color: None,
                    visibility: ShipVisibility::Undetected,
                    opacity: UNDETECTED_OPACITY,
                    is_self: relation.is_self(),
                    player_name: None,
                    ship_name: None,
                    is_detected_teammate: false,
                    is_disconnected,
                    name_color: None,
                });
                if self.options.show_pingers
                    && let Some(&(_, color)) = self.submarine_colors.get(entity_id)
                {
                    commands.push(DrawCommand::SubmarineColor { entity_id: *entity_id, pos: px, color });
                }
            }
        }

        self.animation.drew_ships(ships_drawn);

        // 7. Planes
        if self.options.show_planes {
            let active_wards = controller.active_wards();
            for (plane_id, plane) in controller.active_planes() {
                let px = map_info.world_to_minimap(plane.position.to_world_pos(), MINIMAP_SIZE);

                let info = self.squadron_info.get(&plane_id);
                // Use player_relations to determine if the plane is enemy.
                // PlaneId::owner_id() extracts the ship entity_id from the packed plane ID.
                let owner_entity = plane.plane_id.owner_id();
                let is_enemy = self.player_relations.get(&owner_entity).map(|r| r.is_enemy()).unwrap_or_else(|| {
                    // Fallback: compare plane's absolute team_id against self player's team
                    self.self_team_id.map(|self_team| plane.team_id != self_team as u32).unwrap_or(false)
                });

                let icon_base = info.map(|i| i.icon_base.as_str()).unwrap_or("fighter");
                let icon_dir = info.map(|i| i.icon_dir).unwrap_or("consumables");
                let suffix = if is_enemy { "enemy" } else { "ally" };
                let icon_key = self.texts.intern(&format!("{}/{}_{}", icon_dir, icon_base, suffix));

                // Draw patrol circle from ward data (if this plane has an active ward)
                if let Some(ward) = active_wards.get(&plane_id) {
                    let ward_px = map_info.world_to_minimap(ward.position, MINIMAP_SIZE);
                    let space_size = map_info.space_size as f32;
                    let px_radius = (ward.radius.value() / space_size * MINIMAP_SIZE as f32) as i32;
                    let color = if is_enemy { TEAM1_COLOR } else { TEAM0_COLOR };
                    commands.push(DrawCommand::PatrolRadius {
                        plane_id,
                        pos: ward_px,
                        radius_px: px_radius,
                        color,
                        alpha: 0.12,
                    });
                }

                // Skip labels for consumable planes (catapult fighters, spotters) — too noisy
                let is_consumable = info.map(|i| i.is_consumable).unwrap_or(false);
                let player_name = if self.options.show_player_names && !is_consumable {
                    self.player_names.get(&owner_entity).cloned()
                } else {
                    None
                };
                let ship_name = if self.options.show_ship_names && !is_consumable {
                    self.ship_display_names.get(&owner_entity).cloned()
                } else {
                    None
                };

                commands.push(DrawCommand::Plane {
                    plane_id,
                    owner_entity_id: owner_entity,
                    pos: px,
                    icon_key,
                    player_name,
                    ship_name,
                });
            }
        }

        // 8. Active consumables
        if self.options.show_consumables || self.options.show_submarine_surveillance {
            let all_consumables = controller.active_consumables();
            for (entity_id, consumables) in &all_consumables {
                // Skip dead ships
                if let Some(dead) = dead_ships.get(entity_id)
                    && clock >= dead.clock
                {
                    continue;
                }
                // Skip ships not currently visible on the minimap
                let visible = minimap_positions.get(entity_id).map(|m| m.visible).unwrap_or(false);
                if !visible {
                    continue;
                }
                // Get ship position (prefer world position, fall back to minimap)
                let pos = if let Some(t) = ship_positions.get(entity_id) {
                    Some(map_info.world_to_minimap(t.pos, MINIMAP_SIZE))
                } else {
                    minimap_positions.get(entity_id).map(|mm| map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE))
                };
                let Some(pos) = pos else { continue };

                let relation = self.player_relations.get(entity_id).copied().unwrap_or(Relation::new(2));
                let is_friendly = relation.is_self() || relation.is_ally();

                // Check if this entity has an HP bar rendered
                let has_hp_bar = self.options.show_hp_bars
                    && controller.vehicle_props(*entity_id).is_some_and(|p| p.max_health().is_some());

                let mut icon_keys = Vec::new();
                for active in consumables {
                    let still_active = active.ends_at().is_some_and(|end| clock < end);
                    let past_start = clock.seconds() >= active.activated_at.seconds();
                    if !still_active || !past_start {
                        continue;
                    }

                    if self.options.show_consumables
                        && let Some(icon_key) = self.consumable_icon_key(*entity_id, active.consumable.clone())
                    {
                        icon_keys.push(icon_key);
                    }

                    let is_surveillance = matches!(active.consumable.known(), Some(Consumable::SubmarineSurveillance));
                    let show_radius = if is_surveillance {
                        self.options.show_submarine_surveillance
                    } else {
                        self.options.show_consumables
                    };
                    let is_fighter = matches!(
                        active.consumable.known(),
                        Some(Consumable::CallFighters | Consumable::CatapultFighter)
                    );
                    if !show_radius || is_fighter {
                        continue;
                    }
                    let Some(radius) =
                        self.get_consumable_radius(*entity_id, active.consumable.clone()).or_else(|| {
                            self.consumable_radius_from_ranges(controller, *entity_id, active.consumable.clone())
                        })
                    else {
                        continue;
                    };
                    let space_size = map_info.space_size as f32;
                    let px_radius = (radius.value() / 30.0 / space_size * MINIMAP_SIZE as f32) as i32;
                    let color = consumable_radius_color(&active.consumable, is_friendly);
                    if is_surveillance {
                        commands.push(DrawCommand::SubmarineSurveillanceRadius {
                            entity_id: *entity_id,
                            pos,
                            radius_px: px_radius,
                            color,
                            alpha: 0.15,
                        });
                    } else {
                        commands.push(DrawCommand::ConsumableRadius {
                            entity_id: *entity_id,
                            pos,
                            radius_px: px_radius,
                            color,
                            alpha: 0.15,
                        });
                    }
                }

                if !icon_keys.is_empty() {
                    commands.push(DrawCommand::ConsumableIcons {
                        entity_id: *entity_id,
                        pos,
                        icon_keys,
                        is_friendly,
                        has_hp_bar,
                    });
                }
            }
        }

        // 8a. Support consumables at the ships they were sent to
        commands.extend(support_badges);

        // 8b. Ship config circles (detection, main battery, secondary, radar, hydro, torpedo)
        if self.options.show_ship_config {
            for entity_id in &all_ship_ids {
                // Skip dead ships
                if let Some(dead) = dead_ships.get(entity_id)
                    && clock >= dead.clock
                {
                    continue;
                }

                // Get ship position
                let pos = if let Some(t) = ship_positions.get(entity_id) {
                    map_info.world_to_minimap(t.pos, MINIMAP_SIZE)
                } else if let Some(mm) = minimap_positions.get(entity_id) {
                    map_info.normalized_to_minimap(&mm.pos, MINIMAP_SIZE)
                } else {
                    continue;
                };

                let Some(player_name) = self.player_names.get(entity_id) else {
                    continue;
                };
                let player_name = player_name.clone();
                let is_self = self.player_relations.get(entity_id).map(|r| r.is_self()).unwrap_or(false);

                let Some(&ship_param_id) = self.ship_param_ids.get(entity_id) else {
                    continue;
                };
                let Some(ship_param) = GameParamProvider::game_param_by_id(self.game_params, ship_param_id) else {
                    continue;
                };
                let Some(vehicle) = ship_param.vehicle() else {
                    continue;
                };
                let species = ship_param.species().and_then(|s| s.known()).cloned();

                // Get vehicle props for ship config (modernizations, skills)
                let vehicle_props = controller.vehicle_props(*entity_id);

                // Look up the equipped hull upgrade name from replay data
                let hull_name = vehicle_props.as_ref().and_then(|props| {
                    let hull_id = props.ship_config().hull()?;
                    GameParamProvider::game_param_by_id(self.game_params, hull_id).map(|p| p.name().to_string())
                });

                // Use Vehicle::resolve_ranges to get all range data
                let mut ranges = vehicle.resolve_ranges(Some(self.game_params), hull_name.as_deref(), self.version);

                if let (Some(species), Some(props)) = (species, &vehicle_props) {
                    let cfg = props.ship_config();
                    let crew = props.crew_modifiers_compact_params();
                    let build = ResolvedBuild::from_ids(
                        ship_param_id,
                        cfg.units(),
                        cfg.modernization(),
                        crew.params_id(),
                        crew.learned_skills().for_species(&species),
                        cfg.exteriors(),
                        cfg.abilities(),
                        species,
                        self.version,
                        self.game_params,
                    );
                    if let Some(build) = build {
                        let vis = build.modifiers.coefficient("visibilityDistCoeff");
                        let gm = build.modifiers.coefficient("GMMaxDist");
                        let gs = build.modifiers.coefficient("GSMaxDist");
                        ranges.detection_km = ranges.detection_km.map(|km| km * vis);
                        ranges.air_detection_km = ranges.air_detection_km.map(|km| km * vis);
                        ranges.main_battery_m = ranges.main_battery_m.map(|m| m * gm);
                        ranges.secondary_battery_m = ranges.secondary_battery_m.map(|m| m * gs);
                    }
                }

                let space_size = map_info.space_size as f32;

                // Helper: convert meters to minimap pixel radius
                let meters_to_px = |m: f32| -> f32 { m / 30.0 / space_size * MINIMAP_SIZE as f32 };

                // Helper: convert km to minimap pixel radius
                let km_to_px = |km: f32| -> f32 { km * 1000.0 / 30.0 / space_size * MINIMAP_SIZE as f32 };

                // Check visibility filter for this ship
                if let Some(filter) = self.options.ship_config_visibility.filter_for(is_self, *entity_id) {
                    // Detection circle
                    if let Some(detection_km) = ranges.detection_km
                        && filter.detection
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: km_to_px(detection_km.value()),
                            color: ShipConfigCircleKind::Detection.style().0,
                            alpha: ShipConfigCircleKind::Detection.style().1,
                            dashed: ShipConfigCircleKind::Detection.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", detection_km.value()))),
                            kind: ShipConfigCircleKind::Detection,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }

                    // Main battery range
                    if let Some(main_battery_m) = ranges.main_battery_m
                        && filter.main_battery
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: meters_to_px(main_battery_m.value()),
                            color: ShipConfigCircleKind::MainBattery.style().0,
                            alpha: ShipConfigCircleKind::MainBattery.style().1,
                            dashed: ShipConfigCircleKind::MainBattery.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", main_battery_m.to_km().value()))),
                            kind: ShipConfigCircleKind::MainBattery,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }

                    // Secondary battery range
                    if let Some(secondary_m) = ranges.secondary_battery_m
                        && filter.secondary_battery
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: meters_to_px(secondary_m.value()),
                            color: ShipConfigCircleKind::SecondaryBattery.style().0,
                            alpha: ShipConfigCircleKind::SecondaryBattery.style().1,
                            dashed: ShipConfigCircleKind::SecondaryBattery.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", secondary_m.to_km().value()))),
                            kind: ShipConfigCircleKind::SecondaryBattery,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }

                    // Torpedo range
                    if let Some(torpedo_m) = ranges.torpedo_range_m
                        && filter.torpedo
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: meters_to_px(torpedo_m.value()),
                            color: ShipConfigCircleKind::TorpedoRange.style().0,
                            alpha: ShipConfigCircleKind::TorpedoRange.style().1,
                            dashed: ShipConfigCircleKind::TorpedoRange.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", torpedo_m.to_km().value()))),
                            kind: ShipConfigCircleKind::TorpedoRange,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }

                    // Radar range
                    if let Some(radar_m) = ranges.radar_m
                        && filter.radar
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: meters_to_px(radar_m.value()),
                            color: ShipConfigCircleKind::Radar.style().0,
                            alpha: ShipConfigCircleKind::Radar.style().1,
                            dashed: ShipConfigCircleKind::Radar.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", radar_m.to_km().value()))),
                            kind: ShipConfigCircleKind::Radar,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }

                    // Hydro range
                    if let Some(hydro_m) = ranges.hydro_m
                        && filter.hydro
                    {
                        commands.push(DrawCommand::ShipConfigCircle {
                            entity_id: *entity_id,
                            pos,
                            radius_px: meters_to_px(hydro_m.value()),
                            color: ShipConfigCircleKind::Hydro.style().0,
                            alpha: ShipConfigCircleKind::Hydro.style().1,
                            dashed: ShipConfigCircleKind::Hydro.style().2,
                            label: Some(self.texts.intern(&format!("{:.1} km", hydro_m.to_km().value()))),
                            kind: ShipConfigCircleKind::Hydro,
                            player_name: player_name.clone(),
                            is_self,
                        });
                    }
                }
            }
        }

        // Kill feed (replaced by stats-panel activity feed when visible)
        if self.options.show_kill_feed && !self.options.stats_panel_visible() {
            let kills = controller.kills();
            let mut recent_kills = Vec::new();
            let mut keys = Vec::new();
            for kill in kills.iter().rev() {
                // Skip kills where the victim isn't a known player (e.g. buildings in Operations)
                if !self.player_names.contains_key(&kill.victim) {
                    continue;
                }
                if clock >= kill.clock && clock <= kill.clock + KILL_FEED_DURATION {
                    recent_kills.push(self.kill_feed_entry(kill));
                    keys.push((kill.victim, kill.clock));
                    if recent_kills.len() >= 5 {
                        break;
                    }
                }
            }
            keys.reverse();
            let arrival = self.retentions().and_then(|(retention, _)| self.animation.kill_feed(clock, keys, retention));
            if !recent_kills.is_empty() {
                recent_kills.reverse();
                commands.push(DrawCommand::KillFeed { entries: recent_kills, arrival });
            }
        }

        // Chat overlay (replaced by stats-panel activity feed when visible)
        if self.options.show_chat && !self.options.stats_panel_visible() {
            let chat = controller.game_chat();
            let fade_duration = 5.0f32; // seconds to fade out
            let visible_duration = 30.0f32; // seconds before fading starts
            let max_messages = 10usize;

            let mut chat_entries = Vec::new();
            for msg in chat.iter().rev() {
                let age = clock.seconds() - msg.clock.seconds();
                if age < 0.0 {
                    continue;
                }
                let total_visible = visible_duration + fade_duration;
                if age > total_visible {
                    continue;
                }
                let opacity = if age > visible_duration {
                    1.0 - ((age - visible_duration) / fade_duration).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                chat_entries.push(self.chat_entry(msg, opacity));
                if chat_entries.len() >= max_messages {
                    break;
                }
            }
            if !chat_entries.is_empty() {
                chat_entries.reverse();
                commands.push(DrawCommand::ChatOverlay { entries: chat_entries });
            }
        }

        // 10. Timer / Pre-battle countdown
        if self.options.show_timer {
            let stage = controller.battle_stage();
            let remaining = controller.time_remaining_at(clock);

            match stage {
                Some(BattleStage::Battle) => {
                    // BattleStage::Battle (raw value 1) = pre-battle countdown period
                    if let Some(seconds) = remaining.map(TimeRemaining::shown_seconds)
                        && seconds > 0
                    {
                        commands.push(DrawCommand::PreBattleCountdown { seconds });
                    }
                }
                _ => {
                    // BattleStage::Waiting (raw value 0) = battle active, or stage unknown
                    let elapsed = clock.to_elapsed(controller.battle_start_clock().unwrap_or(GameClock(0.0)));
                    commands.push(DrawCommand::Timer {
                        time_remaining: remaining.map(TimeRemaining::shown_seconds),
                        elapsed,
                        remaining,
                    });
                }
            }
        }

        // 11. Battle result overlay (shown as soon as winner is known)
        if let Some(wt) = controller.winning_team() {
            let (result, color) = match (self.self_team_id, wt) {
                (Some(self_t), wt) if wt >= 0 && wt == self_t as i8 => {
                    (BattleResult::Victory, [76, 232, 170]) // green
                }
                (Some(_), wt) if wt >= 0 => {
                    (BattleResult::Defeat, [254, 77, 42]) // red
                }
                _ => (BattleResult::Draw, [255, 165, 0]), // orange
            };
            let finish_type = controller.finish_type().cloned();
            commands.push(DrawCommand::BattleResultOverlay { result, finish_type, color, subtitle_above: false });
        }

        // 12. Stats panel (right side panel with ship HP, damage, ribbons, activity).
        // Emitted beside the rosters when both are asked for, so a baked track
        // holds both and the viewer picks one; `stats_panel_visible` decides
        // which is drawn.
        if self.options.show_stats_panel {
            let panel_x = MINIMAP_SIZE as i32;
            let panel_w = STATS_PANEL_WIDTH as i32;
            // The score bar spans only the minimap width, not this side strip, so
            // the panel's top is free. Start the header near the top (a small pad
            // matching the score-bar pill inset) instead of below the HUD, which
            // moves the block up and frees vertical room for the ribbon grid.
            let stats_top = 4i32;

            // Panel background
            commands.push(DrawCommand::StatsPanel { x: panel_x, width: panel_w });

            // Ship silhouette + HP
            let (self_hp, ship_param_id, self_heal_availability) = self
                .self_entity_id
                .and_then(|eid| {
                    let props = controller.vehicle_props(eid)?;
                    let max = props.max_health()?;
                    let cur = props.health();
                    let healable = props.regeneration_health().max(0.0).min((max - cur).max(0.0));
                    let inventories = controller.consumable_inventories();
                    let active = controller.active_consumables();
                    let clock = controller.clock();
                    let healable_per_charge = heal_bright_amount(&active, &inventories, eid, clock, max)
                        .map(|b| healable.min(b))
                        .unwrap_or(healable);
                    let param_id = self.ship_param_ids.get(&eid).copied();
                    let is_dead = cur <= 0.0;
                    let heal_availability =
                        consumable_availability(&active, &inventories, eid, clock, is_dead, is_heal_consumable);
                    let hp = HitPoints { current: cur, max, healable, healable_per_charge };
                    Some((Some(hp), param_id, heal_availability))
                })
                // Nothing is known about a ship whose max health has not arrived.
                .unwrap_or((None, None, ConsumableAvailability::Unavailable));

            let (self_player_name, self_ship_name, self_clan_tag, self_clan_color) = self
                .self_entity_id
                .map(|eid| {
                    (
                        self.player_names.get(&eid).cloned(),
                        self.ship_display_names.get(&eid).cloned(),
                        self.player_clan_tags.get(&eid).cloned(),
                        self.player_clan_colors.get(&eid).copied().flatten(),
                    )
                })
                .unwrap_or_default();

            commands.push(DrawCommand::StatsSilhouette {
                x: panel_x,
                y: stats_top,
                width: panel_w,
                height: 110,
                ship_param_id,
                hp: self_hp.map(Arc::new),
                heal_availability: self_heal_availability,
                player_name: self_player_name,
                clan_tag: self_clan_tag,
                clan_color: self_clan_color,
                ship_name: self_ship_name,
                #[cfg(feature = "rendering")]
                silhouette: self.self_silhouette.clone(),
            });

            // Damage breakdown: group by weapon type for enemy, spotting, and potential
            let damage_stats = controller.self_damage_stats();
            let mut enemy_groups: HashMap<&str, f64> = HashMap::new();
            let mut spot_groups: HashMap<&str, f64> = HashMap::new();
            let mut agro_groups: HashMap<&str, f64> = HashMap::new();
            for ((weapon, cat), entry) in damage_stats {
                let groups = match cat.known() {
                    Some(DamageStatCategory::Enemy) => &mut enemy_groups,
                    Some(DamageStatCategory::Spot) => &mut spot_groups,
                    Some(DamageStatCategory::Agro) => &mut agro_groups,
                    _ => continue,
                };
                let group = weapon_group_label(weapon);
                *groups.entry(group).or_default() += entry.total;
            }

            fn build_sorted_breakdowns(
                texts: &mut TextInterner,
                groups: HashMap<&str, f64>,
            ) -> Arc<Vec<DamageBreakdownEntry>> {
                let mut v: Vec<DamageBreakdownEntry> = groups
                    .into_iter()
                    .filter(|(_, dmg)| *dmg > 0.0)
                    .map(|(label, damage)| DamageBreakdownEntry { label: texts.intern(label), damage })
                    .collect();
                v.sort_by(|a, b| b.damage.partial_cmp(&a.damage).unwrap_or(std::cmp::Ordering::Equal));
                Arc::new(v)
            }

            let breakdowns = build_sorted_breakdowns(&mut self.texts, enemy_groups);
            let spotting_breakdowns = build_sorted_breakdowns(&mut self.texts, spot_groups);
            let potential_breakdowns = build_sorted_breakdowns(&mut self.texts, agro_groups);
            let damage_spotting: f64 = spotting_breakdowns.iter().map(|e| e.damage).sum();
            let damage_potential: f64 = potential_breakdowns.iter().map(|e| e.damage).sum();

            // Dynamic layout: header (22px) + breakdown rows (18px each) + spot/pot headers+breakdowns + padding
            let spot_rows = 1 + spotting_breakdowns.len() as i32;
            let pot_rows = 1 + potential_breakdowns.len() as i32;
            let damage_section_height = 22 + breakdowns.len() as i32 * 18 + (spot_rows + pot_rows) * 18 + 12;

            commands.push(DrawCommand::StatsDamage {
                x: panel_x,
                y: stats_top + 80,
                width: panel_w,
                breakdowns,
                damage_spotting,
                spotting_breakdowns,
                damage_potential,
                potential_breakdowns,
            });

            // Ribbons: stable icon-position order, resolve localized display names
            let self_ribbons = controller.self_ribbons();
            let mut ribbons: Vec<RibbonCount> = self_ribbons
                .iter()
                .map(|(ribbon, &count)| {
                    let translation = ribbon.translation_key().and_then(|key| {
                        wowsunpack::game_params::translations::translate_ribbon(
                            key,
                            self.game_params as &dyn ResourceLoader,
                        )
                    });
                    let (display_name, icon_key, is_subribbon) = match translation {
                        Some(t) => (self.texts.intern(&t.display_name), self.texts.intern(&t.icon_key), t.is_subribbon),
                        None => (self.texts.intern(ribbon_fallback_name(ribbon)), SharedText::default(), false),
                    };
                    RibbonCount { ribbon: *ribbon, count, display_name, icon_key, is_subribbon }
                })
                .collect();

            {
                use crate::panel_math::order_ribbon_keys;
                let mut keys: Vec<String> =
                    ribbons.iter().filter_map(|rc| rc.ribbon.translation_key().map(str::to_string)).collect();
                order_ribbon_keys(&mut keys);
                let rank = |rc: &RibbonCount| {
                    rc.ribbon.translation_key().and_then(|k| keys.iter().position(|kk| kk == k)).unwrap_or(usize::MAX)
                };
                ribbons.sort_by_key(|rc| rank(rc));
            }
            let ribbon_y = stats_top + 80 + damage_section_height;
            let ribbon_count = ribbons.len();
            commands.push(DrawCommand::StatsRibbons { x: panel_x, y: ribbon_y, width: panel_w, ribbons });

            // Activity feed: merge kills + chat sorted by game clock,
            // respecting the user's individual toggle preferences.
            let mut activity_entries: Vec<ActivityFeedEntry> = Vec::new();
            if self.options.show_kill_feed {
                for kill in controller.kills() {
                    if !self.player_names.contains_key(&kill.victim) {
                        continue;
                    }
                    let kind = ActivityFeedKind::Kill(self.kill_feed_entry(kill));
                    activity_entries.push(ActivityFeedEntry {
                        clock: kill.clock,
                        kind,
                        reveal: activity_feed::reveal(clock - kill.clock, self.playback_rate),
                        shade: RowShade::Plain,
                    });
                }
            }
            // Add chat messages
            if self.options.show_chat {
                for msg in controller.game_chat() {
                    if msg.clock > clock {
                        continue;
                    }
                    activity_entries.push(ActivityFeedEntry {
                        clock: msg.clock,
                        reveal: activity_feed::reveal(clock - msg.clock, self.playback_rate),
                        shade: RowShade::Plain,
                        kind: ActivityFeedKind::Chat(self.chat_entry(msg, 1.0)),
                    });
                }
            }
            // Sort merged entries by game clock
            activity_entries.sort_by_key(|a| a.clock);
            for (index, entry) in activity_entries.iter_mut().enumerate() {
                entry.shade = RowShade::from_feed_index(index);
            }

            let inner_w = panel_w - 16;
            let per_row = (inner_w / STATS_RIBBON_CELL_W).max(1);
            let rows = ((ribbon_count as i32) + per_row - 1) / per_row;
            let ribbon_section_height = rows * STATS_RIBBON_ROW_H + 8;
            let feed_y = ribbon_y + ribbon_section_height;
            let feed_height = (MINIMAP_SIZE as i32 + HUD_HEIGHT as i32) - feed_y;
            commands.push(DrawCommand::StatsActivityFeed {
                x: panel_x,
                y: feed_y,
                width: panel_w,
                height: feed_height.max(0),
                entries: activity_entries,
            });
        }

        if self.options.show_team_rosters {
            self.emit_team_rosters(controller, clock, &mut commands);
        }

        // Tracks keep frames for as long as they play, so drop the spare
        // capacity the pushes left.
        commands.shrink_to_fit();
        commands
    }

    fn emit_team_rosters(
        &mut self,
        controller: &BattleView<'_>,
        frame_clock: GameClock,
        commands: &mut Vec<DrawCommand>,
    ) {
        use crate::draw_command::ChargeCount as CmdChargeCount;
        use crate::draw_command::RosterConsumable;
        use crate::draw_command::RosterSide;

        let dead = controller.dead_ships();
        let active = controller.active_consumables();
        let inventories = controller.consumable_inventories();
        let clock = controller.clock();

        // The same supports and sonar marks the map draws beside the ships.
        let mut badges: HashMap<EntityId, Vec<RosterBadge>> = HashMap::new();
        for support in self.supports(controller, clock) {
            if support.phase == SupportPhase::Delivery {
                continue;
            }
            badges
                .entry(support.target)
                .or_default()
                .push(RosterBadge::Support(self.support_buff(controller, &support)));
        }
        for mark in self.live_ping_marks(controller, clock) {
            badges.entry(mark.target).or_default().push(RosterBadge::PingMark {
                hits: mark.hits,
                color: mark.color,
                remaining: Seconds::new(mark.expires_at - clock),
            });
        }

        // The recording player's damage comes from receiveDamageStat, as in the
        // battle report: receiveDamagesOnShip only covers targets inside the
        // client's area of interest, so it misses fire and flooding on distant
        // ships.
        let self_damage_stats = controller.self_damage_stats();
        let self_damage: Option<f32> = (!self_damage_stats.is_empty()).then(|| {
            self_damage_stats
                .iter()
                .filter(|((_, category), _)| matches!(category.known(), Some(DamageStatCategory::Enemy)))
                .map(|(_, entry)| entry.total)
                .sum::<f64>() as f32
        });

        let mut friendly: Vec<RosterRow> = Vec::new();
        let mut enemy: Vec<RosterRow> = Vec::new();

        // Iterate player metadata directly (rather than self.player_relations) so
        // every player surfaced by onArenaStateReceived appears in the roster
        // immediately, even before the primary perspective has spotted them.
        // Merged replays therefore display both teams' full lineup from the
        // start. Live HP and consumable inventory fill in once we have a
        // VehicleEntity for the player (either from the primary's view or from
        // the alt-perspective stream forwarded by `MergedReplays`).
        for player in controller.player_entities().values() {
            let entity_id = player.initial_state().entity_id();
            let relation = player.relation();
            let is_recorder = relation.is_self();

            let vehicle_props = controller.vehicle_props(entity_id);
            let cached_max_health = self.vehicle_facts.get(&entity_id).and_then(|facts| facts.max_health);
            // Prefer live entity HP. Fall back to the scanned EntityCreate
            // value when the live entity isn't tracked yet (merged sessions
            // before primary spotting) or hasn't received its first maxHealth
            // broadcast (some ships only get it on first damage).
            let hp = vehicle_props
                .as_ref()
                .and_then(|props| {
                    let max = props.max_health()?;
                    let current = props.health();
                    let healable = props.regeneration_health().max(0.0).min((max - current).max(0.0));
                    Some(HitPoints { current, max, healable, healable_per_charge: healable })
                })
                .or_else(|| {
                    cached_max_health.map(|max| HitPoints {
                        current: max,
                        max,
                        healable: 0.0,
                        healable_per_charge: 0.0,
                    })
                })
                .map(|hp| HitPoints {
                    healable_per_charge: heal_bright_amount(&active, &inventories, entity_id, clock, hp.max)
                        .map(|bright| hp.healable.min(bright))
                        .unwrap_or(hp.healable),
                    ..hp
                });
            let is_dead = dead.contains_key(&entity_id) || hp.is_some_and(|hp| hp.current <= 0.0);
            let heal_availability =
                consumable_availability(&active, &inventories, entity_id, clock, is_dead, is_heal_consumable);
            // Same source as the yellow ship-icon outline: visibilityFlags on
            // the live VehicleEntity.
            let is_spotted =
                vehicle_props.as_ref().and_then(|props| props.visibility_flags()).is_some_and(|f| f.is_detected());
            let is_disconnected = !is_dead && is_player_disconnected_at(controller, entity_id, clock);

            // Kills at the current clock: filter the global kill list by
            // killer and clock. Damage at the current clock: sum the merged
            // damage events for this entity that have already happened.
            let kills =
                controller.kills().iter().filter(|k| k.killer == Some(entity_id) && k.clock <= clock).count() as u32;
            let (observed_damage, last_damage_clock): (f32, Option<f32>) = self
                .damage_events
                .get(&entity_id)
                .map(|events| {
                    let mut sum = 0.0f32;
                    let mut last = None;
                    for e in events.iter().take_while(|e| e.clock <= clock) {
                        sum += e.amount;
                        last = Some(e.clock.0);
                    }
                    (sum, last)
                })
                .unwrap_or((0.0, None));
            let damage_dealt = match self_damage {
                Some(total) if is_recorder => total,
                _ => observed_damage,
            };
            let seconds_since_damage = last_damage_clock.map(|c| (clock.0 - c).max(0.0));

            let (ship_name, player_name) = self.roster_names(entity_id, player);
            let clan_tag = match self.player_clan_tags.get(&entity_id) {
                Some(tag) => Some(tag.clone()),
                None => {
                    let c = player.initial_state().clan();
                    (!c.is_empty()).then(|| self.texts.intern(&self.options.player_names.clan_tag(c)))
                }
            };
            let clan_color = self.player_clan_colors.get(&entity_id).copied().flatten().or_else(|| {
                let raw = player.initial_state().clan_color();
                (raw != 0).then_some([((raw & 0xFF0000) >> 16) as u8, ((raw & 0xFF00) >> 8) as u8, (raw & 0xFF) as u8])
            });
            let ship_param_id = Some(player.vehicle().id());
            // Ship-class icon key: the species name (e.g. "Destroyer"). A
            // viewer uses this to look up the same icon the minimap draws
            // beside a ship.
            let species = player.vehicle().species().and_then(|s| s.known()).copied();
            let class_icon_key = species.map(|s| self.texts.intern(s.name()));

            let consumables: Vec<RosterConsumable> = inventories
                .get(&entity_id)
                .map(|slots| {
                    slots
                        .iter()
                        .map(|slot| {
                            // Dead ships can't have a consumable running; stop the
                            // countdown the instant they go down rather than letting
                            // it tick to zero.
                            let active_remaining_secs = if is_dead {
                                None
                            } else {
                                active.get(&entity_id).and_then(|list| {
                                    list.iter()
                                        .filter(|a| a.consumable.known() == slot.consumable.known())
                                        .filter_map(|a| a.ends_at())
                                        .map(|end| end - clock)
                                        .find(|remaining| *remaining > 0.0)
                                })
                            };
                            let text = self.consumable_text(&slot.icon_key);
                            let display_name =
                                text.name.unwrap_or_else(|| self.texts.intern(&slot.consumable_type_raw));
                            let availability =
                                consumable_availability(&active, &inventories, entity_id, clock, is_dead, |c| {
                                    c.known() == slot.consumable.known()
                                });
                            RosterConsumable {
                                icon_key: text.icon_key,
                                display_name,
                                description: text.description,
                                total_charges: CmdChargeCount::from(slot.total_charges),
                                charges_used: slot.charges_used,
                                work_time_secs: slot.work_time,
                                reload_time_secs: slot.reload_time,
                                active_remaining_secs,
                                availability,
                                activated_at: None,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            let team_id = player.initial_state().team_id();
            let row = RosterRow {
                entity_id,
                team_id,
                player_name,
                clan_tag,
                clan_color,
                ship_name,
                ship_param_id,
                class_icon_key,
                species,
                hp,
                heal_availability,
                is_dead,
                is_self: is_recorder || self.division_mates.contains(&entity_id),
                is_spotted,
                is_disconnected,
                kills,
                damage_dealt,
                seconds_since_damage,
                consumables,
                badges: if is_dead { Vec::new() } else { badges.remove(&entity_id).unwrap_or_default() },
                health: None,
                place: None,
                sunk_at: None,
                badge_fades: Vec::new(),
                ending_badges: Vec::new(),
            };

            if relation.is_enemy() {
                enemy.push(row);
            } else {
                friendly.push(row);
            }
        }

        // Mirrors the replay inspector's default ordering: ship species first
        // (CV/BB/CA/DD/SS via the Species enum's variant order), then ship
        // identity, then player name. Dead ships sink to the bottom of each
        // team but keep the same intra-group ordering.
        let sort_key = |row: &RosterRow| {
            (row.is_dead, row.species, row.ship_param_id.map(|id| id.raw()).unwrap_or(0), row.player_name.clone())
        };
        friendly.sort_by_key(sort_key);
        enemy.sort_by_key(sort_key);

        // Roster panels live in dedicated gutters, flanking the minimap.
        // Canvas layout (when both rosters and stats panel are off): just the
        // minimap occupies 0..MINIMAP_SIZE. With rosters on, the consumer
        // (replay renderer / video export) widens the canvas to include
        // TEAM_ROSTER_WIDTH on each side; the friendly roster sits at x=0 and
        // the enemy roster at x=MINIMAP_SIZE+TEAM_ROSTER_WIDTH.
        let roster_w = crate::TEAM_ROSTER_WIDTH as i32;
        let roster_h = MINIMAP_SIZE as i32;
        let roster_y = HUD_HEIGHT as i32;
        match self.retentions() {
            Some((retention, fade_retention)) => self.animation.rosters(
                frame_clock,
                [&mut friendly, &mut enemy],
                roster_w as f32,
                roster_h as f32,
                retention,
                fade_retention,
            ),
            None => {
                for row in friendly.iter_mut().chain(&mut enemy) {
                    row.badge_fades = vec![transition::Fade::SETTLED; row.badges.len()];
                }
            }
        }
        friendly.shrink_to_fit();
        enemy.shrink_to_fit();
        if !friendly.is_empty() {
            commands.push(DrawCommand::TeamRoster {
                side: RosterSide::Friendly,
                x: 0,
                y: roster_y,
                width: roster_w,
                height: roster_h,
                rows: friendly,
            });
        }
        if !enemy.is_empty() {
            commands.push(DrawCommand::TeamRoster {
                side: RosterSide::Enemy,
                x: roster_w + MINIMAP_SIZE as i32,
                y: roster_y,
                width: roster_w,
                height: roster_h,
                rows: enemy,
            });
        }
    }
}

/// English fallback name for a ribbon when translation is unavailable.
/// True if the most recent connection-change event for this player at or
/// before `clock` is `Disconnected`. Returns false when there are no events
/// recorded (player has been connected since arena start).
fn is_player_disconnected_at(controller: &BattleView<'_>, entity_id: EntityId, clock: GameClock) -> bool {
    let Some(player) = controller.player_entities().get(&entity_id) else {
        return false;
    };
    let threshold = clock.to_duration();
    let events = player.connection_change_info();
    events
        .iter()
        .rev()
        .find(|info| info.at_game_duration() <= threshold)
        .map(|info| info.event_kind() == ConnectionChangeKind::Disconnected)
        .unwrap_or(false)
}

fn ribbon_fallback_name(ribbon: &wowsunpack::game_types::Ribbon) -> &'static str {
    use wowsunpack::game_types::Ribbon;
    match ribbon {
        Ribbon::Penetration => "Pen",
        Ribbon::Citadel => "Citadel",
        Ribbon::OverPenetration => "Overpen",
        Ribbon::NonPenetration => "Shatter",
        Ribbon::Ricochet => "Ricochet",
        Ribbon::SecondaryHit => "Sec Hit",
        Ribbon::TorpedoHit => "Torp Hit",
        Ribbon::TorpedoProtectionHit => "Torp Belt",
        Ribbon::SetFire => "Fire",
        Ribbon::Flooding => "Flood",
        Ribbon::PlaneShotDown => "Plane",
        Ribbon::Incapacitation => "Incap",
        Ribbon::Spotted => "Spotted",
        Ribbon::Captured => "Cap",
        Ribbon::AssistedInCapture => "Assist Cap",
        Ribbon::Defended => "Defended",
        Ribbon::Destroyed => "Destroyed",
        Ribbon::DiveBombPenetration => "Bomb Pen",
        Ribbon::RocketPenetration => "Rocket Pen",
        Ribbon::RocketNonPenetration => "Rocket Sht",
        Ribbon::RocketTorpedoProtectionHit => "Rocket Belt",
        Ribbon::DepthChargeHit => "DC Hit",
        Ribbon::ShotDownByAircraft => "Air Kill",
        Ribbon::BuffSeized => "Buff",
        Ribbon::SonarOneHit => "Sonar 1",
        Ribbon::SonarTwoHits => "Sonar 2",
        Ribbon::SonarNeutralized => "Sonar Neut",
        Ribbon::MainCaliber => "Main Bty",
        Ribbon::Bomb => "Bomb",
        Ribbon::Suppressed => "Suppressed",
        Ribbon::BuildingKill => "Bldg Kill",
        Ribbon::BombOverPenetration => "Bomb Overpen",
        Ribbon::BombNonPenetration => "Bomb Shatter",
        Ribbon::BombRicochet => "Bomb Ric",
        Ribbon::Rocket => "Rocket",
        Ribbon::BombTorpedoProtectionHit => "Bomb Belt",
        Ribbon::Drop => "Drop",
        Ribbon::RocketRicochet => "Rocket Ric",
        Ribbon::RocketOverPenetration => "Rocket Overpen",
        Ribbon::WaveKillTorpedo => "Wave Kill Torp",
        Ribbon::WaveCutWave => "Wave Cut",
        Ribbon::WaveHitVehicle => "Wave Hit",
        Ribbon::AcousticHitVehicleNew => "Sonar New",
        Ribbon::AcousticHitVehicleCurr => "Sonar Curr",
        Ribbon::AcousticHitVehicleBlock => "Sonar Block",
        Ribbon::Acid => "Acid",
        Ribbon::DepthChargeFullDamage => "DC Full",
        Ribbon::DepthChargePartialDamage => "DC Partial",
        Ribbon::Mine => "Mine",
        Ribbon::DeminingMine => "Demine",
        Ribbon::DeminingMinefield => "Demine Field",
        Ribbon::TorpedoPhotonHit => "Photon Torp",
        Ribbon::TorpedoPhotonSplash => "Photon Splash",
        Ribbon::AimPulseTorpedoPhoton => "Photon Pulse",
        Ribbon::PhaserLaser => "Phaser",
        Ribbon::ShieldHit => "Shield Hit",
        Ribbon::ShieldRemoved => "Shield Down",
        Ribbon::Assist => "Assist",
        Ribbon::Missile => "Missile",
        Ribbon::ShotDownMissile => "Missile Kill",
        Ribbon::Wave => "Wave",
        Ribbon::TorpedoPhoton => "Photon",
        Ribbon::Shield => "Shield",
        Ribbon::Unknown(_) => "???",
    }
}

/// Format time-to-win as "M:SS" or "-:--" if no cap income.
fn format_score_timer(current_score: i64, win_score: i64, pps: f64) -> Option<String> {
    let remaining = win_score - current_score;
    if remaining <= 0 {
        return Some("0:00".to_string());
    }
    if pps <= 0.0 {
        return Some("-:--".to_string());
    }
    let seconds = (remaining as f64 / pps).ceil() as i64;
    let mins = seconds / 60;
    let secs = seconds % 60;
    Some(format!("{}:{:02}", mins, secs))
}

/// Get the capture point / building color relative to the recording player.
///
/// `team_id` is the raw game team (0 or 1), `self_team_id` is the recording player's
/// raw team. Same team = green (friendly), other team = red (enemy), neutral = white.
/// Map a capture point's team_id to a flag icon key ("ally", "enemy", or "neutral").
fn cap_point_flag_key(team_id: i64, self_team_id: Option<i64>) -> &'static str {
    if team_id < 0 {
        return "neutral";
    }
    match self_team_id {
        Some(self_team) if team_id == self_team => "ally",
        Some(_) => "enemy",
        None => "neutral",
    }
}

fn cap_point_color(team_id: i64, self_team_id: Option<i64>) -> [u8; 3] {
    if team_id < 0 {
        return [255, 255, 255]; // neutral
    }
    match self_team_id {
        Some(self_team) if team_id == self_team => TEAM0_COLOR, // friendly
        Some(_) => TEAM1_COLOR,                                 // enemy
        None => {
            // Fallback before we know self_team_id: use raw mapping
            match team_id {
                0 => TEAM0_COLOR,
                _ => TEAM1_COLOR,
            }
        }
    }
}

/// The ships `shooter` might aim at among `ships`: each is opposing when both teams are known
/// and differ. A ship whose team is unknown opposes nobody, so it is never named.
fn aim_candidates<'a>(
    shooter: EntityId,
    ships: &'a [(EntityId, WorldPos)],
    teams: &'a HashMap<EntityId, TeamId>,
) -> impl Iterator<Item = AimCandidate> + 'a {
    let shooter_team = teams.get(&shooter).copied();
    ships.iter().map(move |&(entity_id, pos)| AimCandidate {
        entity_id,
        pos,
        opposing: shooter_team.zip(teams.get(&entity_id)).is_some_and(|(shooter, other)| shooter != *other),
    })
}

/// Get the ship color as an RGB array based on relation and division membership.
fn ship_color_rgb(relation: Relation, is_division_mate: bool) -> [u8; 3] {
    if relation.is_self() {
        [255, 255, 255]
    } else if is_division_mate {
        [255, 215, 0] // Gold
    } else if relation.is_ally() {
        [76, 232, 170]
    } else {
        [254, 77, 42]
    }
}

/// Get the health bar fill color based on health fraction.
fn hp_bar_color(fraction: f32) -> [u8; 3] {
    if fraction > 0.66 {
        HP_BAR_FULL_COLOR
    } else if fraction > 0.33 {
        HP_BAR_MID_COLOR
    } else {
        HP_BAR_LOW_COLOR
    }
}

fn species_key(species: &Recognized<Species>) -> Option<String> {
    species.known().map(|s| s.name()).or_else(|| species.unknown().map(String::as_str)).map(String::from)
}

/// Compute the world position of a torpedo at `elapsed` seconds after launch.
///
/// For straight-running torpedoes: `origin + direction * elapsed`.
/// For maneuvering (S-turn) torpedoes: the torpedo turns from its initial heading
/// toward `target_yaw` at `yaw_speed` rad/s, then continues straight.
/// The position during the turn is computed analytically via arc integration.
fn torpedo_position(torp: &TorpedoData, elapsed: f32) -> WorldPos {
    let maneuver = match torp.maneuver_dump {
        Some(ref m) => m,
        None => return WorldPos(*torp.origin + *torp.direction * elapsed),
    };

    let speed = (torp.direction.x * torp.direction.x + torp.direction.z * torp.direction.z).sqrt();
    if speed < 1e-6 {
        return torp.origin;
    }

    let initial_yaw = torp.direction.x.atan2(torp.direction.z);
    let yaw_delta = maneuver.target_yaw - initial_yaw;
    if yaw_delta.abs() < 1e-6 || maneuver.yaw_speed.abs() < 1e-6 {
        // No actual turn needed
        return WorldPos(*torp.origin + *torp.direction * elapsed);
    }

    let sign: f32 = if yaw_delta > 0.0 { 1.0 } else { -1.0 };
    let w = sign * maneuver.yaw_speed; // signed angular velocity
    let turn_dur = yaw_delta.abs() / maneuver.yaw_speed;

    if elapsed < turn_dur {
        // During the turn: analytical arc integral
        // x(t) = ox + (speed/w) * (-cos(initial_yaw + w*t) + cos(initial_yaw))
        // z(t) = oz + (speed/w) * ( sin(initial_yaw + w*t) - sin(initial_yaw))
        let ratio = speed / w;
        let yaw_t = initial_yaw + w * elapsed;
        WorldPos::new(
            torp.origin.x + ratio * (-yaw_t.cos() + initial_yaw.cos()),
            torp.origin.y,
            torp.origin.z + ratio * (yaw_t.sin() - initial_yaw.sin()),
        )
    } else {
        // After the turn: compute turn endpoint, then extrapolate straight
        let ratio = speed / w;
        let turn_end = WorldPos::new(
            torp.origin.x + ratio * (-maneuver.target_yaw.cos() + initial_yaw.cos()),
            torp.origin.y,
            torp.origin.z + ratio * (maneuver.target_yaw.sin() - initial_yaw.sin()),
        );
        let straight_t = elapsed - turn_dur;
        WorldPos::new(
            turn_end.x + speed * maneuver.target_yaw.sin() * straight_t,
            turn_end.y,
            turn_end.z + speed * maneuver.target_yaw.cos() * straight_t,
        )
    }
}

/// Pair support activations, sorted by clock, with the records of the buff
/// they carry on one ship, in the order applied: each activation takes the
/// first unclaimed record applied at or after it and at most `limit` seconds
/// later, or none.
fn pair_supports_with_buffs<'a>(
    sent_at: &[GameClock],
    records: &[&'a BuffRecord],
    limit: f32,
) -> Vec<Option<&'a BuffRecord>> {
    let mut next = 0;
    sent_at
        .iter()
        .map(|activated_at| {
            while records.get(next).is_some_and(|record| record.buff.applied_at < *activated_at) {
                next += 1;
            }
            let landed = records.get(next).copied().filter(|record| record.buff.applied_at - *activated_at <= limit);
            if landed.is_some() {
                next += 1;
            }
            landed
        })
        .collect()
}

/// Build the icon base name from species, consumable flag, and ammo type.
fn species_to_icon_base(species: Species, is_consumable: bool, ammo_type: Option<&str>) -> String {
    use convert_case::Case;
    use convert_case::Casing;

    let ammo = ammo_type.map(|ammo_type| match ammo_type.to_case(Case::Snake).as_str() {
        "sea_mine" => "mine".to_owned(),
        "depthcharge" => "depth_charge".to_owned(),
        other => other.to_owned(),
    });
    if is_consumable {
        // The consumables marker directory holds only bomber, fighter,
        // fighter_upgrade, scout and smoke icons, so a consumable dive bomber
        // uses `bomber` whatever its payload.
        match species {
            Species::Dive => "bomber".to_string(),
            species => species.name().to_case(Case::Snake),
        }
    } else {
        match (species, ammo.as_deref()) {
            (Species::Fighter, Some(ammo)) => format!("fighter_{ammo}"),
            (Species::Fighter, None) => "fighter".to_string(),
            (Species::Dive, Some(ammo)) => format!("bomber_{ammo}"),
            (Species::Dive, None) => "bomber".to_string(),
            (Species::Bomber, Some("torpedo_deepwater")) => "torpedo_deepwater".to_string(),
            (Species::Bomber, _) => "torpedo_regular".to_string(),
            (Species::Skip, Some(ammo)) => format!("skip_{ammo}"),
            (Species::Skip, None) => "skip".to_string(),
            (Species::Airship | Species::Auxiliary, _) => "auxiliary".to_string(),
            (_, Some(ammo)) => format!("fighter_{ammo}"),
            (_, None) => "fighter".to_string(),
        }
    }
}

/// Map a Building species to its icon type.
fn species_to_building_icon_type(species: &Species) -> Option<BuildingIconType> {
    match species {
        Species::AirBase => Some(BuildingIconType::Airbase),
        Species::AntiAircraft => Some(BuildingIconType::AirDefence),
        Species::CoastalArtillery | Species::Complex => Some(BuildingIconType::Artillery),
        Species::Generator => Some(BuildingIconType::Generator),
        Species::SensorTower => Some(BuildingIconType::Radar),
        Species::SpaceStation => Some(BuildingIconType::Station),
        Species::Military => Some(BuildingIconType::Supply),
        Species::RayTower => Some(BuildingIconType::Tower),
        _ => None,
    }
}

/// Map a Consumable enum to its base (default) PCY icon name.
///
/// Used as fallback when per-ship ability data is not available.
/// Returns None for consumables that don't have a meaningful icon display.
fn consumable_to_base_icon_key(c: Consumable) -> Option<&'static str> {
    Some(match c {
        Consumable::DamageControl => "PCY001_CrashCrew",
        Consumable::RepairParty => "PCY002_RegenCrew",
        Consumable::DefensiveAntiAircraft => "PCY003_AirDefenseDisp",
        Consumable::CatapultFighter => "PCY004_Fighter",
        Consumable::SpottingAircraft => "PCY005_Spotter",
        Consumable::Smoke => "PCY006_SmokeGenerator",
        Consumable::SpeedBoost => "PCY007_SpeedBooster",
        Consumable::HydroacousticSearch => "PCY008_SonarSearch",
        Consumable::TorpedoReloadBooster => "PCY017_TorpedoReloader",
        Consumable::Radar => "PCY019_RLSSearch",
        Consumable::MainBatteryReloadBooster => "PCY021_ArtilleryBooster",
        Consumable::CallFighters => "PCY004_Fighter",
        Consumable::RegenerateHealth => "PCY002_RegenCrew",
        Consumable::Hydrophone => "PCY045_Hydrophone",
        Consumable::EnhancedRudders => "PCY046_FastDeepRudders",
        Consumable::SubmarineSurveillance => "PCY048_SubmarineLocator",
        _ => return None,
    })
}

#[cfg(test)]
mod aim_tests {
    use std::collections::HashMap;

    use wows_battle_world::aim::RelativeAim;
    use wows_battle_world::aim::infer_aim_target;
    use wows_battle_world::units::Radians;
    use wows_replays::types::EntityId;
    use wows_replays::types::TeamId;
    use wows_replays::types::WorldPos;
    use wowsunpack::game_params::types::WorldDistance;

    use super::aim_candidates;

    /// In a three-team battle every other team opposes the shooter, its own team does not, and
    /// a ship of unknown team is never named.
    #[test]
    fn every_other_team_opposes_the_shooter() {
        let id = EntityId::from;
        let shooter = id(1u32);
        let ships = [
            (shooter, WorldPos::new(0.0, 0.0, 0.0)),
            (id(2u32), WorldPos::new(0.0, 0.0, 500.0)),
            (id(3u32), WorldPos::new(2.0, 0.0, 501.0)),
            (id(4u32), WorldPos::new(4.0, 0.0, 503.0)),
            (id(5u32), WorldPos::new(6.0, 0.0, 504.0)),
        ];
        // Ship 2 is the shooter's teammate and ship 5's team is unknown.
        let mut teams = HashMap::from([
            (shooter, TeamId::new(0)),
            (id(2u32), TeamId::new(0)),
            (id(3u32), TeamId::new(2)),
            (id(4u32), TeamId::new(1)),
        ]);
        let opposing: Vec<_> =
            aim_candidates(shooter, &ships, &teams).filter(|c| c.opposing).map(|c| c.entity_id).collect();
        assert_eq!(opposing, [id(3u32), id(4u32)]);

        let north = RelativeAim { yaw: Radians::from(0.0), distance: WorldDistance::new(500.0) };
        let origin = ships[0].1;
        assert_eq!(infer_aim_target(origin, north, aim_candidates(shooter, &ships, &teams)), Some(id(3u32)));

        teams.remove(&shooter);
        assert_eq!(
            infer_aim_target(origin, north, aim_candidates(shooter, &ships, &teams)),
            None,
            "a shooter of unknown team opposes nobody"
        );
    }
}

#[cfg(test)]
mod test {
    use super::SampledPos;
    use super::interpolate_track;
    use super::resolve_salvo_flight;
    use super::submarine_depth_meters;
    use super::tracer_flight_duration;
    use wows_battle_world::EntityTrack;
    use wows_replays::analyzer::decoder::BuoyancyState;
    use wows_replays::types::GameClock;
    use wows_replays::types::NormalizedPos;
    use wows_replays::types::WorldPos;

    #[test]
    fn salvo_flight_prefers_learned_impact_over_fallback() {
        let list = vec![(GameClock(10.0), 5.0), (GameClock(20.0), 8.0)];
        assert!((resolve_salvo_flight(Some(&list), GameClock(10.0), 99.0) - 5.0).abs() < 1e-4);
        assert!((resolve_salvo_flight(Some(&list), GameClock(18.0), 99.0) - 8.0).abs() < 1e-4);
        assert!((resolve_salvo_flight(None, GameClock(5.0), 99.0) - 99.0).abs() < 1e-4);
        let empty: Vec<(GameClock, f32)> = Vec::new();
        assert!((resolve_salvo_flight(Some(&empty), GameClock(5.0), 99.0) - 99.0).abs() < 1e-4);
    }

    #[test]
    fn flight_duration_prefers_server_time() {
        // Server time-to-impact wins over the muzzle-speed estimate.
        assert_eq!(tracer_flight_duration(3000.0, 1000.0, 5.0), 5.0);
        // No server time: fall back to distance / speed.
        assert_eq!(tracer_flight_duration(3000.0, 1000.0, 0.0), 3.0);
        // Neither available: fixed fallback so the tracer is still drawn.
        assert_eq!(tracer_flight_duration(3000.0, 0.0, 0.0), 3.0);
    }

    #[test]
    fn submarine_depth_uses_the_measured_waterline_in_meters() {
        assert_eq!(submarine_depth_meters(-17.6, Some(BuoyancyState::Periscope)).value(), 17.6);
        assert_eq!(submarine_depth_meters(0.0, Some(BuoyancyState::DeepWater)).value(), 60.0);
        assert_eq!(submarine_depth_meters(0.0, Some(BuoyancyState::Surface)).value(), 0.0);
    }

    fn world_only(samples: &[(f32, f32)]) -> EntityTrack {
        EntityTrack {
            world: samples.iter().map(|&(c, x)| (GameClock(c), WorldPos::new(x, 0.0, 0.0))).collect(),
            minimap: Vec::new(),
        }
    }

    #[test]
    fn interp_world_midpoint() {
        let t = world_only(&[(0.0, 0.0), (1.0, 10.0)]);
        match interpolate_track(&t, GameClock(0.5)) {
            Some(SampledPos::World(p)) => assert!((p.x - 5.0).abs() < 1e-4),
            other => panic!("expected world lerp, got {other:?}"),
        }
    }

    #[test]
    fn interp_out_of_range_is_none() {
        let t = world_only(&[(1.0, 0.0), (2.0, 10.0)]);
        assert!(interpolate_track(&t, GameClock(0.5)).is_none());
        assert!(interpolate_track(&t, GameClock(3.0)).is_none());
    }

    #[test]
    fn interp_prefers_world_when_both_cover_clock() {
        // Interleaved in-AOI case: world and minimap both cover the clock; the
        // dense world track must win so motion stays smooth (not snapped).
        let t = EntityTrack {
            world: vec![
                (GameClock(0.0), WorldPos::new(0.0, 0.0, 0.0)),
                (GameClock(1.0), WorldPos::new(10.0, 0.0, 0.0)),
            ],
            minimap: vec![
                (GameClock(0.0), NormalizedPos::new(0.0, 0.0)),
                (GameClock(1.0), NormalizedPos::new(0.5, 0.5)),
            ],
        };
        match interpolate_track(&t, GameClock(0.5)) {
            Some(SampledPos::World(p)) => assert!((p.x - 5.0).abs() < 1e-4),
            other => panic!("expected world lerp, got {other:?}"),
        }
    }

    #[test]
    fn interp_falls_back_to_minimap_across_world_gap() {
        // World samples straddle a spotting break (>MAX_SAMPLE_GAP apart); the
        // minimap track covers the gap (radar) and must be used.
        let t = EntityTrack {
            world: vec![
                (GameClock(0.0), WorldPos::new(0.0, 0.0, 0.0)),
                (GameClock(10.0), WorldPos::new(100.0, 0.0, 0.0)),
            ],
            minimap: vec![
                (GameClock(4.0), NormalizedPos::new(0.4, 0.4)),
                (GameClock(6.0), NormalizedPos::new(0.6, 0.6)),
            ],
        };
        match interpolate_track(&t, GameClock(5.0)) {
            Some(SampledPos::Minimap(n)) => assert!((n.x - 0.5).abs() < 1e-4),
            other => panic!("expected minimap fallback, got {other:?}"),
        }
    }
}

#[cfg(test)]
mod ammo_color_tests {
    use super::ammo_type_color;
    use wowsunpack::game_params::types::AmmoType;

    #[test]
    fn ammo_colors_match_known_values() {
        assert_eq!(ammo_type_color(&AmmoType::AP), [140, 200, 255]);
        assert_eq!(ammo_type_color(&AmmoType::HE), [255, 180, 80]);
        assert_eq!(ammo_type_color(&AmmoType::SAP), [255, 100, 100]);
        assert_eq!(ammo_type_color(&AmmoType::Unknown("x".into())), [140, 200, 255]);
    }
}

#[cfg(test)]
mod availability_tests {
    use super::availability_from;
    use crate::draw_command::ConsumableAvailability;

    #[test]
    fn active_takes_precedence_over_ready() {
        assert_eq!(availability_from(false, true, false, true), ConsumableAvailability::Active);
    }
    #[test]
    fn dead_ship_is_never_active() {
        assert_eq!(availability_from(true, true, false, true), ConsumableAvailability::Ready);
    }
    #[test]
    fn reloading_with_charges_is_unavailable() {
        assert_eq!(availability_from(false, false, true, true), ConsumableAvailability::Unavailable);
    }
    #[test]
    fn reloading_last_charge_is_unavailable() {
        assert_eq!(availability_from(false, false, true, false), ConsumableAvailability::Unavailable);
    }
    #[test]
    fn ready_when_charge_remains_and_not_active_or_reloading() {
        assert_eq!(availability_from(false, false, false, true), ConsumableAvailability::Ready);
    }
    #[test]
    fn unavailable_when_empty() {
        assert_eq!(availability_from(false, false, false, false), ConsumableAvailability::Unavailable);
    }
    #[test]
    fn active_wins_even_if_reloading_flag_set() {
        assert_eq!(availability_from(false, true, true, true), ConsumableAvailability::Active);
    }
}

#[cfg(test)]
mod ship_layer_tests {
    use std::collections::HashMap;

    use wows_battle_world::BattleWorld;
    use wows_replays::ReplayMeta;
    use wows_replays::analyzer::Analyzer;
    use wows_replays::packet2::EntityCreatePacket;
    use wows_replays::packet2::EntityMethodPacket;
    use wows_replays::packet2::EntityPropertyPacket;
    use wows_replays::packet2::Packet;
    use wows_replays::packet2::PacketType;
    use wows_replays::packet2::PacketTypeId;
    use wows_replays::packet2::PositionPacket;
    use wows_replays::packet2::Rot3;
    use wows_replays::packet2::Vec3;
    use wows_replays::types::AccountId;
    use wows_replays::types::EntityId;
    use wows_replays::types::GameClock;
    use wows_replays::types::Relation;
    use wowsunpack::data::Version;
    use wowsunpack::game_params::provider::GameMetadataProvider;
    use wowsunpack::rpc::typedefs::ArgValue;

    use super::MinimapRenderer;
    use crate::DrawCommand;
    use crate::RenderOptions;
    use crate::draw_command::SUBMARINE_PALETTE;
    use crate::map_data::MapInfo;

    fn replay_meta() -> ReplayMeta {
        ReplayMeta {
            matchGroup: None,
            gameMode: 0,
            gameType: None,
            clientVersionFromExe: "0, 15, 5, 12668706".to_string(),
            scenarioUiCategoryId: None,
            mapDisplayName: String::new(),
            mapId: 0,
            clientVersionFromXml: String::new(),
            weatherParams: None,
            duration: 0,
            gameLogic: None,
            name: String::new(),
            scenario: String::new(),
            playerID: AccountId::from(1u32),
            vehicles: Vec::new(),
            playersPerTeam: 1,
            dateTime: String::new(),
            mapName: String::new(),
            playerName: "live".to_string(),
            scenarioConfigId: 0,
            teamsCount: 2,
            logic: None,
            playerVehicle: String::new(),
            battleDuration: None,
        }
    }

    fn process(world: &mut BattleWorld<'_, '_, GameMetadataProvider>, payload: PacketType<'_, '_>) {
        let packet_type = match &payload {
            PacketType::EntityCreate(_) => PacketTypeId::EntityCreate,
            PacketType::EntityMethod(_) => PacketTypeId::EntityMethod,
            PacketType::Position(_) => PacketTypeId::Position,
            PacketType::EntityProperty(_) => PacketTypeId::EntityProperty,
            _ => unreachable!("the fixture uses entity creation, method, position and property packets"),
        };
        world.process(&Packet { packet_size: 0, packet_type, clock: GameClock(2.0), payload, raw: &[], leftover: &[] });
    }

    /// Only a render that asks for aims bakes them: a video or CLI render draws none, so it does
    /// not compute them either.
    #[test]
    fn ship_aims_are_baked_only_when_asked_for() {
        let meta = replay_meta();
        let metadata = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty game metadata");
        let id = EntityId::from(2u32);
        let mut world = BattleWorld::new(&meta, &metadata, None);
        process(
            &mut world,
            PacketType::EntityCreate(EntityCreatePacket {
                entity_id: id,
                spec_idx: 0,
                entity_type: "Vehicle",
                space_id: 0,
                vehicle_id: None,
                position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                rotation: Rot3 { yaw: 0.0, pitch: 0.0, roll: 0.0 },
                state_length: 0,
                props: HashMap::from([("targetLocalPos", ArgValue::Uint16(26622))]),
            }),
        );
        process(
            &mut world,
            PacketType::Position(PositionPacket {
                pid: id,
                space_id: 0,
                position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                direction: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                rotation: Rot3 { yaw: 0.0, pitch: 0.0, roll: 0.0 },
                is_on_ground: true,
            }),
        );
        process(
            &mut world,
            PacketType::EntityMethod(EntityMethodPacket {
                entity_id: id,
                method: "updateMinimapVisionInfo",
                args: vec![
                    ArgValue::Array(vec![ArgValue::FixedDict(HashMap::from([
                        ("vehicleID", ArgValue::Uint32(id.raw())),
                        ("packedData", ArgValue::Uint32(1024 | (1024 << 11))),
                    ]))]),
                    ArgValue::Array(Vec::new()),
                ],
            }),
        );
        let mut aims = |options: RenderOptions| {
            let version = Version::from_client_exe(&meta.clientVersionFromExe);
            let mut renderer = MinimapRenderer::new(Some(MapInfo { space_size: 5000 }), &metadata, version, options);
            let commands = renderer.draw_frame(&world.view());
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::ShipAim { entity_id, .. } if *entity_id == id))
                .count()
        };

        assert_eq!(aims(RenderOptions::default()), 0, "a default render bakes no aim");
        assert_eq!(aims(RenderOptions { bake_ship_aim: true, ..RenderOptions::default() }), 1);
    }

    #[test]
    fn dead_markers_precede_overlapping_live_ship_overlays() {
        let meta = replay_meta();
        // These packets contain all properties used by this rendering case.
        let metadata = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty game metadata");
        let live_id = EntityId::from(2u32);

        for dead_id in [EntityId::from(1u32), EntityId::from(3u32)] {
            for reverse in [false, true] {
                for relation in [Relation::new(0), Relation::new(1), Relation::new(2)] {
                    let mut world = BattleWorld::new(&meta, &metadata, None);
                    let ids = if reverse { [dead_id, live_id] } else { [live_id, dead_id] };
                    for entity_id in ids {
                        process(
                            &mut world,
                            PacketType::EntityCreate(EntityCreatePacket {
                                entity_id,
                                spec_idx: 0,
                                entity_type: "Vehicle",
                                space_id: 0,
                                vehicle_id: None,
                                position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                                rotation: Rot3 { yaw: 0.0, pitch: 0.0, roll: 0.0 },
                                state_length: 0,
                                props: HashMap::from([
                                    ("health", ArgValue::Float32(500.0)),
                                    ("maxHealth", ArgValue::Float32(1000.0)),
                                    ("buoyancyCurrentWaterline", ArgValue::Float32(-10.0)),
                                ]),
                            }),
                        );
                    }

                    // Equal packed coordinates make the visible live icon and the wreck overlap.
                    let updates = ids
                        .iter()
                        .map(|entity_id| {
                            ArgValue::FixedDict(HashMap::from([
                                ("vehicleID", ArgValue::Uint32(entity_id.raw())),
                                ("packedData", ArgValue::Uint32(1024 | (1024 << 11))),
                            ]))
                        })
                        .collect();
                    process(
                        &mut world,
                        PacketType::EntityMethod(EntityMethodPacket {
                            entity_id: live_id,
                            method: "updateMinimapVisionInfo",
                            args: vec![ArgValue::Array(updates), ArgValue::Array(Vec::new())],
                        }),
                    );
                    process(
                        &mut world,
                        PacketType::EntityMethod(EntityMethodPacket {
                            entity_id: live_id,
                            method: "receiveVehicleDeath",
                            args: vec![
                                ArgValue::Int32(dead_id.raw() as i32),
                                ArgValue::Int32(live_id.raw() as i32),
                                ArgValue::Uint32(0),
                            ],
                        }),
                    );

                    let options = RenderOptions {
                        show_player_names: true,
                        show_ship_names: true,
                        show_hp_bars: true,
                        show_submarine_status: true,
                        ..RenderOptions::default()
                    };
                    let mut renderer = MinimapRenderer::new(
                        Some(MapInfo { space_size: 5000 }),
                        &metadata,
                        Version::from_client_exe(&meta.clientVersionFromExe),
                        options,
                    );
                    renderer.player_relations.insert(live_id, relation);
                    renderer.player_relations.insert(dead_id, relation);
                    renderer.player_species.insert(live_id, "Submarine".into());
                    renderer.player_names.insert(live_id, "live player".into());
                    renderer.ship_display_names.insert(live_id, "live ship".into());

                    // Packet-clock exports and continuous-clock playback share these commands.
                    for render_clock in [None, Some(GameClock(2.0))] {
                        renderer.render_clock = render_clock;
                        let commands = renderer.draw_frame(&world.view());
                        let dead_index = commands
                            .iter()
                            .position(|command| matches!(command, DrawCommand::DeadShip { entity_id, .. } if *entity_id == dead_id))
                            .expect("the wreck remains visible");
                        let live_index = commands
                            .iter()
                            .position(|command| matches!(command, DrawCommand::Ship { entity_id, .. } if *entity_id == live_id))
                            .expect("the live ship remains visible");
                        assert!(dead_index < live_index, "dead marker must precede the live icon and labels");

                        let DrawCommand::Ship { pos: live_pos, player_name, ship_name, is_self, .. } =
                            &commands[live_index]
                        else {
                            unreachable!("the live ship command was selected");
                        };
                        let DrawCommand::DeadShip { pos: dead_pos, .. } = &commands[dead_index] else {
                            unreachable!("the dead ship command was selected");
                        };
                        assert!((live_pos.x - dead_pos.x).abs() < 1.0);
                        assert!((live_pos.y - dead_pos.y).abs() < 1.0);
                        assert_eq!(player_name.as_deref(), Some("live player"));
                        assert_eq!(ship_name.as_deref(), Some("live ship"));
                        assert_eq!(*is_self, relation.is_self());

                        let health_index = commands
                            .iter()
                            .position(|command| matches!(command, DrawCommand::HealthBar { entity_id, .. } if *entity_id == live_id))
                            .expect("the live health bar is present");
                        let status_index = commands
                            .iter()
                            .position(|command| matches!(command, DrawCommand::SubmarineStatus { entity_id, .. } if *entity_id == live_id))
                            .expect("the live submarine status is present");
                        assert!(dead_index < health_index);
                        assert!(dead_index < status_index);
                    }
                }
            }
        }
    }

    /// A hit is eased from the frame that first draws it, its lost HP held as a
    /// chunk before it drains, and a sinking fades the live icon from the frame
    /// that first draws the ship sunk.
    #[test]
    fn a_hit_and_a_sinking_start_their_transitions_at_the_frame_that_drew_them() {
        use crate::timing::PlaybackRate;
        use crate::transition::AnimationClock;
        use crate::transition::CHUNK_HOLD;
        use crate::transition::SETTLE;

        let meta = replay_meta();
        let metadata = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty game metadata");
        let ship = EntityId::from(2u32);
        let killer = EntityId::from(3u32);
        let mut world = BattleWorld::new(&meta, &metadata, None);
        for entity_id in [ship, killer] {
            process(
                &mut world,
                PacketType::EntityCreate(EntityCreatePacket {
                    entity_id,
                    spec_idx: 0,
                    entity_type: "Vehicle",
                    space_id: 0,
                    vehicle_id: None,
                    position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
                    rotation: Rot3 { yaw: 0.0, pitch: 0.0, roll: 0.0 },
                    state_length: 0,
                    props: HashMap::from([
                        ("health", ArgValue::Float32(1000.0)),
                        ("maxHealth", ArgValue::Float32(1000.0)),
                    ]),
                }),
            );
        }
        let seen = [ship, killer]
            .iter()
            .map(|entity_id| {
                ArgValue::FixedDict(HashMap::from([
                    ("vehicleID", ArgValue::Uint32(entity_id.raw())),
                    ("packedData", ArgValue::Uint32(1024 | (1024 << 11))),
                ]))
            })
            .collect();
        process(
            &mut world,
            PacketType::EntityMethod(EntityMethodPacket {
                entity_id: ship,
                method: "updateMinimapVisionInfo",
                args: vec![ArgValue::Array(seen), ArgValue::Array(Vec::new())],
            }),
        );

        let mut renderer = MinimapRenderer::new(
            Some(MapInfo { space_size: 5000 }),
            &metadata,
            Version::from_client_exe(&meta.clientVersionFromExe),
            RenderOptions::default(),
        );
        renderer.player_relations.insert(ship, Relation::new(2));
        let mut frame_at = |world: &mut BattleWorld<'_, '_, GameMetadataProvider>, clock: f32| {
            renderer.render_clock = Some(GameClock(clock));
            renderer.draw_frame(&world.view())
        };
        let health_of = |commands: &[DrawCommand]| {
            commands.iter().find_map(|command| match command {
                DrawCommand::HealthBar { entity_id, health, .. } if *entity_id == ship => Some(health.clone()),
                _ => None,
            })
        };

        let first = frame_at(&mut world, 2.0);
        assert_eq!(health_of(&first), Some(None), "a bar first drawn has nothing to ease");

        process(
            &mut world,
            PacketType::EntityProperty(EntityPropertyPacket {
                entity_id: ship,
                property: "health",
                value: ArgValue::Float32(400.0),
            }),
        );
        let hit = frame_at(&mut world, 3.0);
        let track = health_of(&hit).flatten().expect("the hit is eased");
        assert_eq!(track.settled, 1.0);
        assert_eq!(track.changes.len(), 1);
        assert_eq!(track.changes[0].at, GameClock(3.0));
        assert!((track.changes[0].to - 0.4).abs() < 1e-6);

        let real_time = PlaybackRate::REAL_TIME;
        let at = |clock: f32| Some(AnimationClock::new(GameClock(clock), real_time));
        let held = 3.0 + CHUNK_HOLD.game_seconds(real_time) - 0.01;
        assert!((track.damage_chunk(at(held)) - 1.0).abs() < 1e-6, "the lost HP is held");
        assert!((track.fill(at(3.0 + SETTLE.game_seconds(real_time))) - 0.4).abs() < 1e-6, "the fill is down");
        assert!((track.damage_chunk(at(4.0)) - 0.4).abs() < 1e-6, "the chunk has drained");

        process(
            &mut world,
            PacketType::EntityMethod(EntityMethodPacket {
                entity_id: ship,
                method: "receiveVehicleDeath",
                args: vec![
                    ArgValue::Int32(ship.raw() as i32),
                    ArgValue::Int32(killer.raw() as i32),
                    ArgValue::Uint32(0),
                ],
            }),
        );
        let sunk = frame_at(&mut world, 4.5);
        let sinking = sunk.iter().find_map(|command| match command {
            DrawCommand::DeadShip { entity_id, sinking, .. } if *entity_id == ship => Some(*sinking),
            _ => None,
        });
        let sinking = sinking.expect("the wreck is drawn").expect("the live icon gives way to it");
        assert_eq!(sinking.at, GameClock(4.5));
        assert_eq!(sinking.visibility, crate::draw_command::ShipVisibility::Visible);
        assert_eq!(sinking.color, Some(super::ship_color_rgb(Relation::new(2), false)));
    }

    /// A sonar wave sent at t=2 is drawn from where it was sent to where its
    /// front is at the render clock, and not at all before it starts or once
    /// its front has covered its distance.
    #[test]
    fn pinger_wave_front_follows_the_render_clock() {
        let meta = replay_meta();
        let metadata = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty game metadata");
        let owner = EntityId::from(9u32);
        let mut world = BattleWorld::new(&meta, &metadata, None);
        // Heading north (yaw 0) at 20 * 2.75 = 55 world units a second for 110 units.
        let shot = ArgValue::FixedDict(HashMap::from([
            ("distance", ArgValue::Float32(110.0)),
            ("endWidth", ArgValue::Float32(1.0)),
            ("ownerID", ArgValue::Int32(owner.raw() as i32)),
            ("pitch", ArgValue::Float32(0.0)),
            ("pos", ArgValue::Vector3((0.0, -2.0, 0.0))),
            ("shotID", ArgValue::Uint16(4)),
            ("speed", ArgValue::Float32(20.0)),
            ("width", ArgValue::Float32(1.0)),
            ("yaw", ArgValue::Float32(0.0)),
        ]));
        process(
            &mut world,
            PacketType::EntityMethod(EntityMethodPacket {
                entity_id: EntityId::from(1u32),
                method: "receivePingerShots",
                args: vec![ArgValue::Array(vec![shot])],
            }),
        );

        let mut renderer = MinimapRenderer::new(
            Some(MapInfo { space_size: 5000 }),
            &metadata,
            Version::from_client_exe(&meta.clientVersionFromExe),
            RenderOptions::default(),
        );
        renderer.submarine_colors.insert(owner, (0, SUBMARINE_PALETTE[0]));

        let mut wave_at = |clock: f32| {
            renderer.render_clock = Some(GameClock(clock));
            renderer.draw_frame(&world.view()).into_iter().find_map(|command| match command {
                DrawCommand::PingerWave { origin, front, .. } => Some((origin, front)),
                _ => None,
            })
        };

        assert!(wave_at(2.1).is_none(), "the client holds a wave back for its start delay");
        let (origin, front) = wave_at(2.0 + 0.15 + 1.0).expect("a second in, the wave is out");
        // 55 world units at 768 px over a 5000-unit space, toward the top of the map.
        let pixels = 55.0 * 768.0 / 5000.0;
        assert!((front.x - origin.x).abs() < 0.01);
        assert!((origin.y - front.y - pixels).abs() < 0.01, "{origin:?} -> {front:?}");
        assert!(wave_at(2.0 + 0.15 + 2.1).is_none(), "the front stops after its 110 units");
    }
}

#[cfg(test)]
mod support_pairing_tests {
    use wows_battle_world::components::ShipBuff;

    use super::*;

    fn record(applied_at: f32) -> BuffRecord {
        let buff = ShipBuff {
            params_id: GameParamId::from(3340355504u32),
            start_time: None,
            applied_at: GameClock(applied_at),
            duration: Some(Seconds::new(50.0)),
        };
        BuffRecord { buff, removed_at: None }
    }

    fn landings(sent_at: &[f32], applied_at: &[f32]) -> Vec<Option<f32>> {
        let records: Vec<BuffRecord> = applied_at.iter().copied().map(record).collect();
        let records: Vec<&BuffRecord> = records.iter().collect();
        let sent_at: Vec<GameClock> = sent_at.iter().copied().map(GameClock).collect();

        pair_supports_with_buffs(&sent_at, &records, 30.0)
            .into_iter()
            .map(|landed| landed.map(|record| record.buff.applied_at.0))
            .collect()
    }

    /// Two ships send the same buff to one target: each activation gets its
    /// own landing, in order, rather than both claiming the first.
    #[test]
    fn each_buff_record_serves_one_activation() {
        assert_eq!(landings(&[100.0, 105.0], &[110.0, 115.0]), vec![Some(110.0), Some(115.0)]);
        assert_eq!(landings(&[100.0, 105.0], &[110.0]), vec![Some(110.0), None]);
    }

    /// A record from before an activation, or landing past the delivery
    /// limit, is not that activation's; the late one stays free for the next.
    #[test]
    fn earlier_and_late_records_are_not_claimed() {
        assert_eq!(landings(&[100.0], &[90.0]), vec![None]);
        assert_eq!(landings(&[100.0, 140.0], &[145.0]), vec![None, Some(145.0)]);
    }
}

#[cfg(test)]
mod support_badge_tests {
    use super::*;

    fn support(caster: u32, activated_at: f32, phase: SupportPhase) -> Support {
        Support {
            caster: EntityId::from(caster),
            target: EntityId::from(7u32),
            activated_at: GameClock(activated_at),
            icon_key: format!("from{caster}"),
            phase,
        }
    }

    fn timed(remaining: f32) -> SupportPhase {
        SupportPhase::Timed { remaining: Seconds::new(remaining), duration: Seconds::new(50.0) }
    }

    fn casters(supports: &[&Support]) -> Vec<EntityId> {
        supports.iter().map(|support| support.caster).collect()
    }

    /// With several supports working on a ship, its one badge shows the one
    /// that runs out first, wherever it was in the order they were sent,
    /// and stands for every one working on the ship.
    #[test]
    fn the_badge_shows_the_support_that_ends_soonest() {
        let supports = [
            support(1, 100.0, SupportPhase::Unlimited),
            support(2, 110.0, timed(30.0)),
            support(3, 120.0, timed(12.0)),
            support(4, 125.0, SupportPhase::Delivery),
        ];

        let (shown, active) = badge_supports(&supports).expect("a badge");

        assert_eq!(shown.caster, EntityId::from(3u32));
        assert_eq!(
            casters(&active),
            [3u32, 2, 1].map(EntityId::from),
            "soonest first, no limit last, the one on its way not counted"
        );
    }

    /// Supports ending together keep the order they were sent in.
    #[test]
    fn supports_ending_together_keep_their_order() {
        let supports = [support(1, 100.0, timed(20.0)), support(2, 101.0, timed(20.0))];

        let (shown, active) = badge_supports(&supports).expect("a badge");

        assert_eq!(shown.caster, EntityId::from(1u32));
        assert_eq!(casters(&active), [1u32, 2].map(EntityId::from));
    }

    /// A ship whose supports are all on their way shows the first sent as on
    /// its way, with none counted as working.
    #[test]
    fn a_ship_with_supports_only_on_their_way_shows_the_first_sent() {
        let supports = [support(1, 100.0, SupportPhase::Delivery), support(2, 101.0, SupportPhase::Delivery)];

        let (shown, active) = badge_supports(&supports).expect("a badge");

        assert_eq!(shown.caster, EntityId::from(1u32));
        assert_eq!(shown.phase, SupportPhase::Delivery);
        assert!(active.is_empty());
        assert!(badge_supports(&[]).is_none(), "and a ship with none has no badge");
    }
}

#[cfg(test)]
mod roster_animation_tests {
    use super::*;
    use crate::panel_math::roster;
    use crate::transition::Change;

    fn row(entity: u32, is_dead: bool) -> RosterRow {
        RosterRow {
            entity_id: EntityId::from(entity),
            team_id: 0,
            player_name: format!("player{entity}").into(),
            clan_tag: None,
            clan_color: None,
            ship_name: format!("ship{entity}").into(),
            ship_param_id: None,
            class_icon_key: None,
            species: None,
            hp: Some(HitPoints { current: 1000.0, max: 1000.0, healable: 0.0, healable_per_charge: 0.0 }),
            heal_availability: ConsumableAvailability::Unavailable,
            is_dead,
            is_self: false,
            is_spotted: false,
            is_disconnected: false,
            kills: 0,
            damage_dealt: 0.0,
            seconds_since_damage: None,
            consumables: Vec::new(),
            badges: Vec::new(),
            health: None,
            place: None,
            sunk_at: None,
            badge_fades: Vec::new(),
            ending_badges: Vec::new(),
        }
    }

    fn animate(animation: &mut Animation, at: f32, rows: &mut [RosterRow]) {
        let (width, height) = (crate::TEAM_ROSTER_WIDTH as f32, MINIMAP_SIZE as f32);
        animation.rosters(GameClock(at), [rows, &mut []], width, height, 100.0, 10.0);
    }

    /// The row of a ship that sank fades to the dead style from the frame that
    /// first drew it sunk while it shrinks into the dead section, and the rows
    /// below it slide up into its place.
    #[test]
    fn a_sinking_moves_and_restyles_the_rows_from_the_frame_that_drew_it() {
        let mut animation = Animation::default();
        let mut before = [row(1, false), row(2, false), row(3, false)];
        animate(&mut animation, 10.0, &mut before);
        assert!(before.iter().all(|row| row.place.is_none() && row.sunk_at.is_none()), "nothing moves at first");

        let mut after = [row(1, false), row(3, false), row(2, true)];
        animate(&mut animation, 11.0, &mut after);

        let (_, old) = roster::rows(crate::TEAM_ROSTER_WIDTH as f32, MINIMAP_SIZE as f32, &[false; 3]);
        let (_, new) = roster::rows(crate::TEAM_ROSTER_WIDTH as f32, MINIMAP_SIZE as f32, &[false, false, true]);
        let place = |layout: &roster::RowLayout| RowPlace { top: layout.area.y, height: layout.area.h };

        let [first, third, sunk] = &after;
        assert_eq!(first.place, None, "the first row stays where it was");
        assert_eq!(
            third.place,
            Some(Track { settled: place(&old[2]), changes: vec![Change { at: GameClock(11.0), to: place(&new[1]) }] })
        );
        assert_eq!(
            sunk.place,
            Some(Track { settled: place(&old[1]), changes: vec![Change { at: GameClock(11.0), to: place(&new[2]) }] })
        );
        assert_eq!(sunk.sunk_at, Some(GameClock(11.0)));
        assert_eq!(first.sunk_at, None);
    }

    /// A ship that comes back (a respawn) and sinks again restyles from the
    /// frame that drew the second sinking.
    #[test]
    fn every_sinking_of_a_respawning_ship_is_eased() {
        let mut animation = Animation::default();
        animate(&mut animation, 10.0, &mut [row(1, false), row(2, false)]);
        animate(&mut animation, 11.0, &mut [row(1, false), row(2, true)]);
        animate(&mut animation, 20.0, &mut [row(1, false), row(2, false)]);

        let mut again = [row(1, false), row(2, true)];
        animate(&mut animation, 21.0, &mut again);

        assert_eq!(again[1].sunk_at, Some(GameClock(21.0)));
    }

    /// A ship that comes back and sinks again fades its icon from the frame
    /// that drew the second sinking.
    #[test]
    fn every_sinking_of_a_respawning_ship_fades_its_icon() {
        let ship = EntityId::from(2u32);
        let drawn =
            || HashMap::from([(ship, ShipLook { color: None, visibility: ShipVisibility::Visible, opacity: 1.0 })]);
        let mut animation = Animation::default();
        animation.drew_ships(drawn());
        assert_eq!(animation.sinking(ship, GameClock(11.0), 100.0).map(|sinking| sinking.at), Some(GameClock(11.0)));
        animation.drew_ships(HashMap::new());

        animation.drew_ships(drawn());
        let again = animation.sinking(ship, GameClock(21.0), 100.0);

        assert_eq!(again.map(|sinking| sinking.at), Some(GameClock(21.0)));
    }

    /// A row already sunk when drawing began is drawn dead from the start.
    #[test]
    fn a_ship_sunk_before_the_first_frame_has_no_sinking() {
        let mut animation = Animation::default();
        let mut rows = [row(1, false), row(2, true)];
        animate(&mut animation, 10.0, &mut rows);
        animate(&mut animation, 11.0, &mut rows);

        assert_eq!(rows[1].sunk_at, None);
    }
}
