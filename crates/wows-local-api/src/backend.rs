use std::pin::Pin;

use wows_core::game_types::ArenaId;

use crate::current_match::Build;
use crate::error::ApiError;
use crate::replay::ReplayDetail;
use crate::replay::ReplayPage;
use crate::replay::ReplayQuery;
use crate::replay::ReplayResults;
use crate::ship::Png;
use crate::ship::Ship;
use crate::ship::ShipImageKind;
use crate::ship::ShipIndex;
use crate::translation::Languages;
use crate::translation::TranslateRequest;
use crate::translation::Translations;

/// What one endpoint's answer resolves to.
pub type ApiFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ApiError>> + Send + 'a>>;

/// What the embedding program answers. The server handles routing, the current match feed,
/// encoding and errors; each method answers one endpoint.
pub trait Backend: Send + Sync + 'static {
    fn ship(&self, ship: ShipIndex) -> ApiFuture<'_, Ship>;

    fn ship_image(&self, ship: ShipIndex, kind: ShipImageKind) -> ApiFuture<'_, Png>;

    fn translate(&self, request: TranslateRequest) -> ApiFuture<'_, Translations>;

    fn languages(&self, build: Option<Build>) -> ApiFuture<'_, Languages>;

    fn replays(&self, query: ReplayQuery) -> ApiFuture<'_, ReplayPage>;

    fn replay(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayDetail>;

    fn replay_results(&self, arena_id: ArenaId) -> ApiFuture<'_, ReplayResults>;
}
