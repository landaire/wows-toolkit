//! Local HTTP and WebSocket API: the current match, ship details and pictures, game translations
//! and the replay index, served on loopback to programs on the same machine.

mod backend;
pub mod current_match;
mod error;
pub mod feed;
pub mod loopback;
pub mod replay;
mod route;
mod server;
pub mod ship;
pub mod translation;
mod websocket;

pub use backend::ApiFuture;
pub use backend::Backend;
pub use error::ApiError;
pub use error::ErrorBody;
pub use error::ErrorCode;
pub use error::ListenError;
pub use route::PREFIX;
pub use route::Route;
pub use route::TranslateQuery;
pub use route::route;
pub use server::Endpoint;
pub use server::LocalApiServer;
pub use server::MatchFeed;

#[cfg(test)]
mod tests;
