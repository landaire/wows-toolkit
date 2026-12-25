//! What a replay put in one pane: the incoming fire log of the ship it opened there, and the
//! playback that moves the hits on that ship's hull.
//!
//! Each pane holds its own, so a ship opened elsewhere leaves it alone. It goes when its pane loads
//! something else or closes.

use std::collections::BTreeMap;

use wows_replay_insights::timeline::PreExtractedHit;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_toolkit_replay_data::replay_render::armor::ArmorFollowed;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;

use crate::tabs::armor_viewer::library::FeedSource;
use crate::tabs::armor_viewer::library::PlaybackSeek;
use crate::tabs::armor_viewer::panels::incoming::IncomingFire;
use crate::tabs::armor_viewer::viewport::ArmorViewportState;
use crate::tabs::armor_viewer::viewport::LoadGeneration;

/// What a replay viewport's playback means to a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FeedRole {
    /// The viewport was last asked for this pane's ship, so the hits it sends are this ship's.
    Target,
    /// The viewport has since been asked for another ship, whose hits it sends. This pane's are
    /// read from its own log, at the clock the viewport sends.
    OwnLog,
    /// The pane is a comparison copy, which keeps the log and draws no hits.
    LogOnly,
}

/// The replay viewport a pane was shown from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PaneFeed {
    source: FeedSource,
    role: FeedRole,
}

/// Hits a replay asked to see, held for the one load that will show them. Playback moving while it
/// runs replaces them, so the ship lands showing where playback has reached.
struct PendingHits {
    load: LoadGeneration,
    taken: HitsTaken,
}

/// What a ship had taken, and the health it was left with.
pub struct HitsTaken {
    pub hits: Vec<PreExtractedHit>,
    pub health: Option<f32>,
}

/// One pane's replay state, as one `Copy` handle.
#[derive(Clone, Copy)]
pub struct PaneReplay {
    feed: StoredValue<Option<PaneFeed>, LocalStorage>,
    /// Moves the playback the pane was shown from.
    seek: StoredValue<Option<PlaybackSeek>, LocalStorage>,
    pending: StoredValue<Option<PendingHits>, LocalStorage>,
    /// What was fired at the pane's ship. Empty for one opened from the catalogue.
    pub incoming: RwSignal<IncomingFire, LocalStorage>,
    /// Where the playback has reached.
    pub playback_at: RwSignal<Option<GameClock>, LocalStorage>,
    /// Asks the log to scroll itself into view once it is drawn.
    pub reveal_log: RwSignal<bool, LocalStorage>,
}

impl PaneReplay {
    pub fn new() -> Self {
        Self {
            feed: StoredValue::new_local(None),
            seek: StoredValue::new_local(None),
            pending: StoredValue::new_local(None),
            incoming: RwSignal::new_local(IncomingFire::default()),
            playback_at: RwSignal::new_local(None),
            reveal_log: RwSignal::new_local(false),
        }
    }

    /// Takes the ship `source` shows, with what was fired at it, in place of whatever the pane held.
    pub fn begin(self, source: FeedSource, seek: Option<PlaybackSeek>, fire: IncomingFire) {
        self.feed.set_value(Some(PaneFeed { source, role: FeedRole::Target }));
        self.seek.set_value(seek);
        self.pending.set_value(None);
        self.playback_at.set(fire.context.at);
        self.incoming.set(fire);
    }

    /// Takes the log of `from`, whose pane this one is a copy of.
    pub fn copy_log(self, from: Self) {
        let feed = from.feed.get_value().map(|feed| PaneFeed { role: FeedRole::LogOnly, ..feed });
        self.feed.set_value(feed);
        self.seek.set_value(from.seek.get_value());
        self.playback_at.set(from.playback_at.get_untracked());
        self.incoming.set(from.incoming.get_untracked());
    }

    /// Puts everything the replay brought away.
    pub fn clear(self) {
        self.feed.set_value(None);
        self.seek.set_value(None);
        self.pending.set_value(None);
        self.playback_at.set(None);
        self.incoming.set(IncomingFire::default());
        self.reveal_log.set(false);
    }

    /// Reads the pane's hits from its own log from here on, when `source` was sending them:
    /// `source` has been asked for a ship in another pane.
    pub fn yield_feed(self, source: FeedSource) {
        self.feed.update_value(|feed| {
            if let Some(feed) = feed.as_mut().filter(|feed| feed.source == source && feed.role == FeedRole::Target) {
                feed.role = FeedRole::OwnLog;
            }
        });
    }

    pub fn is_fed_by(self, source: FeedSource) -> bool {
        self.feed.get_value().is_some_and(|feed| feed.source == source)
    }

    /// Whether the log is about `param_index`'s ship.
    pub fn is_about(self, param_index: &str) -> bool {
        self.incoming.with_untracked(|fire| fire.is_about(param_index))
    }

    /// Holds `taken` until `load` lands.
    pub fn hold(self, load: LoadGeneration, taken: HitsTaken) {
        self.pending.set_value(Some(PendingHits { load, taken }));
    }

    /// The hits held for `load`, if any are.
    pub fn take_held(self, load: LoadGeneration) -> Option<HitsTaken> {
        self.pending
            .try_update_value(|pending| pending.take_if(|held| held.load == load))
            .flatten()
            .map(|held| held.taken)
    }

    /// Asks the playback the pane was shown from to move to `clock`.
    pub fn seek_to(self, clock: GameClock) {
        if let Some(seek) = self.seek.get_value() {
            seek(clock);
        }
    }

    /// Moves the hits `viewport` draws to where the pane's playback has reached. Nothing when the
    /// pane shows no ship and none is loading: loading one here would pull the reader into a tab
    /// they did not ask for.
    pub fn follow(self, viewport: ArmorViewportState, followed: &mut ArmorFollowed) {
        let Some(feed) = self.feed.get_value() else { return };
        let at = followed.at;
        let (hits, health) = match feed.role {
            FeedRole::Target => (followed.hits.take(), followed.health),
            FeedRole::OwnLog => self.own_log_at(at),
            FeedRole::LogOnly => {
                self.playback_at.set(Some(at));
                return;
            }
        };

        if self.pending.with_value(Option::is_some) {
            self.playback_at.set(Some(at));
            self.pending.update_value(|pending| {
                if let Some(PendingHits { taken, .. }) = pending {
                    if let Some(hits) = hits {
                        taken.hits = hits;
                    }
                    taken.health = health;
                }
            });
            return;
        }

        if !viewport.scene_features().is_some_and(|features| features.ship) {
            return;
        }
        self.playback_at.set(Some(at));
        viewport.set_hit_health(health);
        viewport.set_follows_replay(true);
        if let Some(hits) = hits {
            viewport.follow_hits(hits);
        }
    }

    /// What the log says the ship had taken by `at`, when that changed since playback last moved,
    /// and its health then.
    fn own_log_at(self, at: GameClock) -> (Option<Vec<PreExtractedHit>>, Option<f32>) {
        let before = self.playback_at.get_untracked();
        self.incoming.with_untracked(|fire| {
            let taken = &fire.context.taken;
            // The log is in clock order, so what had landed is a prefix of it.
            let landed_by = |clock: GameClock| taken.partition_point(|hit| hit.clock.seconds() <= clock.seconds());
            let landed = landed_by(at);
            let changed = before.map(landed_by) != Some(landed);
            let health = fire.context.health.as_ref().and_then(|strip| strip.health_at(at));

            (changed.then(|| taken[..landed].to_vec()), health)
        })
    }

    /// Takes the attackers' names from a bake of the battle that named its players again.
    /// `param_index` is the ship they attacked, which is another pane's when the replay viewport was
    /// asked for a second ship: the attackers both have in common are renamed then.
    pub fn rename(self, param_index: &str, attackers: &BTreeMap<EntityId, String>) {
        self.incoming.update(|fire| {
            if fire.is_about(param_index) {
                fire.context.attackers.clone_from(attackers);
                return;
            }
            for (attacker, name) in &mut fire.context.attackers {
                if let Some(renamed) = attackers.get(attacker) {
                    name.clone_from(renamed);
                }
            }
        });
    }

    #[cfg(test)]
    pub fn held_load(self) -> Option<LoadGeneration> {
        self.pending.with_value(|pending| pending.as_ref().map(|pending| pending.load))
    }
}
