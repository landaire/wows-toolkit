//! Process-level services of the desktop app: the HTTP client, the
//! tokio runtime, file dialogs, logging, settings storage, release updates and
//! the Twitch chat poll, and the answer to memory running short. Blocking
//! functions, futures and plain data only: the app schedules them on its
//! own executor.

pub mod app_ron;
pub mod child_process;
pub mod collab;
pub mod constants;
pub mod dialog;
pub mod game_data_cache;
pub mod http;
pub mod logging;
pub mod match_stats;
pub mod memory;
pub mod paths;
pub mod personal_rating;
pub mod runtime;
pub mod settings;
pub mod settings_writer;
pub mod share;
pub mod stats;
pub mod supervision;
pub mod twitch;
pub mod update;
pub mod upload;
