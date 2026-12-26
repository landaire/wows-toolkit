//! What the drawing tools draw on: a battle played here, or one a collab peer is playing. The tools,
//! their shortcuts and the pointer's part in them are the same over both.

use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::replay_render::annotate::Annotator;
use wows_toolkit_replay_data::replay_render::annotate::Click;
use wows_toolkit_replay_data::replay_render::annotate::PointerDown;
use wows_toolkit_replay_data::replay_render::annotate::PointerLook;
use wows_toolkit_replay_data::replay_render::annotate::PointerMove;
use wows_toolkit_replay_data::replay_render::annotate::PointerUp;
use wows_toolkit_replay_data::replay_render::annotate::tool_for_key;
use wows_toolkit_replay_data::replay_render::view::MapView;
use wows_toolkit_replay_data::replay_render::view::WindowPoint;
use wows_toolkit_services::collab::CollabLink;
use wt_collab_client::drawing::Tool;
use wt_collab_client::protocol::CursorScope;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;

use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::watched::WatchSession;

/// A battle on screen as the drawing tools see it, as one `Copy` handle.
#[derive(Clone, Copy)]
pub struct DrawingSurface {
    pub annotator: RwSignal<Annotator, LocalStorage>,
    pub collab: RwSignal<CollabLink, LocalStorage>,
    /// Moves on with each look at a running session, which changes without the signals here saying
    /// so.
    pub collab_frame: RwSignal<u64, LocalStorage>,
    pub map: RwSignal<MapView, LocalStorage>,
    pub map_origin: RwSignal<(f32, f32), LocalStorage>,
    /// Whether the primary modifier is held, which puts the shortcut sheet up.
    pub ctrl_held: RwSignal<bool, LocalStorage>,
    battle: Battle,
}

/// Where the battle drawn on is played.
#[derive(Clone, Copy)]
enum Battle {
    Played(RendererSession),
    Watched(WatchSession),
}

impl DrawingSurface {
    pub fn played(session: RendererSession) -> Self {
        Self {
            annotator: session.annotator,
            collab: session.collab,
            collab_frame: session.collab_frame,
            map: session.map,
            map_origin: session.map_origin,
            ctrl_held: session.ctrl_held,
            battle: Battle::Played(session),
        }
    }

    pub fn watched(watch: WatchSession) -> Self {
        Self {
            annotator: watch.annotator,
            collab: watch.collab,
            collab_frame: watch.collab_frame,
            map: watch.map,
            map_origin: watch.map_origin,
            ctrl_held: watch.ctrl_held,
            battle: Battle::Watched(watch),
        }
    }

    fn is_open(self) -> bool {
        match self.battle {
            Battle::Played(session) => session.is_open(),
            Battle::Watched(watch) => watch.is_open(),
        }
    }

    fn redraw(self) {
        match self.battle {
            Battle::Played(session) => session.draw(),
            Battle::Watched(watch) => watch.redraw(),
        }
    }

    /// The builds a placed ship is named from.
    pub fn game_data(self) -> Option<GameDataCache> {
        match self.battle {
            Battle::Played(session) => session.game_data(),
            Battle::Watched(watch) => watch.game_data(),
        }
    }

    /// How wide the map is in world units, `None` while that is not known.
    pub fn space_size(self) -> Option<f32> {
        match self.battle {
            Battle::Played(session) => {
                session.track_untracked().map(|track| track.space_size).filter(|size| *size > 0.0)
            }
            Battle::Watched(watch) => watch.space_size(),
        }
    }

    /// The battle as the window a pointer is over, by the id the session knows it under.
    pub fn cursor_scope(self) -> Option<CursorScope> {
        match self.battle {
            Battle::Played(session) => session.cursor_scope(),
            Battle::Watched(watch) => watch.cursor_scope(),
        }
    }

    /// The map element's `data-pointer`, which its cursor is styled by. Reactive, and read again
    /// as the session is looked at, since the host's lock changes under it.
    pub fn pointer_attribute(self) -> Option<String> {
        let _ = self.collab_frame.get();
        let look = self.collab.with(|link| self.annotator.with(|annotator| annotator.pointer_look(link)));
        let named = match look {
            PointerLook::Map => return None,
            PointerLook::Aiming => "aiming",
            PointerLook::Grab => "grab",
            PointerLook::Grabbing => "grabbing",
        };

        Some(named.to_owned())
    }

    /// Changes the annotations through the tool state and the session, and redraws. `None` once
    /// the battle has closed.
    pub fn annotate<T>(self, apply: impl FnOnce(&mut Annotator, &CollabLink) -> T) -> Option<T> {
        if !self.is_open() {
            return None;
        }

        let link = self.collab.try_get_untracked()?;
        let out = self.annotator.try_update(|annotator| apply(annotator, &link))?;
        self.redraw();

        Some(out)
    }

    /// Takes up `tool`, or puts the one in hand down with `Tool::None`.
    pub fn take_up(self, tool: Tool) {
        if tool != Tool::None && self.collab.with_untracked(CollabLink::annotations_locked) {
            return;
        }
        self.annotate(|annotator, _| annotator.take_up(tool));
    }

    /// Puts down the tool in hand, with what was half-drawn. Returns whether there was one.
    pub fn put_down_tool(self) -> bool {
        if !self.annotator.with_untracked(Annotator::has_tool) {
            return false;
        }
        self.take_up(Tool::None);

        true
    }

    /// Offers a primary press to the tool in hand and to what is picked out. The map pans on one
    /// left [`PointerDown::Unclaimed`].
    pub fn pointer_down(self, position: WindowPoint) -> PointerDown {
        if !self.is_open() {
            return PointerDown::OffMap;
        }
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let down = self
            .annotator
            .try_maybe_update(|annotator| {
                let down = annotator.pointer_down(&link, &map, origin, position);
                (!matches!(down, PointerDown::OffMap | PointerDown::Unclaimed), down)
            })
            .unwrap_or(PointerDown::OffMap);
        if matches!(down, PointerDown::Stroked | PointerDown::Wrote) {
            self.redraw();
        }

        down
    }

    /// The press now held is for something other than the map, so its click does not ping.
    pub fn forget_ping(self) {
        self.annotator.try_maybe_update(|annotator| {
            annotator.forget_ping();
            (false, ())
        });
    }

    /// Offers a pointer move to the tool in hand and to what is held. `held` is whether the primary
    /// button is down, `straight` whether a straight line is asked for. The map pans on one left
    /// [`PointerMove::Unclaimed`].
    pub fn pointer_move(self, position: WindowPoint, held: bool, straight: bool) -> PointerMove {
        if !self.is_open() {
            return PointerMove::Unclaimed;
        }
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let moved = self
            .annotator
            .try_maybe_update(|annotator| {
                let moved = annotator.pointer_move(&link, &map, origin, position, held, straight);
                (matches!(moved, PointerMove::Turned | PointerMove::Moved | PointerMove::Stroked), moved)
            })
            .unwrap_or(PointerMove::Unclaimed);
        // With a tool in hand and nothing held, the part-drawn shape still follows the pointer.
        if moved != PointerMove::Unclaimed {
            self.redraw();
        }

        moved
    }

    /// The primary button was let go at `position`.
    pub fn pointer_up(self, position: WindowPoint) {
        if !self.is_open() {
            return;
        }
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let changed = self
            .annotator
            .try_maybe_update(|annotator| {
                let before = annotator.pointer_look(&link);
                let up = annotator.pointer_up(&link, &map, origin, position);
                let changed = up != PointerUp::Nothing || annotator.pointer_look(&link) != before;
                (changed, changed)
            })
            .unwrap_or(false);
        if changed {
            self.redraw();
        }
    }

    /// Offers a click to the tool in hand and to the drawn shapes. `add` adds to what is picked;
    /// `count` is how many clicks this ends. The caller redraws: what a click left to the map does
    /// is its own.
    pub fn click(self, position: WindowPoint, add: bool, count: usize) -> Click {
        if !self.is_open() {
            return Click::Ignored;
        }
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();

        self.annotator
            .try_update(|annotator| annotator.click(&link, &map, origin, position, add, count))
            .unwrap_or(Click::Ignored)
    }

    /// Turns the ship being placed by a wheel turn of `delta_y` pixels. Returns whether one was in
    /// hand.
    pub fn turn_ship_in_hand(self, delta_y: f32) -> bool {
        if !self.is_open() {
            return false;
        }
        let turned = self
            .annotator
            .try_maybe_update(|annotator| {
                let turned = annotator.turn_ship_in_hand(delta_y);
                (turned, turned)
            })
            .unwrap_or(false);
        if turned {
            self.redraw();
        }

        turned
    }

    /// The drawing tools' keyboard. Returns whether the key was taken.
    pub fn key(self, key: &Key, unmodified: &Key, modifiers: Modifiers) -> bool {
        if !self.is_open() {
            return false;
        }

        let locked = self.collab.with_untracked(CollabLink::annotations_locked);
        let (has_tool, has_picked) =
            self.annotator.with_untracked(|annotator| (annotator.has_tool(), !annotator.picked().is_empty()));
        if modifiers.primary()
            && let Key::Character(text) = unmodified
        {
            let text = text.to_lowercase();
            if text == "z" && !modifiers.shift() {
                if !locked {
                    self.annotate(|annotator, link| annotator.undo(link));
                }
                return true;
            }
            if let Some(tool) = tool_for_key(&text) {
                self.take_up(tool);
                return true;
            }
        }
        match key {
            // Puts the tool down and drops what was half-drawn, or with no tool puts down the pick.
            Key::Named(NamedKey::Escape) if has_tool || has_picked => {
                self.annotate(|annotator, _| annotator.escape());
            }
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                self.annotate(|annotator, link| annotator.erase_picked(link));
            }
            Key::Character(text) if !locked && has_tool && text.as_str() == "[" => {
                self.annotate(|annotator, _| annotator.step_size_in_hand(false));
            }
            Key::Character(text) if !locked && has_tool && text.as_str() == "]" => {
                self.annotate(|annotator, _| annotator.step_size_in_hand(true));
            }
            _ => return false,
        }

        true
    }
}
