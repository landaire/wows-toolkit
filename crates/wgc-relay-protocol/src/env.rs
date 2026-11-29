/// Its presence tells `wgc_api.dll` that WGC started the game. The value is
/// not read.
pub const LAUNCH_MARKER_ENV: &str = "WGC_MARKER_JRQK3tEKaI2s2xT";

/// The Windows path of the directory the relay starts the game in. The client keeps its
/// preferences and profile relative to it, so a client started directly from `bin64` needs the
/// install root here. Absent or empty, the game starts in its executable's directory.
pub const GAME_DIR_ENV: &str = "WGC_RELAY_GAME_DIR";

/// `host:port` of the launcher's loopback listener.
pub const RELAY_ADDR_ENV: &str = "WGC_RELAY_ADDR";

/// The per-launch token in lowercase hex. Passed in the environment rather
/// than the command line, which other local users can read.
pub const RELAY_TOKEN_ENV: &str = "WGC_RELAY_TOKEN";
