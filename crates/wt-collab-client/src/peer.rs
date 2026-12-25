// Connection lifecycle:
//
// Host: create endpoint, publish token -> accept connections -> handshake
// (Join -> SessionInfo + peer list) -> broadcast PeerAnnounce so existing
// peers accept the new joiner -> new joiner connects to each peer via MeshHello.
//
// Join: connect to host via token -> send Join -> receive SessionInfo with
// peer list -> connect to each peer via MeshHello -> accept incoming MeshHello
// from peers notified via PeerAnnounce.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::mpsc;
use web_time::Instant;

use parking_lot::Mutex;

use iroh::Endpoint;
use iroh::SecretKey;
use tracing::debug;
use tracing::error;
use tracing::info;
use tracing::trace;
use tracing::warn;
use wows_minimap_renderer::DrawCommand;

use crate::ConnectedUser;
use crate::OpenReplay;
use crate::PeerRole;
use crate::Permissions;
use crate::PlaybackFrame;
use crate::SessionCommand;
use crate::SessionEvent;
use crate::SessionState;
use crate::SessionStatus;
use crate::UserCursor;
use wt_collab_protocol::protocol;
use wt_collab_protocol::protocol::*;
use wt_collab_protocol::types::Annotation;
use wt_collab_protocol::types::color_from_name;
use wt_collab_protocol::validation::validate_annotation;
use wt_collab_protocol::validation::validate_frame_commands_count;
use wt_collab_protocol::validation::validate_peer_message;
/// Whether to host or join a session.
pub enum PeerMode {
    Host(HostParams),
    Join(JoinParams),
}

/// Parameters for hosting a session.
pub struct HostParams {
    pub toolkit_version: String,
    pub display_name: String,
    pub initial_render_options: CollabRenderOptions,
    /// Pre-serialized `PeerMessage::AssetBundle` bytes (length-prefixed rkyv).
    /// Shared so the UI thread can lazily populate it after game data loads.
    pub web_asset_bundle: Arc<Mutex<Option<Vec<u8>>>>,
}

/// Parameters for joining a session.
pub struct JoinParams {
    /// Session token (`toolkit-<base64>`).
    pub token: String,
    pub display_name: String,
    pub toolkit_version: String,
}

/// A frame to broadcast to all peers.
pub struct FrameBroadcast {
    pub replay_id: u64,
    pub clock: f32,
    pub frame_index: u32,
    pub total_frames: u32,
    pub game_duration: f32,
    pub commands: Vec<DrawCommand>,
}

/// Annotation events from the local UI.
pub enum LocalAnnotationEvent {
    /// Upsert an annotation by unique ID.
    Set { board_id: Option<u64>, id: u64, annotation: Annotation, owner: u64 },
    /// Remove a specific annotation by ID.
    Remove { board_id: Option<u64>, id: u64 },
    /// Remove all annotations.
    Clear { board_id: Option<u64> },
}

/// A name nothing else in the session holds.
///
/// Drawn at random rather than counted up: every peer mints its own, and two of
/// them naming something at the same moment must not land on the same number.
/// What a board, a capture point and an annotation are all known by.
pub fn fresh_id() -> u64 {
    rand::random()
}

impl LocalAnnotationEvent {
    /// A new annotation, under an id nothing else in the session holds.
    ///
    /// Drawn at random rather than counted up: every peer mints its own, and
    /// two of them drawing at once must not land on the same number.
    pub fn new_annotation(annotation: Annotation, owner: u64) -> Self {
        Self::Set { board_id: None, id: rand::random(), annotation, owner }
    }
}

/// Per-ship range overrides: vec of (entity_id, filter) pairs.
pub type RangeOverrideUpdate =
    Vec<(wows_replays::types::EntityId, wows_minimap_renderer::draw_command::ShipConfigFilter)>;

/// Per-ship trail overrides: set of player names whose trails are hidden.
pub type TrailOverrideUpdate = Vec<String>;

/// Cap point events from the local UI (tactics board).
pub enum LocalCapPointEvent {
    /// Upsert a cap point.
    Set(protocol::WireCapPoint),
    /// Remove a cap point by ID.
    Remove { id: u64 },
}

/// Unified channel for all UI -> peer task messages.
pub enum LocalEvent {
    /// Where this end's pointer is, or `None` once it has left every map.
    CursorPosition(Option<CursorAt>),
    Annotation(LocalAnnotationEvent),
    DisplayToggle(DisplayOptionField, bool),
    RangeOverrides(RangeOverrideUpdate),
    TrailOverrides(TrailOverrideUpdate),
    Ping([f32; 2]),
    /// Cap point edit (tactics board).
    CapPoint {
        board_id: u64,
        event: LocalCapPointEvent,
    },
    /// Tactics map opened — broadcast map info to peers.
    TacticsMapOpened {
        board_id: u64,
        owner_user_id: u64,
        map_name: String,
        /// Human-readable map name for display.
        display_name: String,
        map_id: u32,
        map_image_png: Vec<u8>,
        /// Map metadata for coordinate transforms.
        map_info: Option<wows_minimap_renderer::map_data::MapInfo>,
    },
    /// Tactics map closed.
    TacticsMapClosed {
        board_id: u64,
    },
    /// Ship silhouette for the stats panel (host → clients, sent once per replay).
    SelfSilhouette {
        data: Vec<u8>,
        width: u32,
        height: u32,
    },
    /// What the ships placed on a replay draw their range circles from (frame source only).
    PlacedShipRanges {
        replay_id: u64,
        ranges: wt_collab_protocol::types::PlacedShipRanges,
    },
}

/// Handle returned from `start_peer_session` for UI interaction.
pub struct PeerSessionHandle {
    /// Receive session events. The inbox sender wakes the UI on send, so the UI
    /// does not need to poll for events.
    pub event_inbox: crate::EventInbox,
    /// Send commands to the session.
    pub command_tx: mpsc::Sender<SessionCommand>,
    /// Send frames for broadcast (host/co-host only). `try_send` to avoid blocking.
    pub frame_tx: mpsc::SyncSender<FrameBroadcast>,
    /// Send local UI events (cursors, annotations, pings, etc.) to the peer task.
    pub local_tx: mpsc::Sender<LocalEvent>,
    /// Shared session state.
    pub state: Arc<Mutex<SessionState>>,
}

/// Start a peer session (host or join). Returns a handle for UI interaction.
///
/// The caller provides a shared `SessionState` that will be updated by the
/// background task and read by the UI. This ensures both sides see the same state.
pub fn start_peer_session(
    runtime: Arc<tokio::runtime::Runtime>,
    mode: PeerMode,
    state: Arc<Mutex<SessionState>>,
) -> PeerSessionHandle {
    // Bound now rather than on first read, so the task's first events
    // (handshake status, errors) wake whatever is drawing immediately.
    let event_inbox = crate::EventInbox::new(state.lock().waker.clone());
    let event_tx = event_inbox.sender();
    let (command_tx, command_rx) = mpsc::channel();
    let (frame_tx, frame_broadcast_rx) = mpsc::sync_channel(2);
    let (local_tx, local_rx) = mpsc::channel();

    // Reset the provided state for this new session.
    let is_host = matches!(&mode, PeerMode::Host(_));
    {
        let mut s = state.lock();
        s.role = if is_host { PeerRole::Host } else { PeerRole::Peer };
        s.status = if is_host { SessionStatus::Starting } else { SessionStatus::Connecting };
        s.my_user_id = 0;
        s.host_user_id = 0;
        s.frame_source_id = 0;
        s.connected_users.clear();
        s.permissions = Permissions::default();
        s.cursors.clear();
        s.token = None;
    }
    let state_clone = Arc::clone(&state);

    let task = runtime.spawn(peer_task(
        mode,
        event_tx.clone(),
        command_rx,
        frame_broadcast_rx,
        local_rx,
        Arc::clone(&state_clone),
    ));
    runtime.spawn(report_panic(task, event_tx, state_clone));

    PeerSessionHandle { event_inbox, command_tx, frame_tx, local_tx, state }
}
/// A connected peer in the mesh (from our perspective).
struct MeshPeer {
    user_id: u64,
    name: String,
    color: [u8; 3],
    role: PeerRole,
    /// Channel for sending serialized (length-prefixed) messages to this peer's writer task.
    msg_tx: tokio::sync::mpsc::Sender<Arc<Vec<u8>>>,
    /// What this peer's connection negotiated, which decides how a cursor is framed for it.
    version: WireVersion,
    /// How many times this peer has requested assets. Capped at 5.
    asset_request_count: u8,
    /// Asked for the web assets and has not been sent them.
    awaiting_assets: bool,
}

/// Shared mesh state accessible from multiple tasks.
struct MeshState {
    /// All connected peers keyed by user_id.
    peers: HashMap<u64, MeshPeer>,
    /// Our own identity.
    my_user_id: u64,
    my_name: String,
    my_color: [u8; 3],
    my_role: PeerRole,
    /// The original host's user_id (immutable, used for authority checks).
    host_user_id: u64,
    /// Current frame source user_id.
    frame_source_id: u64,
    /// Current permissions.
    permissions: Permissions,
}

impl MeshState {
    fn role_of(&self, user_id: u64) -> PeerRole {
        if user_id == self.my_user_id {
            self.my_role
        } else if let Some(p) = self.peers.get(&user_id) {
            p.role
        } else {
            PeerRole::Peer
        }
    }

    fn is_authority(&self, user_id: u64) -> bool {
        let role = self.role_of(user_id);
        role.is_host() || role.is_co_host()
    }
}
async fn peer_task(
    mode: PeerMode,
    event_tx: crate::EventSender,
    command_rx: mpsc::Receiver<SessionCommand>,
    frame_broadcast_rx: mpsc::Receiver<FrameBroadcast>,
    local_rx: mpsc::Receiver<LocalEvent>,
    ui_state: Arc<Mutex<SessionState>>,
) {
    match mode {
        PeerMode::Host(params) => {
            host_main(params, event_tx, command_rx, frame_broadcast_rx, local_rx, ui_state).await;
        }
        PeerMode::Join(params) => {
            join_main(params, event_tx, command_rx, frame_broadcast_rx, local_rx, ui_state).await;
        }
    }
}
async fn host_main(
    params: HostParams,
    event_tx: crate::EventSender,
    command_rx: mpsc::Receiver<SessionCommand>,
    frame_broadcast_rx: mpsc::Receiver<FrameBroadcast>,
    local_rx: mpsc::Receiver<LocalEvent>,
    ui_state: Arc<Mutex<SessionState>>,
) {
    // Create iroh endpoint.
    let secret_key = SecretKey::from_bytes(&rand::random::<[u8; 32]>());
    let endpoint = match Endpoint::builder(iroh::endpoint::presets::N0)
        .secret_key(secret_key)
        .alpns(WireVersion::alpns())
        .bind()
        .await
    {
        Ok(ep) => ep,
        Err(e) => {
            let msg = format!("Failed to bind iroh endpoint: {e}");
            error!("{msg}");
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
    };

    endpoint.online().await;

    // Generate the session token: toolkit-<base64url(zlib(public_key_bytes))>.
    // Both host and client use iroh's default relay, so the relay URL
    // is implicit and doesn't need to be in the token.
    let token = encode_token(&endpoint.addr().id);

    let my_user_id = 0u64;
    let my_color = color_from_name(&params.display_name);

    // Initialize mesh state.
    let mesh = Arc::new(Mutex::new(MeshState {
        peers: HashMap::new(),
        my_user_id,
        my_name: params.display_name.clone(),
        my_color,
        my_role: PeerRole::Host,
        host_user_id: my_user_id,
        frame_source_id: my_user_id,
        permissions: Permissions::default(),
    }));

    // Update UI state.
    {
        let mut s = ui_state.lock();
        s.my_user_id = my_user_id;
        s.host_user_id = my_user_id;
        s.frame_source_id = my_user_id;
        s.token = Some(token);
        s.status = SessionStatus::Active;
        s.cursors.push(UserCursor::new(my_user_id, params.display_name.clone(), my_color));
        s.connected_users.push(ConnectedUser {
            id: my_user_id,
            name: params.display_name.clone(),
            color: my_color,
            role: PeerRole::Host,
            client_type: ClientType::Desktop { toolkit_version: params.toolkit_version.clone() },
        });
    }
    event_tx.send(SessionEvent::Started);
    info!("Collab host session started");

    // Frame compression channel (broadcast to all peers).
    let (frame_bytes_tx, _) = tokio::sync::broadcast::channel::<Arc<Vec<u8>>>(4);
    let frame_bytes_tx_clone = frame_bytes_tx.clone();

    // Last compressed frame, sent to newly joining peers so they get an
    // immediate picture instead of waiting for the next frame tick.
    let last_frame_bytes: Arc<Mutex<Option<Arc<Vec<u8>>>>> = Arc::new(Mutex::new(None));
    let last_frame_clone = Arc::clone(&last_frame_bytes);

    // Spawn frame compression task.
    let _frame_task = tokio::task::spawn_blocking(move || {
        while let Ok(frame) = frame_broadcast_rx.recv() {
            if let Some(framed) = serialize_frame(&frame) {
                let arc = Arc::new(framed);
                *last_frame_clone.lock() = Some(Arc::clone(&arc));
                let _ = frame_bytes_tx_clone.send(arc);
            }
        }
    });

    let next_user_id = Arc::new(std::sync::atomic::AtomicU64::new(1));

    // Channel for incoming peer messages from all connections.
    let (peer_msg_tx, mut peer_msg_rx) = tokio::sync::mpsc::channel::<(u64, PeerMessage)>(256);

    // Main loop.
    let mut shutdown = false;
    while !shutdown {
        tokio::select! {
            // Accept new connections.
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else {
                    info!("Endpoint closed, stopping host");
                    break;
                };
                let conn = match incoming.await {
                    Ok(c) => c,
                    Err(e) => {
                        warn!("Failed to accept connection: {e}");
                        continue;
                    }
                };

                let user_id = next_user_id.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

                let mesh_clone = Arc::clone(&mesh);
                let ui_state_clone = Arc::clone(&ui_state);
                let event_tx_clone = event_tx.clone();
                let peer_msg_tx_clone = peer_msg_tx.clone();
                let frame_rx = frame_bytes_tx.subscribe();
                let endpoint_clone = endpoint.clone();

                let toolkit_version = params.toolkit_version.clone();
                let initial_render_options = params.initial_render_options.clone();
                let open_replays: Vec<protocol::ReplayInfo> = ui_state.lock().open_replays.iter().map(|r| {
                    protocol::ReplayInfo {
                        replay_id: r.replay_id,
                        replay_name: r.replay_name.clone(),
                        map_image_png: r.map_image_png.clone(),
                        game_version: r.game_version.clone(),
                        map_name: r.map_name.clone(),
                        display_name: r.display_name.clone(),
                    }
                }).collect();
                debug!("Peer {user_id} joining: {} open replay(s) in SessionInfo", open_replays.len());
                let last_frame_for_peer = Arc::clone(&last_frame_bytes);
                let web_asset_bundle = params.web_asset_bundle.lock().clone();

                tokio::spawn(async move {
                    host_accept_peer(
                        conn,
                        user_id,
                        &toolkit_version,
                        &initial_render_options,
                        open_replays,
                        &endpoint_clone,
                        mesh_clone,
                        ui_state_clone,
                        event_tx_clone,
                        peer_msg_tx_clone,
                        frame_rx,
                        last_frame_for_peer,
                        web_asset_bundle,
                    )
                    .await;
                });
            }

            // Process incoming peer messages.
            Some((sender_id, msg)) = peer_msg_rx.recv() => {
                // Answered from the tick below, once the bundle is built.
                if matches!(&msg, PeerMessage::RequestAssets) {
                    note_asset_request(&mut mesh.lock(), sender_id);
                } else {
                    handle_incoming_message(
                        sender_id,
                        msg,
                        &mesh,
                        &ui_state,
                        &event_tx,
                    );
                }
            }

            // Process UI commands + local events (non-blocking).
            _ = tokio::task::yield_now() => {
                answer_asset_requests(&mut mesh.lock(), &params.web_asset_bundle);

                // Commands from UI.
                while let Ok(cmd) = command_rx.try_recv() {
                    let asked = follow_host_command(cmd, &params.initial_render_options, &mesh, &ui_state, &event_tx);
                    if asked.is_break() {
                        shutdown = true;
                        break;
                    }
                }

                // Drain local UI events.
                while let Ok(evt) = local_rx.try_recv() {
                    match evt {
                        LocalEvent::CursorPosition(at) => {
                            let msg = move_own_cursor(&ui_state, my_user_id, at);
                            broadcast_to_mesh(&mesh, &msg);
                        }
                        LocalEvent::Annotation(evt) => {
                            let msg = match &evt {
                                LocalAnnotationEvent::Set { board_id, id, annotation, owner } => {
                                    let mut s = ui_state.lock();
                                    let sync = if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            &mut board.annotation_sync
                                        } else { continue; }
                                    } else {
                                        s.current_annotation_sync.get_or_insert_with(Default::default)
                                    };
                                    if let Some(pos) = sync.ids.iter().position(|&eid| eid == *id) {
                                        sync.annotations[pos] = annotation.clone();
                                        sync.owners[pos] = *owner;
                                    } else {
                                        sync.annotations.push(annotation.clone());
                                        sync.owners.push(*owner);
                                        sync.ids.push(*id);
                                    }
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) { board.annotation_sync_version += 1; }
                                        s.tactics_boards_version += 1;
                                    } else { s.annotation_sync_version += 1; }
                                    PeerMessage::SetAnnotation { board_id: *board_id, id: *id, annotation: annotation.clone(), owner: *owner }
                                }
                                LocalAnnotationEvent::Remove { board_id, id } => {
                                    let mut s = ui_state.lock();
                                    let sync = if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            &mut board.annotation_sync
                                        } else { continue; }
                                    } else if let Some(ref mut sync) = s.current_annotation_sync { sync } else { continue; };
                                    if let Some(pos) = sync.ids.iter().position(|&eid| eid == *id) {
                                        sync.annotations.remove(pos);
                                        sync.owners.remove(pos);
                                        sync.ids.remove(pos);
                                    }
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) { board.annotation_sync_version += 1; }
                                        s.tactics_boards_version += 1;
                                    } else { s.annotation_sync_version += 1; }
                                    PeerMessage::RemoveAnnotation { board_id: *board_id, id: *id }
                                }
                                LocalAnnotationEvent::Clear { board_id } => {
                                    let mut s = ui_state.lock();
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            board.annotation_sync = Default::default();
                                            board.annotation_sync_version += 1;
                                        }
                                        s.tactics_boards_version += 1;
                                    } else if let Some(sync) = s.current_annotation_sync.as_mut() {
                                        sync.annotations.clear();
                                        sync.owners.clear();
                                        sync.ids.clear();
                                        s.annotation_sync_version += 1;
                                    }
                                    PeerMessage::ClearAnnotations { board_id: *board_id }
                                }
                            };
                            broadcast_to_mesh(&mesh, &msg);
                        }
                        // Held without a version bump, since this end already shows it, so a
                        // peer joining later is sent what the host shows now.
                        LocalEvent::DisplayToggle(field, value) => {
                            ui_state
                                .lock()
                                .current_render_options
                                .get_or_insert_with(|| params.initial_render_options.clone())
                                .set_field(field, value);
                            broadcast_to_mesh(&mesh, &PeerMessage::ToggleDisplayOption { field, value });
                        }
                        LocalEvent::RangeOverrides(overrides) => {
                            ui_state.lock().current_range_overrides = Some(overrides.clone());
                            broadcast_to_mesh(&mesh, &PeerMessage::ShipRangeOverrides { overrides });
                        }
                        LocalEvent::TrailOverrides(hidden) => {
                            ui_state.lock().current_trail_hidden = Some(hidden.clone());
                            broadcast_to_mesh(&mesh, &PeerMessage::ShipTrailOverrides { hidden });
                        }
                        LocalEvent::Ping(pos) => {
                            let my_color = mesh.lock().my_color;
                            broadcast_to_mesh(&mesh, &PeerMessage::Ping { user_id: my_user_id, pos, color: my_color });
                        }
                        LocalEvent::CapPoint { board_id, event: evt } => {
                            let msg = match &evt {
                                LocalCapPointEvent::Set(cp) => {
                                    debug!("Host peer task: SetCapPoint board={board_id} id={} radius={}", cp.id, cp.radius);
                                    let mut s = ui_state.lock();
                                    if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                                        let sync = &mut board.cap_point_sync;
                                        if let Some(pos) = sync.cap_points.iter().position(|c| c.id == cp.id) {
                                            sync.cap_points[pos] = cp.clone();
                                        } else {
                                            sync.cap_points.push(cp.clone());
                                        }
                                        board.cap_point_sync_version += 1;
                                        s.tactics_boards_version += 1;
                                    }
                                    PeerMessage::SetCapPoint { board_id, cap_point: cp.clone() }
                                }
                                LocalCapPointEvent::Remove { id } => {
                                    debug!("Host peer task: RemoveCapPoint board={board_id} id={id}");
                                    let mut s = ui_state.lock();
                                    if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                                        board.cap_point_sync.cap_points.retain(|c| c.id != *id);
                                        board.cap_point_sync_version += 1;
                                        s.tactics_boards_version += 1;
                                    }
                                    PeerMessage::RemoveCapPoint { board_id, id: *id }
                                }
                            };
                            broadcast_to_mesh(&mesh, &msg);
                        }
                        LocalEvent::TacticsMapOpened { board_id, owner_user_id, map_name, display_name, map_id, map_image_png, map_info } => {
                            {
                                let mut s = ui_state.lock();
                                let owner = if owner_user_id == 0 { s.my_user_id } else { owner_user_id };
                                let board = s.tactics_boards.entry(board_id).or_default();
                                board.owner_user_id = owner;
                                board.tactics_map = crate::TacticsMapInfo {
                                    map_name: map_name.clone(),
                                    display_name: display_name.clone(),
                                    map_id,
                                    map_image_png: map_image_png.clone(),
                                    map_info: map_info.clone(),
                                };
                                s.tactics_boards_version += 1;
                                s.wake();
                            }
                            let owner = ui_state.lock().my_user_id;
                            broadcast_to_mesh(&mesh, &PeerMessage::TacticsMapOpened { board_id, owner_user_id: owner, map_name, display_name, map_id, map_image_png, map_info });
                        }
                        LocalEvent::TacticsMapClosed { board_id } => {
                            {
                                let mut s = ui_state.lock();
                                s.tactics_boards.remove(&board_id);
                                s.tactics_boards_version += 1;
                                s.wake();
                            }
                            broadcast_to_mesh(&mesh, &PeerMessage::TacticsMapClosed { board_id });
                        }
                        LocalEvent::SelfSilhouette { data, width, height } => {
                            broadcast_to_mesh(&mesh, &PeerMessage::SelfSilhouette { data, width, height });
                        }
                        // Held without a version bump, since this end already draws them, so a
                        // peer joining later is sent them.
                        LocalEvent::PlacedShipRanges { replay_id, ranges } => {
                            ui_state.lock().placed_ship_ranges.insert(replay_id, ranges.clone());
                            broadcast_to_mesh(&mesh, &PeerMessage::PlacedShipRanges { replay_id, ranges });
                        }
                    }
                }

                tokio::time::sleep(std::time::Duration::from_millis(16)).await;
            }
        }
    }

    // Cleanup.
    endpoint.close().await;
    event_tx.send(SessionEvent::Ended);
    ui_state.lock().clear_session_data();
    info!("Collab host session ended");
}

/// Carries out what this end asks of the session it hosts, and wakes the UI: nothing arrives from
/// a peer to say that the session changed. `Break` when it asks for the session to stop.
fn follow_host_command(
    cmd: SessionCommand,
    initial_render_options: &CollabRenderOptions,
    mesh: &Arc<Mutex<MeshState>>,
    ui_state: &Mutex<SessionState>,
    event_tx: &crate::EventSender,
) -> ControlFlow<()> {
    match cmd {
        SessionCommand::Stop => return ControlFlow::Break(()),
        SessionCommand::SetPermissions(p) => {
            let msg = PeerMessage::Permissions {
                annotations_locked: p.annotations_locked,
                settings_locked: p.settings_locked,
            };
            broadcast_to_mesh(mesh, &msg);
            mesh.lock().permissions = p.clone();
            ui_state.lock().permissions = p;
        }
        SessionCommand::ResetClientOverrides => {
            broadcast_to_mesh(mesh, &PeerMessage::RenderOptions(initial_render_options.clone()));
        }
        SessionCommand::SyncAnnotations { board_id, annotations, owners, ids } => {
            {
                let mut s = ui_state.lock();
                if let Some(bid) = board_id {
                    let board = s.tactics_boards.entry(bid).or_default();
                    board.annotation_sync = crate::AnnotationSyncState {
                        annotations: annotations.clone(),
                        owners: owners.clone(),
                        ids: ids.clone(),
                    };
                    board.annotation_sync_version += 1;
                    s.tactics_boards_version += 1;
                } else {
                    s.current_annotation_sync = Some(crate::AnnotationSyncState {
                        annotations: annotations.clone(),
                        owners: owners.clone(),
                        ids: ids.clone(),
                    });
                    s.annotation_sync_version += 1;
                }
            }
            broadcast_to_mesh(mesh, &PeerMessage::AnnotationSync { board_id, annotations, owners, ids });
        }
        SessionCommand::OpenWindowForEveryone { window_id } => {
            broadcast_to_mesh(mesh, &PeerMessage::OpenWindowForEveryone { window_id });
            ui_state.lock().force_open_window_ids.insert(window_id);
        }
        SessionCommand::PromoteToCoHost { user_id } => {
            broadcast_to_mesh(mesh, &PeerMessage::PromoteToCoHost { user_id });
            // Update local role map.
            if let Some(peer) = mesh.lock().peers.get_mut(&user_id) {
                peer.role = PeerRole::CoHost;
            }
            if let Some(u) = ui_state.lock().connected_users.iter_mut().find(|u| u.id == user_id) {
                u.role = PeerRole::CoHost;
            }
            event_tx.send(SessionEvent::PeerPromoted { user_id });
        }
        SessionCommand::BecomeFrameSource => {
            let my_user_id = mesh.lock().my_user_id;
            broadcast_to_mesh(mesh, &PeerMessage::FrameSourceChanged { source_user_id: my_user_id });
            mesh.lock().frame_source_id = my_user_id;
            ui_state.lock().frame_source_id = my_user_id;
            event_tx.send(SessionEvent::FrameSourceChanged { source_user_id: my_user_id });
        }
        SessionCommand::ReplayOpened {
            replay_id,
            replay_name,
            map_image_png,
            game_version,
            map_name,
            display_name,
        } => {
            // Store in session state (deduplicate by replay_id).
            {
                let mut s = ui_state.lock();
                if !s.open_replays.iter().any(|r| r.replay_id == replay_id) {
                    s.open_replays.push(OpenReplay {
                        replay_id,
                        replay_name: replay_name.clone(),
                        map_image_png: map_image_png.clone(),
                        game_version: game_version.clone(),
                        map_name: map_name.clone(),
                        display_name: display_name.clone(),
                    });
                }
            }
            let msg = PeerMessage::ReplayOpened {
                replay_id,
                replay_name,
                map_image_png,
                game_version,
                map_name,
                display_name,
            };
            broadcast_to_mesh(mesh, &msg);
        }
        SessionCommand::ReplayClosed { replay_id } => {
            // Remove from session state and clear annotations.
            {
                let mut s = ui_state.lock();
                s.open_replays.retain(|r| r.replay_id != replay_id);
                s.current_annotation_sync = None;
                s.annotation_sync_version += 1;
                s.placed_ship_ranges.remove(&replay_id);
            }
            broadcast_to_mesh(mesh, &PeerMessage::ReplayClosed { replay_id });
        }
        SessionCommand::SyncCapPoints { board_id, cap_points } => {
            {
                let mut s = ui_state.lock();
                let board = s.tactics_boards.entry(board_id).or_default();
                board.cap_point_sync = crate::CapPointSyncState { cap_points: cap_points.clone() };
                board.cap_point_sync_version += 1;
                s.tactics_boards_version += 1;
            }
            broadcast_to_mesh(mesh, &PeerMessage::CapPointSync { board_id, cap_points });
        }
    }
    ui_state.lock().wake();

    ControlFlow::Continue(())
}

/// The most asset bundles one peer may ask for.
const MAX_ASSET_REQUESTS: u8 = 5;

/// Marks `user_id` as waiting for the web assets, up to [`MAX_ASSET_REQUESTS`] times.
fn note_asset_request(mesh: &mut MeshState, user_id: u64) {
    let Some(peer) = mesh.peers.get_mut(&user_id) else { return };
    if peer.asset_request_count >= MAX_ASSET_REQUESTS {
        debug!("Ignoring RequestAssets from {user_id}: limit reached");
        return;
    }
    peer.asset_request_count += 1;
    peer.awaiting_assets = true;
}

/// Sends the web assets to every waiting peer once they are built. A web client stops asking
/// after a few tries, so a request that came before the assets is kept.
fn answer_asset_requests(mesh: &mut MeshState, bundle: &Mutex<Option<Vec<u8>>>) {
    if !mesh.peers.values().any(|peer| peer.awaiting_assets) {
        return;
    }
    let Some(bytes) = bundle.lock().clone().map(Arc::new) else { return };
    for peer in mesh.peers.values_mut().filter(|peer| peer.awaiting_assets) {
        debug!("Sending AssetBundle to peer {} on request", peer.user_id);
        peer.awaiting_assets = peer.msg_tx.try_send(Arc::clone(&bytes)).is_err();
    }
}

/// Handle an incoming connection on the host: handshake, register, announce.
#[allow(clippy::too_many_arguments)]
async fn host_accept_peer(
    conn: iroh::endpoint::Connection,
    user_id: u64,
    toolkit_version: &str,
    initial_render_options: &CollabRenderOptions,
    open_replays: Vec<protocol::ReplayInfo>,
    endpoint: &Endpoint,
    mesh: Arc<Mutex<MeshState>>,
    ui_state: Arc<Mutex<SessionState>>,
    event_tx: crate::EventSender,
    peer_msg_tx: tokio::sync::mpsc::Sender<(u64, PeerMessage)>,
    mut frame_rx: tokio::sync::broadcast::Receiver<Arc<Vec<u8>>>,
    last_frame_bytes: Arc<Mutex<Option<Arc<Vec<u8>>>>>,
    web_asset_bundle: Option<Vec<u8>>,
) {
    let Some(version) = WireVersion::of(&conn) else {
        warn!("Peer {user_id} negotiated an unknown ALPN");
        return;
    };
    let (mut send, mut recv) = match conn.accept_bi().await {
        Ok(s) => s,
        Err(e) => {
            warn!("Failed to accept bi stream from peer: {e}");
            return;
        }
    };

    // Expect Join within 5 seconds.
    let join_msg =
        match tokio::time::timeout(std::time::Duration::from_secs(5), read_peer_message(&mut recv, MAX_MESSAGE_SIZE))
            .await
        {
            Ok(Ok(Some(msg))) => msg,
            _ => {
                warn!("Peer {user_id} did not send Join in time");
                return;
            }
        };

    let (client_name, client_type) = match &join_msg {
        PeerMessage::Join { name, client_type } => {
            // Disambiguate duplicate names (case-insensitive) by appending the user_id.
            let name_taken = {
                let m = mesh.lock();
                m.my_name.eq_ignore_ascii_case(name) || m.peers.values().any(|p| p.name.eq_ignore_ascii_case(name))
            };
            let final_name = if name_taken { format!("{name} ({user_id})") } else { name.clone() };
            (final_name, client_type.clone())
        }
        _ => {
            warn!("Peer {user_id} sent non-Join as first message");
            return;
        }
    };

    let color = color_from_name(&client_name);

    // Validate version — reject clients whose protocol version doesn't match.
    let client_ver = match &client_type {
        ClientType::Desktop { toolkit_version: v } | ClientType::Web { client_version: v } => v,
    };
    if client_ver != toolkit_version {
        let msg = PeerMessage::Rejected {
            reason: format!("Version mismatch: host is v{toolkit_version}, you have v{client_ver}"),
        };
        let _ = write_peer_message(&mut send, &msg).await;
        return;
    }

    // Validate name.
    if let Err(e) = validate_peer_message(&join_msg) {
        let msg = PeerMessage::Rejected { reason: format!("Invalid join request: {e}") };
        let _ = write_peer_message(&mut send, &msg).await;
        return;
    }

    // Build peer list (all existing peers + self/host).
    let (peers_list, current_perms, frame_source_id) = {
        let m = mesh.lock();
        let mut peers = Vec::new();
        // Add the host itself.
        let my_addr_json = match serde_json::to_string(&endpoint.addr()) {
            Ok(j) => j,
            Err(_) => return,
        };
        peers.push(PeerInfo {
            user_id: m.my_user_id,
            name: m.my_name.clone(),
            color: m.my_color,
            endpoint_addr_json: my_addr_json,
        });
        // Add existing peers (we don't have their endpoint addrs easily, but
        // we can skip them — they'll receive PeerAnnounce and initiate connection).
        // Actually for mesh, the joiner needs to connect to all existing peers.
        // The host doesn't store endpoint addrs for peers. Instead, existing peers
        // will receive PeerAnnounce and accept connections from the new joiner.
        // So peers list only contains the host for now — the mesh is established
        // by existing peers accepting connections after PeerAnnounce.
        (peers, m.permissions.clone(), m.frame_source_id)
    };

    // Send SessionInfo.
    let assigned_identity = PeerIdentity { user_id, name: client_name.clone(), color };
    let session_info = PeerMessage::SessionInfo {
        toolkit_version: toolkit_version.to_string(),
        peers: peers_list,
        assigned_identity,
        frame_source_id,
        open_replays,
    };
    if write_peer_message(&mut send, &session_info).await.is_err() {
        return;
    }

    // Announce the new peer to UI and existing peers immediately after handshake,
    // before sending large payloads (AssetBundle etc.) that may take a while.
    let join_notify = PeerMessage::UserJoined { user_id, name: client_name.clone(), color };
    broadcast_to_mesh(&mesh, &join_notify);

    // Create per-peer message channel.
    let (msg_tx, mut msg_rx) = tokio::sync::mpsc::channel::<Arc<Vec<u8>>>(64);

    // Register in mesh.
    let user = ConnectedUser {
        id: user_id,
        name: client_name.clone(),
        color,
        role: PeerRole::Peer,
        client_type: client_type.clone(),
    };
    {
        let mut m = mesh.lock();
        m.peers.insert(
            user_id,
            MeshPeer {
                user_id,
                name: client_name.clone(),
                color,
                role: PeerRole::Peer,
                msg_tx,
                version,
                asset_request_count: 0,
                awaiting_assets: false,
            },
        );
    }
    {
        let mut s = ui_state.lock();
        s.connected_users.push(user.clone());
        s.cursors.push(UserCursor::new(user_id, client_name.clone(), color));
    }
    event_tx.send(SessionEvent::UserJoined(user));
    info!("Peer {user_id} ({client_name}) joined session");

    // Send setup data (asset bundle, permissions, render options, annotations,
    // tactics boards). If any send fails, we fall through to cleanup below.
    let setup_ok = async {
        // Send asset bundle to web clients (pre-serialized bytes, written directly).
        if matches!(&client_type, ClientType::Web { .. }) {
            if let Some(ref bundle_bytes) = web_asset_bundle {
                debug!("Sending AssetBundle ({} bytes) to web peer {user_id}", bundle_bytes.len());
                if send.write_all(bundle_bytes).await.is_err() {
                    warn!("Failed to send AssetBundle to peer {user_id}");
                    return false;
                }
            } else {
                debug!("No AssetBundle available for web peer {user_id}");
            }
        }

        // Send current permissions.
        let perm_msg = PeerMessage::Permissions {
            annotations_locked: current_perms.annotations_locked,
            settings_locked: current_perms.settings_locked,
        };
        if write_peer_message(&mut send, &perm_msg).await.is_err() {
            return false;
        }

        // Send what the host shows now, which differs from what the session started with once
        // anyone has changed a layer or a ship's ranges or trail.
        let display_msgs: Vec<_> = {
            let s = ui_state.lock();
            let options = s.current_render_options.clone().unwrap_or_else(|| initial_render_options.clone());
            std::iter::once(PeerMessage::RenderOptions(options))
                .chain(s.current_range_overrides.clone().map(|overrides| PeerMessage::ShipRangeOverrides { overrides }))
                .chain(s.current_trail_hidden.clone().map(|hidden| PeerMessage::ShipTrailOverrides { hidden }))
                .collect()
        };
        for msg in display_msgs {
            if write_peer_message(&mut send, &msg).await.is_err() {
                return false;
            }
        }

        // Send current replay-context annotations if any.
        let ann_msg = {
            let s = ui_state.lock();
            s.current_annotation_sync.as_ref().and_then(|sync| {
                if sync.annotations.is_empty() {
                    None
                } else {
                    Some(PeerMessage::AnnotationSync {
                        board_id: None,
                        annotations: sync.annotations.clone(),
                        owners: sync.owners.clone(),
                        ids: sync.ids.clone(),
                    })
                }
            })
        };
        if let Some(msg) = ann_msg
            && write_peer_message(&mut send, &msg).await.is_err()
        {
            return false;
        }

        let replay_msgs = replay_catch_up(&ui_state.lock(), version);
        for msg in replay_msgs {
            if write_peer_message(&mut send, &msg).await.is_err() {
                return false;
            }
        }

        // Send all open tactics boards (map + cap points + annotations per board).
        let board_msgs: Vec<_> = {
            let s = ui_state.lock();
            s.tactics_boards
                .iter()
                .map(|(&bid, board)| {
                    let tmap = PeerMessage::TacticsMapOpened {
                        board_id: bid,
                        owner_user_id: board.owner_user_id,
                        map_name: board.tactics_map.map_name.clone(),
                        display_name: board.tactics_map.display_name.clone(),
                        map_id: board.tactics_map.map_id,
                        map_image_png: board.tactics_map.map_image_png.clone(),
                        map_info: board.tactics_map.map_info.clone(),
                    };
                    let cap = if board.cap_point_sync.cap_points.is_empty() {
                        None
                    } else {
                        Some(PeerMessage::CapPointSync {
                            board_id: bid,
                            cap_points: board.cap_point_sync.cap_points.clone(),
                        })
                    };
                    let ann = if board.annotation_sync.annotations.is_empty() {
                        None
                    } else {
                        Some(PeerMessage::AnnotationSync {
                            board_id: Some(bid),
                            annotations: board.annotation_sync.annotations.clone(),
                            owners: board.annotation_sync.owners.clone(),
                            ids: board.annotation_sync.ids.clone(),
                        })
                    };
                    (tmap, cap, ann)
                })
                .collect()
        };
        for (tmap_msg, cap_msg, ann_msg) in board_msgs {
            if write_peer_message(&mut send, &tmap_msg).await.is_err() {
                return false;
            }
            if let Some(msg) = cap_msg
                && write_peer_message(&mut send, &msg).await.is_err()
            {
                return false;
            }
            if let Some(msg) = ann_msg
                && write_peer_message(&mut send, &msg).await.is_err()
            {
                return false;
            }
        }

        // Send the last frame inside setup_ok so a write failure runs the peer cleanup below.
        let last_frame = last_frame_bytes.lock().clone();
        if let Some(frame_data) = last_frame {
            info!("Sending last frame ({} bytes) to peer {user_id}", frame_data.len());
            if send.write_all(&frame_data).await.is_err() {
                return false;
            }
        } else {
            info!("No last frame available for peer {user_id}");
        }

        true
    }
    .await;

    if !setup_ok {
        // Clean up the mesh/UI registration we did above.
        mesh.lock().peers.remove(&user_id);
        {
            let mut s = ui_state.lock();
            s.connected_users.retain(|u| u.id != user_id);
            s.cursors.retain(|c| c.user_id != user_id);
        }
        let leave_msg = PeerMessage::UserLeft { user_id };
        broadcast_to_mesh(&mesh, &leave_msg);
        event_tx.send(SessionEvent::UserLeft { user_id, name: client_name, timed_out: false });
        return;
    }

    // Spawn a dedicated reader task so that read_peer_message is never
    // cancelled mid-read by a tokio::select! branch (cancelling a read_exact
    // that has partially consumed QUIC stream data corrupts the framing).
    let (host_read_tx, mut host_read_rx) = tokio::sync::mpsc::channel::<Result<PeerMessage, String>>(16);
    tokio::spawn(async move {
        loop {
            match read_peer_message(&mut recv, MAX_MESSAGE_SIZE).await {
                Ok(Some(msg)) => {
                    if host_read_tx.send(Ok(msg)).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let _ = host_read_tx.send(Err(e.to_string())).await;
                    break;
                }
            }
        }
    });

    // Heartbeat state.
    let mut last_received = tokio::time::Instant::now();
    let mut heartbeat_interval = tokio::time::interval(std::time::Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
    heartbeat_interval.tick().await; // consume immediate first tick
    let heartbeat_bytes = frame_peer_message(&PeerMessage::Heartbeat).expect("heartbeat serialization cannot fail");
    let mut timed_out = false;

    // Message loop for this peer.
    loop {
        tokio::select! {
            // Biased: drain control messages (ReplayOpened, etc.) before frames,
            // so clients always create renderers before receiving frame data.
            biased;

            msg_result = host_read_rx.recv() => {
                match msg_result {
                    Some(Ok(msg)) => {
                        if matches!(&msg, PeerMessage::Heartbeat) {
                            last_received = tokio::time::Instant::now();
                            continue;
                        }
                        if let Err(e) = validate_peer_message(&msg) {
                            warn!("Peer {user_id} sent invalid message: {e}");
                            continue;
                        }
                        last_received = tokio::time::Instant::now();
                        let _ = peer_msg_tx.send((user_id, msg)).await;
                    }
                    Some(Err(e)) => {
                        warn!("Peer {user_id} read error: {e}");
                        break;
                    }
                    None => {
                        debug!("Peer {user_id} stream closed");
                        break;
                    }
                }
            }

            // Forward per-peer messages (control: ReplayOpened, UserJoined, etc.).
            // Must be drained before frames so clients create renderers first.
            Some(data) = msg_rx.recv() => {
                if send.write_all(&data).await.is_err() {
                    break;
                }
            }

            // Forward broadcast frames.
            frame_data = frame_rx.recv() => {
                match frame_data {
                    Ok(data) => {
                        if send.write_all(&data).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        debug!("Peer {user_id} lagged {n} frames");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }

            // Heartbeat: send keepalive and check for timeout.
            _ = heartbeat_interval.tick() => {
                if last_received.elapsed() > std::time::Duration::from_secs(HEARTBEAT_TIMEOUT_SECS) {
                    warn!("Peer {user_id} heartbeat timeout");
                    timed_out = true;
                    break;
                }
                if send.write_all(&heartbeat_bytes).await.is_err() {
                    break;
                }
            }
        }
    }

    // Cleanup.
    {
        mesh.lock().peers.remove(&user_id);
    }
    {
        let mut s = ui_state.lock();
        s.connected_users.retain(|u| u.id != user_id);
        s.cursors.retain(|c| c.user_id != user_id);
    }
    let leave_msg = PeerMessage::UserLeft { user_id };
    broadcast_to_mesh(&mesh, &leave_msg);
    event_tx.send(SessionEvent::UserLeft { user_id, name: client_name.clone(), timed_out });
    info!("Peer {user_id} ({client_name}) left session");
}

/// The open replays and their placed ships' ranges, in the form a peer joining on `version`
/// decodes, so it creates their views and draws what is on them.
///
/// `SessionInfo.open_replays` carries the replays for the desktop client, but the web client
/// needs discrete `ReplayOpened` messages.
fn replay_catch_up(s: &SessionState, version: WireVersion) -> Vec<PeerMessage> {
    let opened = s.open_replays.iter().map(|r| PeerMessage::ReplayOpened {
        replay_id: r.replay_id,
        replay_name: r.replay_name.clone(),
        map_image_png: r.map_image_png.clone(),
        game_version: r.game_version.clone(),
        map_name: r.map_name.clone(),
        display_name: r.display_name.clone(),
    });
    let ranges = s
        .placed_ship_ranges
        .iter()
        .map(|(&replay_id, ranges)| PeerMessage::PlacedShipRanges { replay_id, ranges: ranges.clone() });

    opened
        .chain(ranges)
        .filter_map(|msg| {
            let rewritten = match msg.for_version(version)? {
                std::borrow::Cow::Borrowed(_) => None,
                std::borrow::Cow::Owned(rewritten) => Some(rewritten),
            };
            Some(rewritten.unwrap_or(msg))
        })
        .collect()
}

async fn join_main(
    params: JoinParams,
    event_tx: crate::EventSender,
    command_rx: mpsc::Receiver<SessionCommand>,
    frame_broadcast_rx: mpsc::Receiver<FrameBroadcast>,
    local_rx: mpsc::Receiver<LocalEvent>,
    ui_state: Arc<Mutex<SessionState>>,
) {
    // Decode the session token to extract the host's node ID.
    let host_node_id = match decode_token(&params.token) {
        Ok(id) => id,
        Err(e) => {
            let msg = format!("Invalid session token: {e}");
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
    };

    // Create endpoint and connect to host.
    let endpoint = match Endpoint::builder(iroh::endpoint::presets::N0).alpns(WireVersion::alpns()).bind().await {
        Ok(ep) => ep,
        Err(e) => {
            let msg = format!("Failed to bind iroh endpoint: {e}");
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
    };

    // Reconstruct the host's EndpointAddr using the node ID from the token
    // and relay URLs from our own endpoint (both sides use the same defaults).
    let addr = {
        let my_addr = endpoint.addr();
        let mut a = iroh::EndpointAddr::new(host_node_id);
        for url in my_addr.relay_urls() {
            a = a.with_relay_url(url.clone());
        }
        a
    };

    let connect = async {
        let connecting = endpoint
            .connect_with_opts(addr, COLLAB_ALPN, WireVersion::connect_options())
            .await
            .map_err(|e| e.to_string())?;
        connecting.await.map_err(|e| e.to_string())
    };
    let conn = match tokio::time::timeout(std::time::Duration::from_secs(15), connect).await {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            let msg = format!("Failed to connect to host: {e}");
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
        Err(_) => {
            let msg = "Connection to host timed out".to_string();
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
    };
    let Some(host_version) = WireVersion::of(&conn) else {
        let msg = "Host negotiated an unknown protocol".to_string();
        fail_session(&event_tx, &ui_state, msg);
        return;
    };

    let (mut send, mut recv) = match conn.open_bi().await {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("Failed to open stream to host: {e}");
            fail_session(&event_tx, &ui_state, msg);
            return;
        }
    };

    // Handshake: send Join.
    let join_msg = PeerMessage::Join {
        name: params.display_name.clone(),
        client_type: ClientType::Desktop { toolkit_version: params.toolkit_version.clone() },
    };
    if let Err(e) = write_peer_message(&mut send, &join_msg).await {
        let msg = format!("Failed to send Join: {e}");
        fail_session(&event_tx, &ui_state, msg);
        return;
    }

    // Wait for SessionInfo or Rejected.
    let first_msg =
        match tokio::time::timeout(std::time::Duration::from_secs(10), read_peer_message(&mut recv, MAX_MESSAGE_SIZE))
            .await
        {
            Ok(Ok(Some(msg))) => msg,
            Ok(Ok(None)) => {
                event_tx.send(SessionEvent::Error("Host closed connection".into()));
                return;
            }
            Ok(Err(e)) => {
                event_tx.send(SessionEvent::Error(format!("Read error: {e}")));
                return;
            }
            Err(_) => {
                event_tx.send(SessionEvent::Error("Handshake timed out".into()));
                return;
            }
        };

    let (my_user_id, my_name, my_color, host_user_id, host_name, host_color, frame_source_id, toolkit_version) =
        match &first_msg {
            PeerMessage::Rejected { reason } => {
                set_status(&ui_state, SessionStatus::Error(format!("Rejected: {reason}")));
                event_tx.send(SessionEvent::Rejected(reason.clone()));
                return;
            }
            PeerMessage::SessionInfo { toolkit_version, peers, assigned_identity, frame_source_id, open_replays } => {
                if let Err(e) = validate_peer_message(&first_msg) {
                    event_tx.send(SessionEvent::Error(format!("Invalid SessionInfo: {e}")));
                    return;
                }
                let open_replay_list: Vec<OpenReplay> = open_replays
                    .iter()
                    .map(|r| OpenReplay {
                        replay_id: r.replay_id,
                        replay_name: r.replay_name.clone(),
                        map_image_png: r.map_image_png.clone(),
                        game_version: r.game_version.clone(),
                        map_name: r.map_name.clone(),
                        display_name: r.display_name.clone(),
                    })
                    .collect();
                event_tx.send(SessionEvent::SessionInfoReceived { open_replays: open_replay_list });
                // The host is peer[0] (if present).
                let host_peer = peers.first();
                let host_uid = host_peer.map(|p| p.user_id).unwrap_or(0);
                let host_name = host_peer.map(|p| p.name.clone()).unwrap_or_else(|| "Host".into());
                let host_color = host_peer.map(|p| p.color).unwrap_or([200, 200, 200]);
                (
                    assigned_identity.user_id,
                    assigned_identity.name.clone(),
                    assigned_identity.color,
                    host_uid,
                    host_name,
                    host_color,
                    *frame_source_id,
                    toolkit_version.clone(),
                )
            }
            _ => {
                event_tx.send(SessionEvent::Error("Expected SessionInfo as first message".into()));
                return;
            }
        };

    // Initialize mesh state.
    let mesh = Arc::new(Mutex::new(MeshState {
        peers: HashMap::new(),
        my_user_id,
        my_name: my_name.clone(),
        my_color,
        my_role: PeerRole::Peer,
        host_user_id,
        frame_source_id,
        permissions: Permissions::default(),
    }));

    // The host connection is our first peer.
    let (host_msg_tx, _host_msg_rx) = tokio::sync::mpsc::channel::<Arc<Vec<u8>>>(64);
    // We write directly to `send` for the host, so host_msg_tx is unused for sending.
    // But we register it in the mesh for broadcast_to_mesh to work.
    {
        let mut m = mesh.lock();
        m.peers.insert(
            host_user_id,
            MeshPeer {
                user_id: host_user_id,
                name: host_name.clone(),
                color: host_color,
                role: PeerRole::Host,
                msg_tx: host_msg_tx,
                version: host_version,
                asset_request_count: 0,
                awaiting_assets: false,
            },
        );
    }

    // Update UI state.
    {
        let mut s = ui_state.lock();
        s.my_user_id = my_user_id;
        s.host_user_id = host_user_id;
        s.frame_source_id = frame_source_id;
        s.role = PeerRole::Peer;
        s.status = SessionStatus::Active;
        // Add host to connected users so they appear in the user list.
        // Host is always a desktop client.
        s.connected_users.push(ConnectedUser {
            id: host_user_id,
            name: host_name,
            color: host_color,
            role: PeerRole::Host,
            client_type: ClientType::Desktop { toolkit_version: toolkit_version.clone() },
        });
        s.cursors.push(UserCursor::new(my_user_id, my_name.clone(), my_color));
    }
    event_tx.send(SessionEvent::Started);
    info!("Joined collab session as peer {my_user_id}");

    // Frame compression task for when we become frame source (co-host).
    let (frame_bytes_tx, _) = tokio::sync::broadcast::channel::<Arc<Vec<u8>>>(4);
    let frame_bytes_tx_clone = frame_bytes_tx.clone();
    let _frame_task = tokio::task::spawn_blocking(move || {
        while let Ok(frame) = frame_broadcast_rx.recv() {
            if let Some(framed) = serialize_frame(&frame) {
                let _ = frame_bytes_tx_clone.send(Arc::new(framed));
            }
        }
    });

    // Spawn a dedicated reader task so that read_peer_message is never
    // cancelled mid-read by a tokio::select! branch (cancelling a read_exact
    // that has partially consumed QUIC stream data corrupts the framing).
    let (client_read_tx, mut client_read_rx) = tokio::sync::mpsc::channel::<Result<PeerMessage, String>>(16);
    tokio::spawn(async move {
        loop {
            match read_peer_message(&mut recv, MAX_MESSAGE_SIZE).await {
                Ok(Some(msg)) => {
                    if client_read_tx.send(Ok(msg)).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let _ = client_read_tx.send(Err(e.to_string())).await;
                    break;
                }
            }
        }
    });

    // Heartbeat state.
    let mut last_received = tokio::time::Instant::now();
    let mut heartbeat_interval = tokio::time::interval(std::time::Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
    heartbeat_interval.tick().await; // consume immediate first tick

    // Main loop.
    let session_info_received = true;
    loop {
        tokio::select! {
            // Receive messages from host (via dedicated reader task).
            msg_result = client_read_rx.recv() => {
                match msg_result {
                    Some(Ok(msg)) => {
                        if matches!(&msg, PeerMessage::Heartbeat) {
                            last_received = tokio::time::Instant::now();
                            continue;
                        }
                        if matches!(&msg, PeerMessage::SessionInfo { .. }) && session_info_received {
                            warn!("Ignoring duplicate SessionInfo from host");
                            continue;
                        }
                        if let Err(e) = validate_peer_message(&msg) {
                            warn!("Invalid message from host: {e}");
                            continue;
                        }
                        last_received = tokio::time::Instant::now();
                        handle_incoming_message(
                            host_user_id,
                            msg,
                            &mesh,
                            &ui_state,
                            &event_tx,
                        );
                    }
                    Some(Err(e)) => {
                        warn!("Read error from host: {e}");
                        break;
                    }
                    None => {
                        info!("Host closed connection");
                        break;
                    }
                }
            }

            // Heartbeat: send keepalive and check for timeout.
            _ = heartbeat_interval.tick() => {
                if last_received.elapsed() > std::time::Duration::from_secs(HEARTBEAT_TIMEOUT_SECS) {
                    warn!("Host heartbeat timeout");
                    event_tx.send(SessionEvent::Error(
                        format!("Connection to host lost (no response for {HEARTBEAT_TIMEOUT_SECS}s)")
                    ));
                    break;
                }
                if write_peer_message(&mut send, &PeerMessage::Heartbeat).await.is_err() {
                    break;
                }
            }

            // Forward UI events to host.
            _ = tokio::task::yield_now() => {
                // Check for stop.
                if let Ok(cmd) = command_rx.try_recv() {
                    match cmd {
                        SessionCommand::Stop => break,
                        SessionCommand::SetPermissions(p) => {
                            let msg = PeerMessage::Permissions {
                                annotations_locked: p.annotations_locked,
                                settings_locked: p.settings_locked,
                            };
                            let _ = write_peer_message(&mut send, &msg).await;
                            mesh.lock().permissions = p.clone();
                            { let mut s = ui_state.lock();
                                s.permissions = p;
                            }
                        }
                        SessionCommand::ResetClientOverrides => {
                            // Co-host could send render options — but we don't
                            // track initial options on the join side.
                        }
                        SessionCommand::SyncAnnotations { board_id, annotations, owners, ids } => {
                            {
                                let mut s = ui_state.lock();
                                if let Some(bid) = board_id {
                                    let board = s.tactics_boards.entry(bid).or_default();
                                    board.annotation_sync = crate::AnnotationSyncState {
                                        annotations: annotations.clone(),
                                        owners: owners.clone(),
                                        ids: ids.clone(),
                                    };
                                    board.annotation_sync_version += 1;
                                    s.tactics_boards_version += 1;
                                } else {
                                    s.current_annotation_sync = Some(crate::AnnotationSyncState {
                                        annotations: annotations.clone(),
                                        owners: owners.clone(),
                                        ids: ids.clone(),
                                    });
                                    s.annotation_sync_version += 1;
                                }
                            }
                            let msg = PeerMessage::AnnotationSync { board_id, annotations, owners, ids };
                            let _ = write_peer_message(&mut send, &msg).await;
                        }
                        SessionCommand::OpenWindowForEveryone { window_id } => {
                            let _ = write_peer_message(&mut send, &PeerMessage::OpenWindowForEveryone { window_id }).await;
                            ui_state.lock().force_open_window_ids.insert(window_id);
                        }
                        SessionCommand::PromoteToCoHost { .. } => {
                            // Only the host can promote — ignore.
                        }
                        SessionCommand::BecomeFrameSource => {
                            // The host takes the change up from a co-host and drops it from a
                            // peer, so only a co-host holds itself as the source, as the host does.
                            let (uid, taken) = {
                                let mut m = mesh.lock();
                                let taken = !m.my_role.is_peer();
                                if taken {
                                    m.frame_source_id = m.my_user_id;
                                }
                                (m.my_user_id, taken)
                            };
                            if taken {
                                ui_state.lock().frame_source_id = uid;
                            }
                            let msg = PeerMessage::FrameSourceChanged { source_user_id: uid };
                            let _ = write_peer_message(&mut send, &msg).await;
                        }
                        SessionCommand::ReplayOpened { .. } | SessionCommand::ReplayClosed { .. } => {
                            // Only the host sends replay lifecycle messages — ignore on join side.
                        }
                        SessionCommand::SyncCapPoints { board_id, cap_points } => {
                            {
                                let mut s = ui_state.lock();
                                let board = s.tactics_boards.entry(board_id).or_default();
                                board.cap_point_sync = crate::CapPointSyncState {
                                    cap_points: cap_points.clone(),
                                };
                                board.cap_point_sync_version += 1;
                                s.tactics_boards_version += 1;
                            }
                            let msg = PeerMessage::CapPointSync { board_id, cap_points };
                            let _ = write_peer_message(&mut send, &msg).await;
                        }
                    }
                    // Nothing arrives from the host to say what this end changed itself.
                    ui_state.lock().wake();
                }

                // Drain local UI events.
                while let Ok(evt) = local_rx.try_recv() {
                    match evt {
                        LocalEvent::CursorPosition(at) => {
                            let msg = move_own_cursor(&ui_state, my_user_id, at);
                            if let Some(msg) = msg.for_version(host_version) {
                                let _ = write_peer_message(&mut send, &msg).await;
                            }
                        }
                        LocalEvent::Annotation(evt) => {
                            let msg = match &evt {
                                LocalAnnotationEvent::Set { board_id, id, annotation, owner } => {
                                    let mut s = ui_state.lock();
                                    let sync = if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            &mut board.annotation_sync
                                        } else { continue; }
                                    } else {
                                        s.current_annotation_sync.get_or_insert_with(Default::default)
                                    };
                                    if let Some(pos) = sync.ids.iter().position(|&eid| eid == *id) {
                                        sync.annotations[pos] = annotation.clone();
                                        sync.owners[pos] = *owner;
                                    } else {
                                        sync.annotations.push(annotation.clone());
                                        sync.owners.push(*owner);
                                        sync.ids.push(*id);
                                    }
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) { board.annotation_sync_version += 1; }
                                        s.tactics_boards_version += 1;
                                    } else { s.annotation_sync_version += 1; }
                                    PeerMessage::SetAnnotation { board_id: *board_id, id: *id, annotation: annotation.clone(), owner: *owner }
                                }
                                LocalAnnotationEvent::Remove { board_id, id } => {
                                    let mut s = ui_state.lock();
                                    let sync = if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            &mut board.annotation_sync
                                        } else { continue; }
                                    } else if let Some(ref mut sync) = s.current_annotation_sync { sync } else { continue; };
                                    if let Some(pos) = sync.ids.iter().position(|&eid| eid == *id) {
                                        sync.annotations.remove(pos);
                                        sync.owners.remove(pos);
                                        sync.ids.remove(pos);
                                    }
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) { board.annotation_sync_version += 1; }
                                        s.tactics_boards_version += 1;
                                    } else { s.annotation_sync_version += 1; }
                                    PeerMessage::RemoveAnnotation { board_id: *board_id, id: *id }
                                }
                                LocalAnnotationEvent::Clear { board_id } => {
                                    let mut s = ui_state.lock();
                                    if let Some(bid) = board_id {
                                        if let Some(board) = s.tactics_boards.get_mut(bid) {
                                            board.annotation_sync = Default::default();
                                            board.annotation_sync_version += 1;
                                        }
                                        s.tactics_boards_version += 1;
                                    } else if let Some(sync) = s.current_annotation_sync.as_mut() {
                                        sync.annotations.clear();
                                        sync.owners.clear();
                                        sync.ids.clear();
                                        s.annotation_sync_version += 1;
                                    }
                                    PeerMessage::ClearAnnotations { board_id: *board_id }
                                }
                            };
                            let _ = write_peer_message(&mut send, &msg).await;
                        }
                        LocalEvent::DisplayToggle(field, value) => {
                            let _ = write_peer_message(&mut send, &PeerMessage::ToggleDisplayOption { field, value }).await;
                        }
                        LocalEvent::RangeOverrides(overrides) => {
                            let _ = write_peer_message(&mut send, &PeerMessage::ShipRangeOverrides { overrides }).await;
                        }
                        LocalEvent::TrailOverrides(hidden) => {
                            let _ = write_peer_message(&mut send, &PeerMessage::ShipTrailOverrides { hidden }).await;
                        }
                        LocalEvent::Ping(pos) => {
                            let my_color = mesh.lock().my_color;
                            let _ = write_peer_message(&mut send, &PeerMessage::Ping { user_id: my_user_id, pos, color: my_color }).await;
                        }
                        LocalEvent::CapPoint { board_id, event: evt } => {
                            let msg = match &evt {
                                LocalCapPointEvent::Set(cp) => {
                                    let mut s = ui_state.lock();
                                    if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                                        let sync = &mut board.cap_point_sync;
                                        if let Some(pos) = sync.cap_points.iter().position(|c| c.id == cp.id) {
                                            sync.cap_points[pos] = cp.clone();
                                        } else {
                                            sync.cap_points.push(cp.clone());
                                        }
                                        board.cap_point_sync_version += 1;
                                        s.tactics_boards_version += 1;
                                    }
                                    PeerMessage::SetCapPoint { board_id, cap_point: cp.clone() }
                                }
                                LocalCapPointEvent::Remove { id } => {
                                    let mut s = ui_state.lock();
                                    if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                                        board.cap_point_sync.cap_points.retain(|c| c.id != *id);
                                        board.cap_point_sync_version += 1;
                                        s.tactics_boards_version += 1;
                                    }
                                    PeerMessage::RemoveCapPoint { board_id, id: *id }
                                }
                            };
                            let _ = write_peer_message(&mut send, &msg).await;
                        }
                        LocalEvent::TacticsMapOpened { board_id, owner_user_id, map_name, display_name, map_id, map_image_png, map_info } => {
                            {
                                let mut s = ui_state.lock();
                                let owner = if owner_user_id == 0 { s.my_user_id } else { owner_user_id };
                                let board = s.tactics_boards.entry(board_id).or_default();
                                board.owner_user_id = owner;
                                board.tactics_map = crate::TacticsMapInfo {
                                    map_name: map_name.clone(),
                                    display_name: display_name.clone(),
                                    map_id,
                                    map_image_png: map_image_png.clone(),
                                    map_info: map_info.clone(),
                                };
                                s.tactics_boards_version += 1;
                                s.wake();
                            }
                            let owner = ui_state.lock().my_user_id;
                            let _ = write_peer_message(&mut send, &PeerMessage::TacticsMapOpened { board_id, owner_user_id: owner, map_name, display_name, map_id, map_image_png, map_info }).await;
                        }
                        LocalEvent::TacticsMapClosed { board_id } => {
                            {
                                let mut s = ui_state.lock();
                                s.tactics_boards.remove(&board_id);
                                s.tactics_boards_version += 1;
                                s.wake();
                            }
                            let _ = write_peer_message(&mut send, &PeerMessage::TacticsMapClosed { board_id }).await;
                        }
                        LocalEvent::SelfSilhouette { data, width, height } => {
                            let _ = write_peer_message(&mut send, &PeerMessage::SelfSilhouette { data, width, height }).await;
                        }
                        LocalEvent::PlacedShipRanges { replay_id, ranges } => {
                            let msg = PeerMessage::PlacedShipRanges { replay_id, ranges };
                            if let Some(msg) = msg.for_version(host_version) {
                                let _ = write_peer_message(&mut send, &msg).await;
                            }
                        }
                    }
                }

                // If we're the frame source, broadcast compressed frames.
                if let Ok(data) = frame_bytes_tx.subscribe().try_recv() {
                    let _ = send.write_all(&data).await;
                }

                tokio::time::sleep(std::time::Duration::from_millis(16)).await;
            }
        }
    }

    // Cleanup.
    event_tx.send(SessionEvent::Ended);
    ui_state.lock().clear_session_data();
    info!("Left collab session");
}
/// Repaint all replay viewports registered in the session state.
/// Used for replay-scoped state changes (annotations with board_id=None,
/// render options, range/trail overrides).
fn repaint_replay_viewports(s: &SessionState) {
    for replay in &s.open_replays {
        s.repaint_viewport(replay.replay_id);
    }
}

/// Process an incoming peer message with client-side permission enforcement.
///
/// Called by both host_main (for messages from connected peers) and join_main
/// (for messages from the host). The sender's role is looked up in the mesh state.
fn handle_incoming_message(
    sender_id: u64,
    msg: PeerMessage,
    mesh: &Arc<Mutex<MeshState>>,
    ui_state: &Arc<Mutex<SessionState>>,
    event_tx: &crate::EventSender,
) {
    let m = mesh.lock();
    let sender_is_authority = m.is_authority(sender_id);
    let sender_is_host = sender_id == m.host_user_id;
    let permissions = m.permissions.clone();
    let frame_source_id = m.frame_source_id;
    drop(m);

    match msg {
        // ── Always accept ───────────────────────────────────────────────
        PeerMessage::CursorPosition { .. } | PeerMessage::ScopedCursorPosition { .. } => {
            let Some(update) = msg.cursor_update() else { return };
            // Only the host may speak for another user's cursor: it relays every peer's under that
            // peer's id. Anyone else's message is taken as their own, so they cannot move another
            // user's cursor.
            let user_id = if sender_is_host { update.user_id } else { sender_id };
            let update = CursorUpdate { user_id, ..update };
            {
                let mut s = ui_state.lock();
                let known = s.cursors.iter().position(|c| c.user_id == user_id);
                let index = match known {
                    Some(index) => index,
                    None => {
                        // Unknown peer cursor: it may have been announced via UserJoined.
                        let joined =
                            s.connected_users.iter().find(|u| u.id == user_id).map(|u| (u.name.clone(), u.color));
                        let identity =
                            joined.or_else(|| mesh.lock().peers.get(&user_id).map(|p| (p.name.clone(), p.color)));
                        let (name, color) = identity.unwrap_or_else(|| (format!("Peer {user_id}"), [200, 200, 200]));
                        s.cursors.push(UserCursor::new(user_id, name, color));
                        s.cursors.len() - 1
                    }
                };
                let cursor = &mut s.cursors[index];
                cursor.pos = update.pos;
                cursor.scope = update.scope;
                cursor.last_update = Instant::now();
            }
            // Repaint all viewports that render cursors.
            {
                let s = ui_state.lock();
                repaint_replay_viewports(&s);
                for &bid in s.tactics_boards.keys() {
                    s.repaint_viewport(bid);
                }
            }
            // Host relays cursor updates to other peers with the real sender_id, in the form they
            // arrived in so an unscoped pointer is not given a window.
            relay_if_host(sender_id, &update.to_message(), mesh);
        }

        PeerMessage::MeshHello { user_id, name, color } => {
            debug!("MeshHello from {user_id} ({name})");
            // Register peer if not already known.
            let _already_known = {
                let m = mesh.lock();
                m.peers.contains_key(&user_id)
            };
            // MeshHello is mostly informational in the host-mediated model.
            let _ = (user_id, name, color);
        }

        // ── Annotation gated ────────────────────────────────────────────
        PeerMessage::SetAnnotation { board_id, id, ref annotation, owner } => {
            if permissions.annotations_locked && !sender_is_authority {
                debug!("Dropping SetAnnotation from {sender_id} (locked)");
                return;
            }
            if let Err(e) = validate_annotation(annotation) {
                warn!("Invalid annotation from {sender_id}: {e}");
                return;
            }
            {
                let mut s = ui_state.lock();
                let sync = if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        &mut board.annotation_sync
                    } else {
                        return;
                    }
                } else {
                    s.current_annotation_sync.get_or_insert_with(Default::default)
                };
                if let Some(pos) = sync.ids.iter().position(|&eid| eid == id) {
                    sync.annotations[pos] = annotation.clone();
                    sync.owners[pos] = owner;
                } else {
                    sync.annotations.push(annotation.clone());
                    sync.owners.push(owner);
                    sync.ids.push(id);
                }
                if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        board.annotation_sync_version += 1;
                    }
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(bid);
                } else {
                    s.annotation_sync_version += 1;
                    repaint_replay_viewports(&s);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::RemoveAnnotation { board_id, id } => {
            if permissions.annotations_locked && !sender_is_authority {
                debug!("Dropping RemoveAnnotation from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                let sync = if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        &mut board.annotation_sync
                    } else {
                        return;
                    }
                } else if let Some(ref mut sync) = s.current_annotation_sync {
                    sync
                } else {
                    return;
                };
                if let Some(pos) = sync.ids.iter().position(|&eid| eid == id) {
                    sync.annotations.remove(pos);
                    sync.owners.remove(pos);
                    sync.ids.remove(pos);
                }
                if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        board.annotation_sync_version += 1;
                    }
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(bid);
                } else {
                    s.annotation_sync_version += 1;
                    repaint_replay_viewports(&s);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::ClearAnnotations { board_id } => {
            if permissions.annotations_locked && !sender_is_authority {
                debug!("Dropping ClearAnnotations from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        board.annotation_sync = Default::default();
                        board.annotation_sync_version += 1;
                    }
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(bid);
                } else if let Some(sync) = s.current_annotation_sync.as_mut() {
                    sync.annotations.clear();
                    sync.owners.clear();
                    sync.ids.clear();
                    s.annotation_sync_version += 1;
                    repaint_replay_viewports(&s);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        // ── Settings gated ──────────────────────────────────────────────
        PeerMessage::ToggleDisplayOption { field, value } => {
            if permissions.settings_locked && !sender_is_authority {
                debug!("Dropping ToggleDisplayOption from {sender_id} (locked)");
                return;
            }
            // Apply the toggle to session render options so the renderer picks it up.
            {
                let mut s = ui_state.lock();
                let opts = s.current_render_options.get_or_insert_with(Default::default);
                opts.set_field(field, value);
                s.render_options_version += 1;
                repaint_replay_viewports(&s);
            }
            relay_if_host(sender_id, &PeerMessage::ToggleDisplayOption { field, value }, mesh);
        }

        PeerMessage::ShipRangeOverrides { ref overrides } => {
            if permissions.settings_locked && !sender_is_authority {
                debug!("Dropping ShipRangeOverrides from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                s.current_range_overrides = Some(overrides.clone());
                s.range_override_version += 1;
                repaint_replay_viewports(&s);
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::ShipTrailOverrides { ref hidden } => {
            if permissions.settings_locked && !sender_is_authority {
                debug!("Dropping ShipTrailOverrides from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                s.current_trail_hidden = Some(hidden.clone());
                s.trail_override_version += 1;
                repaint_replay_viewports(&s);
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::Ping { pos, color, .. } => {
            {
                let mut s = ui_state.lock();
                s.pings.push(crate::PeerPing { user_id: sender_id, color, pos, time: Instant::now() });
                repaint_replay_viewports(&s);
            }
            // Relay with the real sender_id and their color.
            relay_if_host(sender_id, &PeerMessage::Ping { user_id: sender_id, pos, color }, mesh);
        }

        // ── Authority-only ──────────────────────────────────────────────
        PeerMessage::Permissions { annotations_locked, settings_locked } => {
            if !sender_is_authority {
                debug!("Dropping Permissions from non-authority {sender_id}");
                return;
            }
            mesh.lock().permissions = Permissions { annotations_locked, settings_locked };
            {
                let mut s = ui_state.lock();
                s.permissions.annotations_locked = annotations_locked;
                s.permissions.settings_locked = settings_locked;
            }
            relay_if_host(sender_id, &PeerMessage::Permissions { annotations_locked, settings_locked }, mesh);
        }

        PeerMessage::RenderOptions(ref opts) => {
            if !sender_is_authority {
                debug!("Dropping RenderOptions from non-authority {sender_id}");
                return;
            }
            {
                let mut s = ui_state.lock();
                s.render_options_version += 1;
                s.current_render_options = Some(opts.clone());
                repaint_replay_viewports(&s);
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::AnnotationSync { board_id, ref annotations, ref owners, ref ids } => {
            if !sender_is_authority {
                debug!("Dropping AnnotationSync from non-authority {sender_id}");
                return;
            }
            {
                let mut s = ui_state.lock();
                if let Some(bid) = board_id {
                    if let Some(board) = s.tactics_boards.get_mut(&bid) {
                        board.annotation_sync = crate::AnnotationSyncState {
                            annotations: annotations.clone(),
                            owners: owners.clone(),
                            ids: ids.clone(),
                        };
                        board.annotation_sync_version += 1;
                    }
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(bid);
                } else {
                    s.annotation_sync_version += 1;
                    s.current_annotation_sync = Some(crate::AnnotationSyncState {
                        annotations: annotations.clone(),
                        owners: owners.clone(),
                        ids: ids.clone(),
                    });
                    repaint_replay_viewports(&s);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::PlaybackState { .. } => {
            if !sender_is_authority {
                debug!("Dropping PlaybackState from non-authority {sender_id}");
                return;
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        // ── Host-only roster management ─────────────────────────────────
        PeerMessage::UserJoined { user_id, name, color } => {
            if !sender_is_host {
                debug!("Dropping UserJoined from non-host {sender_id}");
                return;
            }
            // UserJoined doesn't carry client_type — default to Desktop with unknown version.
            let user = ConnectedUser {
                id: user_id,
                name: name.clone(),
                color,
                role: PeerRole::Peer,
                client_type: ClientType::Desktop { toolkit_version: String::new() },
            };
            {
                let mut s = ui_state.lock();
                s.connected_users.push(user.clone());
            }
            event_tx.send(SessionEvent::UserJoined(user));
        }

        PeerMessage::UserLeft { user_id } => {
            if !sender_is_host {
                debug!("Dropping UserLeft from non-host {sender_id}");
                return;
            }
            let left_name = {
                let mut s = ui_state.lock();
                let name =
                    s.connected_users.iter().find(|u| u.id == user_id).map(|u| u.name.clone()).unwrap_or_default();
                s.connected_users.retain(|u| u.id != user_id);
                s.cursors.retain(|c| c.user_id != user_id);
                name
            };
            mesh.lock().peers.remove(&user_id);
            event_tx.send(SessionEvent::UserLeft { user_id, name: left_name, timed_out: false });
        }

        // ── Co-host promotion (host only) ───────────────────────────────
        PeerMessage::PromoteToCoHost { user_id } => {
            if !sender_is_host {
                debug!("Dropping PromoteToCoHost from non-host {sender_id}");
                return;
            }
            let mut m = mesh.lock();
            let is_me = user_id == m.my_user_id;
            if let Some(peer) = m.peers.get_mut(&user_id) {
                peer.role = PeerRole::CoHost;
            }
            if is_me {
                m.my_role = PeerRole::CoHost;
            }
            drop(m);
            {
                let mut s = ui_state.lock();
                if is_me {
                    s.role = PeerRole::CoHost;
                }
                if let Some(u) = s.connected_users.iter_mut().find(|u| u.id == user_id) {
                    u.role = PeerRole::CoHost;
                }
            }
            event_tx.send(SessionEvent::PeerPromoted { user_id });
        }

        // ── Frame sourcing ──────────────────────────────────────────────
        PeerMessage::FrameSourceChanged { source_user_id } => {
            if !sender_is_authority {
                debug!("Dropping FrameSourceChanged from non-authority {sender_id}");
                return;
            }
            mesh.lock().frame_source_id = source_user_id;
            {
                let mut s = ui_state.lock();
                s.frame_source_id = source_user_id;
            }
            event_tx.send(SessionEvent::FrameSourceChanged { source_user_id });
            relay_if_host(sender_id, &PeerMessage::FrameSourceChanged { source_user_id }, mesh);
        }

        PeerMessage::Frame { replay_id, clock, frame_index, total_frames, game_duration, commands } => {
            if sender_id != frame_source_id {
                debug!("Dropping Frame from {sender_id} (frame source is {frame_source_id})");
                return;
            }
            if let Err(e) = validate_frame_commands_count(commands.len()) {
                warn!("{e}");
                return;
            }
            let frame = PlaybackFrame {
                replay_id,
                commands: commands.clone(),
                clock: wows_replays::types::GameClock(clock),
                frame_index: frame_index as usize,
                total_frames: total_frames as usize,
                game_duration,
            };
            trace!("Received frame: replay_id={replay_id} frame={frame_index}/{total_frames} clock={clock:.1}");
            ui_state.lock().push_frame(replay_id, frame);
            // Host relays frames to other peers.
            relay_if_host(
                sender_id,
                &PeerMessage::Frame { replay_id, clock, frame_index, total_frames, game_duration, commands },
                mesh,
            );
        }

        PeerMessage::SelfSilhouette { data, width, height } => {
            if sender_id != frame_source_id {
                debug!("Dropping SelfSilhouette from {sender_id} (frame source is {frame_source_id})");
                return;
            }
            // Desktop client doesn't need this (it has local silhouette data).
            // Relay to other peers so web clients can receive it.
            relay_if_host(sender_id, &PeerMessage::SelfSilhouette { data, width, height }, mesh);
        }

        PeerMessage::PlacedShipRanges { replay_id, ref ranges } => {
            // A client hears everything through the host, which passes on only the frame
            // source's ranges, and sends its own catch-up from what it holds.
            if sender_id != frame_source_id && !sender_is_host {
                debug!("Dropping PlacedShipRanges from {sender_id} (frame source is {frame_source_id})");
                return;
            }
            {
                let mut s = ui_state.lock();
                s.placed_ship_ranges.insert(replay_id, ranges.clone());
                s.placed_ship_ranges_version += 1;
                s.repaint_viewport(replay_id);
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        // ── Replay lifecycle (host -> all peers) ────────────────────────
        PeerMessage::ReplayOpened { replay_id, replay_name, map_image_png, game_version, map_name, display_name } => {
            if !sender_is_host {
                debug!("Dropping ReplayOpened from non-host {sender_id}");
                return;
            }
            {
                let mut s = ui_state.lock();
                if !s.open_replays.iter().any(|r| r.replay_id == replay_id) {
                    s.open_replays.push(OpenReplay {
                        replay_id,
                        replay_name: replay_name.clone(),
                        map_image_png: map_image_png.clone(),
                        game_version: game_version.clone(),
                        map_name: map_name.clone(),
                        display_name: display_name.clone(),
                    });
                }
            }
            event_tx.send(SessionEvent::ReplayOpened {
                replay_id,
                replay_name,
                map_image_png,
                game_version,
                map_name,
                display_name,
            });
        }

        PeerMessage::ReplayClosed { replay_id } => {
            if !sender_is_host {
                debug!("Dropping ReplayClosed from non-host {sender_id}");
                return;
            }
            {
                let mut s = ui_state.lock();
                s.open_replays.retain(|r| r.replay_id != replay_id);
                s.current_annotation_sync = None;
                s.annotation_sync_version += 1;
                s.placed_ship_ranges.remove(&replay_id);
            }
            event_tx.send(SessionEvent::ReplayClosed { replay_id });
        }

        // ── Tactics board messages ────────────────────────────────────
        PeerMessage::TacticsMapOpened {
            board_id,
            owner_user_id,
            map_name,
            display_name,
            map_id,
            map_image_png,
            map_info,
        } => {
            {
                let mut s = ui_state.lock();
                if !s.tactics_boards.contains_key(&board_id) && s.tactics_boards.len() >= protocol::MAX_TACTICS_BOARDS {
                    debug!("Dropping TacticsMapOpened from {sender_id}: max boards reached");
                    return;
                }
                let board = s.tactics_boards.entry(board_id).or_default();
                board.owner_user_id = owner_user_id;
                board.tactics_map = crate::TacticsMapInfo {
                    map_name: map_name.clone(),
                    display_name: display_name.clone(),
                    map_id,
                    map_image_png: map_image_png.clone(),
                    map_info: map_info.clone(),
                };
                s.tactics_boards_version += 1;
                s.repaint_viewport(board_id);
            }
            relay_if_host(
                sender_id,
                &PeerMessage::TacticsMapOpened {
                    board_id,
                    owner_user_id,
                    map_name,
                    display_name,
                    map_id,
                    map_image_png,
                    map_info,
                },
                mesh,
            );
        }

        PeerMessage::TacticsMapClosed { board_id } => {
            {
                let mut s = ui_state.lock();
                s.tactics_boards.remove(&board_id);
                s.tactics_boards_version += 1;
                s.repaint_viewport(board_id);
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::SetCapPoint { board_id, ref cap_point } => {
            debug!(
                "Received SetCapPoint from {sender_id}: board={board_id} id={} radius={}",
                cap_point.id, cap_point.radius
            );
            if permissions.annotations_locked && !sender_is_authority {
                debug!("Dropping SetCapPoint from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                    let sync = &mut board.cap_point_sync;
                    if let Some(pos) = sync.cap_points.iter().position(|c| c.id == cap_point.id) {
                        sync.cap_points[pos] = cap_point.clone();
                    } else {
                        sync.cap_points.push(cap_point.clone());
                    }
                    board.cap_point_sync_version += 1;
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(board_id);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::RemoveCapPoint { board_id, id } => {
            debug!("Received RemoveCapPoint from {sender_id}: board={board_id} id={id}");
            if permissions.annotations_locked && !sender_is_authority {
                debug!("Dropping RemoveCapPoint from {sender_id} (locked)");
                return;
            }
            {
                let mut s = ui_state.lock();
                if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                    board.cap_point_sync.cap_points.retain(|c| c.id != id);
                    board.cap_point_sync_version += 1;
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(board_id);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::CapPointSync { board_id, ref cap_points } => {
            debug!(
                "Received CapPointSync from {sender_id}: board={board_id} {} caps, authority={sender_is_authority}",
                cap_points.len()
            );
            if !sender_is_authority {
                debug!("Dropping CapPointSync from non-authority {sender_id}");
                return;
            }
            {
                let mut s = ui_state.lock();
                if let Some(board) = s.tactics_boards.get_mut(&board_id) {
                    board.cap_point_sync = crate::CapPointSyncState { cap_points: cap_points.clone() };
                    board.cap_point_sync_version += 1;
                    s.tactics_boards_version += 1;
                    s.repaint_viewport(board_id);
                }
            }
            relay_if_host(sender_id, &msg, mesh);
        }

        PeerMessage::OpenWindowForEveryone { window_id } => {
            if !sender_is_authority {
                debug!("Dropping OpenWindowForEveryone from non-authority {sender_id}");
                return;
            }
            ui_state.lock().force_open_window_ids.insert(window_id);
            relay_if_host(sender_id, &msg, mesh);
        }

        // ── Asset bundle (sent by host to web clients, ignored by desktop) ──
        PeerMessage::AssetBundle { .. } => {
            debug!("Ignoring AssetBundle from {sender_id} (desktop client)");
        }

        // ── Asset request (handled in host_main loop, should not reach here) ──
        PeerMessage::RequestAssets => {
            debug!("Ignoring RequestAssets from {sender_id} in handle_incoming_message");
        }

        // ── Handshake messages (not expected post-handshake) ────────────
        PeerMessage::Join { .. }
        | PeerMessage::SessionInfo { .. }
        | PeerMessage::Rejected { .. }
        | PeerMessage::PeerAnnounce { .. } => {
            debug!("Ignoring handshake message from {sender_id} post-handshake");
        }

        // ── Heartbeat (handled at connection level, should not reach here) ──
        PeerMessage::Heartbeat => {
            error!("Heartbeat reached handle_incoming_message from {sender_id} — should be intercepted earlier");
        }
    }

    // Wake whatever is drawing so it picks the session events up.
    ui_state.lock().wake();
}

/// A message framed for each protocol revision, sharing the bytes where they agree. `None` for
/// a revision that has no form of the message, which is not sent to its peers.
struct VersionedFrame {
    current: Arc<Vec<u8>>,
    scoped: Option<Arc<Vec<u8>>>,
    unscoped: Option<Arc<Vec<u8>>>,
}

impl VersionedFrame {
    fn new(msg: &PeerMessage) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let current = Arc::new(frame_peer_message(msg)?);
        let framed_for =
            |version: WireVersion| -> Result<Option<Arc<Vec<u8>>>, Box<dyn std::error::Error + Send + Sync>> {
                Ok(match msg.for_version(version) {
                    None => None,
                    Some(std::borrow::Cow::Borrowed(_)) => Some(Arc::clone(&current)),
                    Some(std::borrow::Cow::Owned(rewritten)) => Some(Arc::new(frame_peer_message(&rewritten)?)),
                })
            };
        let scoped = framed_for(WireVersion::Scoped)?;
        let unscoped = framed_for(WireVersion::Unscoped)?;

        Ok(Self { current, scoped, unscoped })
    }

    fn for_peer(&self, peer: &MeshPeer) -> Option<Arc<Vec<u8>>> {
        match peer.version {
            WireVersion::PlacedRanges => Some(Arc::clone(&self.current)),
            WireVersion::Scoped => self.scoped.clone(),
            WireVersion::Unscoped => self.unscoped.clone(),
        }
    }
}

/// Broadcast a peer message to all connected peers in the mesh.
fn broadcast_to_mesh(mesh: &Arc<Mutex<MeshState>>, msg: &PeerMessage) {
    let framed = match VersionedFrame::new(msg) {
        Ok(f) => f,
        Err(e) => {
            warn!("Failed to serialize broadcast: {e}");
            return;
        }
    };
    let m = mesh.lock();
    for peer in m.peers.values() {
        if let Some(bytes) = framed.for_peer(peer) {
            let _ = peer.msg_tx.try_send(bytes);
        }
    }
}

/// If we are the host, relay a message to all peers except the sender.
/// In the current host-mediated model, the host must relay messages between
/// peers since they don't have direct connections.
fn relay_if_host(sender_id: u64, msg: &PeerMessage, mesh: &Arc<Mutex<MeshState>>) {
    let m = mesh.lock();
    if !m.my_role.is_host() {
        return;
    }
    let framed = match VersionedFrame::new(msg) {
        Ok(f) => f,
        Err(e) => {
            warn!("Failed to serialize relay: {e}");
            return;
        }
    };
    for peer in m.peers.values() {
        if peer.user_id != sender_id
            && let Some(bytes) = framed.for_peer(peer)
        {
            let _ = peer.msg_tx.try_send(bytes);
        }
    }
}

/// Puts this end's own pointer at `at`, and returns the message that tells the peers.
fn move_own_cursor(ui_state: &Mutex<SessionState>, my_user_id: u64, at: Option<CursorAt>) -> PeerMessage {
    {
        let mut s = ui_state.lock();
        if let Some(c) = s.cursors.iter_mut().find(|c| c.user_id == my_user_id) {
            c.pos = at.map(|at| at.pos);
            c.scope = at.map(|at| at.scope);
            c.last_update = Instant::now();
        }
    }

    PeerMessage::ScopedCursorPosition { user_id: my_user_id, at }
}

/// Serialize a frame broadcast into wire-ready bytes.
fn serialize_frame(frame: &FrameBroadcast) -> Option<Vec<u8>> {
    let msg = PeerMessage::Frame {
        replay_id: frame.replay_id,
        clock: frame.clock,
        frame_index: frame.frame_index,
        total_frames: frame.total_frames,
        game_duration: frame.game_duration,
        commands: frame.commands.clone(),
    };
    frame_peer_message(&msg).ok()
}

fn set_status(state: &Arc<Mutex<SessionState>>, status: SessionStatus) {
    state.lock().status = status;
}

/// Ends the session over `reason`. The status goes first: the event is what wakes the UI, which
/// would otherwise not hear of a status set after it.
fn fail_session(event_tx: &crate::EventSender, ui_state: &Arc<Mutex<SessionState>>, reason: String) {
    set_status(ui_state, SessionStatus::Error(reason.clone()));
    event_tx.send(SessionEvent::Error(reason));
}

/// Ends the session with an error when the peer task panics, which would
/// otherwise end it without the event that tells the front end, leaving it
/// showing a session that is no longer there.
async fn report_panic(
    task: tokio::task::JoinHandle<()>,
    event_tx: crate::EventSender,
    ui_state: Arc<Mutex<SessionState>>,
) {
    let Err(err) = task.await else { return };
    // Cancelled only as the runtime shuts down, which ends the front end too.
    let Ok(payload) = err.try_into_panic() else { return };

    let message = match (payload.downcast_ref::<&str>(), payload.downcast_ref::<String>()) {
        (Some(message), _) => (*message).to_owned(),
        (None, Some(message)) => message.clone(),
        (None, None) => "a panic with no message".to_owned(),
    };
    error!("collab session task panicked: {message}");
    fail_session(&event_tx, &ui_state, format!("internal error: {message}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── MeshState ───────────────────────────────────────────────────────

    fn make_mesh_peer(user_id: u64, role: PeerRole) -> MeshPeer {
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        MeshPeer {
            user_id,
            name: format!("Peer{user_id}"),
            color: [0; 3],
            role,
            msg_tx: tx,
            version: WireVersion::PlacedRanges,
            asset_request_count: 0,
            awaiting_assets: false,
        }
    }

    /// Assets asked for before they are built are sent once they are, once.
    #[test]
    fn an_early_asset_request_is_answered_when_the_assets_are_built() {
        let mut mesh = make_mesh_state(0, PeerRole::Host, vec![(1, PeerRole::Peer), (2, PeerRole::Peer)]);
        let (tx, mut asked) = tokio::sync::mpsc::channel(4);
        mesh.peers.get_mut(&1).expect("peer 1").msg_tx = tx;
        let (tx, mut silent) = tokio::sync::mpsc::channel(4);
        mesh.peers.get_mut(&2).expect("peer 2").msg_tx = tx;
        let bundle = Mutex::new(None);

        note_asset_request(&mut mesh, 1);
        answer_asset_requests(&mut mesh, &bundle);
        assert!(asked.try_recv().is_err(), "nothing is built yet");

        *bundle.lock() = Some(vec![1, 2, 3]);
        answer_asset_requests(&mut mesh, &bundle);
        answer_asset_requests(&mut mesh, &bundle);
        assert_eq!(asked.try_recv().expect("the assets are sent").as_slice(), [1, 2, 3]);
        assert!(asked.try_recv().is_err(), "and sent once");
        assert!(silent.try_recv().is_err(), "a peer that did not ask gets nothing");
    }

    fn make_mesh_state(my_user_id: u64, my_role: PeerRole, peers: Vec<(u64, PeerRole)>) -> MeshState {
        let mut peer_map = HashMap::new();
        for (uid, role) in peers {
            peer_map.insert(uid, make_mesh_peer(uid, role));
        }
        MeshState {
            peers: peer_map,
            my_user_id,
            my_name: format!("Self{my_user_id}"),
            my_color: [255, 0, 0],
            my_role,
            host_user_id: 0,
            frame_source_id: 0,
            permissions: Permissions::default(),
        }
    }

    #[test]
    fn mesh_role_of_self() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![]);
        assert_eq!(mesh.role_of(0), PeerRole::Host);
    }

    #[test]
    fn mesh_role_of_known_peer() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![(1, PeerRole::CoHost), (2, PeerRole::Peer)]);
        assert_eq!(mesh.role_of(1), PeerRole::CoHost);
        assert_eq!(mesh.role_of(2), PeerRole::Peer);
    }

    #[test]
    fn mesh_role_of_unknown_peer_defaults_to_peer() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![]);
        assert_eq!(mesh.role_of(999), PeerRole::Peer);
    }

    #[test]
    fn mesh_is_authority_host() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![]);
        assert!(mesh.is_authority(0));
    }

    #[test]
    fn mesh_is_authority_cohost() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![(1, PeerRole::CoHost)]);
        assert!(mesh.is_authority(1));
    }

    #[test]
    fn mesh_is_not_authority_peer() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![(2, PeerRole::Peer)]);
        assert!(!mesh.is_authority(2));
    }

    #[test]
    fn mesh_is_not_authority_unknown() {
        let mesh = make_mesh_state(0, PeerRole::Host, vec![]);
        assert!(!mesh.is_authority(999));
    }

    // ─── handle_incoming_message test harness ────────────────────────────

    /// Test harness for `handle_incoming_message`.
    ///
    /// Sets up mesh state, UI state, and channels, then dispatches a message
    /// and returns the resulting state for assertions.
    struct MessageTestHarness {
        mesh: Arc<Mutex<MeshState>>,
        ui_state: Arc<Mutex<SessionState>>,
        event_inbox: crate::EventInbox,
        event_tx: crate::EventSender,
    }

    impl MessageTestHarness {
        /// Create a harness where we are a client (Peer role) receiving from the host.
        fn as_client() -> Self {
            Self::new(1, PeerRole::Peer, vec![(0, PeerRole::Host)], 0)
        }

        fn new(my_id: u64, my_role: PeerRole, peers: Vec<(u64, PeerRole)>, host_id: u64) -> Self {
            let mesh = Arc::new(Mutex::new({
                let mut m = make_mesh_state(my_id, my_role, peers);
                m.host_user_id = host_id;
                m
            }));
            let ui_state = Arc::new(Mutex::new(SessionState::default()));
            let event_inbox = crate::EventInbox::new(None);
            let event_tx = event_inbox.sender();
            Self { mesh, ui_state, event_inbox, event_tx }
        }

        fn with_permissions(self, annotations_locked: bool, settings_locked: bool) -> Self {
            self.mesh.lock().permissions = Permissions { annotations_locked, settings_locked };
            self.ui_state.lock().permissions = Permissions { annotations_locked, settings_locked };
            self
        }

        fn with_frame_source(self, user_id: u64) -> Self {
            self.mesh.lock().frame_source_id = user_id;
            self
        }

        /// Register a viewport sink with a frame channel for a given replay_id
        /// and return the receiver.
        fn with_frame_channel(&self, replay_id: u64) -> mpsc::Receiver<PlaybackFrame> {
            let (tx, rx) = mpsc::sync_channel(1);
            self.ui_state
                .lock()
                .register_viewport_sink(replay_id, crate::ViewportSink { frame_tx: Some(tx), wake: None });
            rx
        }

        fn dispatch(&self, sender_id: u64, msg: PeerMessage) {
            handle_incoming_message(sender_id, msg, &self.mesh, &self.ui_state, &self.event_tx);
        }

        fn ui(&self) -> parking_lot::MutexGuard<'_, SessionState> {
            self.ui_state.lock()
        }
    }

    // ─── Permission enforcement: annotations ─────────────────────────────

    fn test_annotation() -> Annotation {
        Annotation::Circle { center: [100.0, 200.0], radius: 50.0, color: [255, 0, 0, 255], width: 3.0, filled: false }
    }

    #[test]
    fn set_annotation_accepted_when_unlocked() {
        let h = MessageTestHarness::as_client();
        let msg = PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 2 };
        h.dispatch(2, msg); // from a peer
        let s = h.ui();
        assert_eq!(s.annotation_sync_version, 1);
        let sync = s.current_annotation_sync.as_ref().unwrap();
        assert_eq!(sync.ids, vec![1]);
    }

    #[test]
    fn set_annotation_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(true, false);
        let msg = PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 2 };
        // Sender 2 is not authority (not in our peer list as co-host), so should be dropped.
        // But wait — in our client harness, peers are [(0, Host)]. Sender 2 is unknown -> defaults to Peer role.
        h.dispatch(2, msg);
        assert_eq!(h.ui().annotation_sync_version, 0);
    }

    #[test]
    fn set_annotation_accepted_when_locked_from_authority() {
        let h = MessageTestHarness::as_client().with_permissions(true, false);
        let msg = PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 };
        h.dispatch(0, msg); // from the host (authority)
        assert_eq!(h.ui().annotation_sync_version, 1);
    }

    #[test]
    fn set_annotation_upserts_by_id() {
        let h = MessageTestHarness::as_client();
        let ann1 = Annotation::Circle {
            center: [100.0, 200.0],
            radius: 50.0,
            color: [255, 0, 0, 255],
            width: 3.0,
            filled: false,
        };
        let ann2 = Annotation::Circle {
            center: [300.0, 400.0],
            radius: 25.0,
            color: [0, 255, 0, 255],
            width: 5.0,
            filled: true,
        };
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 42, annotation: ann1, owner: 0 });
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 42, annotation: ann2, owner: 0 });

        let s = h.ui();
        let sync = s.current_annotation_sync.as_ref().unwrap();
        assert_eq!(sync.ids.len(), 1, "Should upsert, not append");
        assert_eq!(sync.ids[0], 42);
        // Should be updated to the second annotation (center 300, 400).
        match &sync.annotations[0] {
            Annotation::Circle { center, .. } => {
                assert!((center[0] - 300.0).abs() < f32::EPSILON);
            }
            _ => panic!("Expected Circle"),
        }
    }

    #[test]
    fn remove_annotation_accepted_when_unlocked() {
        let h = MessageTestHarness::as_client();
        // First add one.
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });
        assert_eq!(h.ui().annotation_sync_version, 1);

        // Then remove it.
        h.dispatch(0, PeerMessage::RemoveAnnotation { board_id: None, id: 1 });
        let s = h.ui();
        assert_eq!(s.annotation_sync_version, 2);
        let sync = s.current_annotation_sync.as_ref().unwrap();
        assert!(sync.ids.is_empty());
    }

    #[test]
    fn remove_annotation_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(true, false);
        // Add via authority.
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });
        // Try to remove from unknown peer.
        h.dispatch(99, PeerMessage::RemoveAnnotation { board_id: None, id: 1 });
        // Should still have the annotation.
        let sync = h.ui().current_annotation_sync.as_ref().unwrap().clone();
        assert_eq!(sync.ids.len(), 1);
    }

    #[test]
    fn clear_annotations_accepted_when_unlocked() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 2, annotation: test_annotation(), owner: 0 });

        h.dispatch(99, PeerMessage::ClearAnnotations { board_id: None }); // from anyone, unlocked
        let sync = h.ui().current_annotation_sync.as_ref().unwrap().clone();
        assert!(sync.ids.is_empty());
    }

    #[test]
    fn clear_annotations_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(true, false);
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });

        h.dispatch(99, PeerMessage::ClearAnnotations { board_id: None });
        let sync = h.ui().current_annotation_sync.as_ref().unwrap().clone();
        assert_eq!(sync.ids.len(), 1, "Clear should have been dropped");
    }

    #[test]
    fn clear_annotations_accepted_when_locked_from_authority() {
        let h = MessageTestHarness::as_client().with_permissions(true, false);
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });

        h.dispatch(0, PeerMessage::ClearAnnotations { board_id: None }); // host is authority
        let sync = h.ui().current_annotation_sync.as_ref().unwrap().clone();
        assert!(sync.ids.is_empty());
    }

    // ─── Permission enforcement: settings ────────────────────────────────

    #[test]
    fn toggle_display_accepted_when_unlocked() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::ToggleDisplayOption { field: DisplayOptionField::ShowHpBars, value: true });
        let s = h.ui();
        assert_eq!(s.render_options_version, 1);
        assert!(s.current_render_options.as_ref().unwrap().show_hp_bars);
    }

    #[test]
    fn toggle_display_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(false, true);
        h.dispatch(99, PeerMessage::ToggleDisplayOption { field: DisplayOptionField::ShowHpBars, value: true });
        assert_eq!(h.ui().render_options_version, 0);
    }

    #[test]
    fn toggle_display_accepted_when_locked_from_authority() {
        let h = MessageTestHarness::as_client().with_permissions(false, true);
        h.dispatch(0, PeerMessage::ToggleDisplayOption { field: DisplayOptionField::ShowTracers, value: true });
        assert_eq!(h.ui().render_options_version, 1);
        assert!(h.ui().current_render_options.as_ref().unwrap().show_tracers);
    }

    #[test]
    fn ship_range_overrides_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(false, true);
        h.dispatch(99, PeerMessage::ShipRangeOverrides { overrides: vec![] });
        assert_eq!(h.ui().range_override_version, 0);
    }

    #[test]
    fn ship_trail_overrides_dropped_when_locked_from_peer() {
        let h = MessageTestHarness::as_client().with_permissions(false, true);
        h.dispatch(99, PeerMessage::ShipTrailOverrides { hidden: vec!["P1".into()] });
        assert_eq!(h.ui().trail_override_version, 0);
    }

    #[test]
    fn ship_trail_overrides_accepted_when_unlocked() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::ShipTrailOverrides { hidden: vec!["P1".into()] });
        assert_eq!(h.ui().trail_override_version, 1);
        assert_eq!(h.ui().current_trail_hidden.as_ref().unwrap(), &["P1"]);
    }

    // ─── Permission enforcement: authority-only ──────────────────────────

    #[test]
    fn permissions_accepted_from_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::Permissions { annotations_locked: true, settings_locked: true });
        let s = h.ui();
        assert!(s.permissions.annotations_locked);
        assert!(s.permissions.settings_locked);
    }

    #[test]
    fn permissions_dropped_from_non_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::Permissions { annotations_locked: true, settings_locked: true });
        let s = h.ui();
        assert!(!s.permissions.annotations_locked);
        assert!(!s.permissions.settings_locked);
    }

    #[test]
    fn render_options_accepted_from_authority() {
        let h = MessageTestHarness::as_client();
        let opts = CollabRenderOptions { show_chat: true, ..Default::default() };
        h.dispatch(0, PeerMessage::RenderOptions(opts));
        assert_eq!(h.ui().render_options_version, 1);
        assert!(h.ui().current_render_options.as_ref().unwrap().show_chat);
    }

    #[test]
    fn render_options_dropped_from_non_authority() {
        let h = MessageTestHarness::as_client();
        let opts = CollabRenderOptions { show_chat: true, ..Default::default() };
        h.dispatch(99, PeerMessage::RenderOptions(opts));
        assert_eq!(h.ui().render_options_version, 0);
    }

    #[test]
    fn annotation_sync_accepted_from_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            0,
            PeerMessage::AnnotationSync {
                board_id: None,
                annotations: vec![test_annotation()],
                owners: vec![0],
                ids: vec![42],
            },
        );
        let s = h.ui();
        assert_eq!(s.annotation_sync_version, 1);
        let sync = s.current_annotation_sync.as_ref().unwrap();
        assert_eq!(sync.ids, vec![42]);
    }

    #[test]
    fn annotation_sync_dropped_from_non_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            99,
            PeerMessage::AnnotationSync {
                board_id: None,
                annotations: vec![test_annotation()],
                owners: vec![0],
                ids: vec![42],
            },
        );
        assert_eq!(h.ui().annotation_sync_version, 0);
        assert!(h.ui().current_annotation_sync.is_none());
    }

    #[test]
    fn playback_state_dropped_from_non_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::PlaybackState { playing: true, speed: 1.0 });
        // No state change expected — playback state isn't stored in UI state currently,
        // but the message should be silently dropped (no panic).
    }

    // ─── Permission enforcement: host-only ───────────────────────────────

    #[test]
    fn user_joined_accepted_from_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0, 200, 83] });
        let s = h.ui();
        assert_eq!(s.connected_users.len(), 1);
        assert_eq!(s.connected_users[0].name, "Eve");
        assert_eq!(s.connected_users[0].id, 5);
    }

    #[test]
    fn user_joined_dropped_from_non_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0; 3] });
        assert!(h.ui().connected_users.is_empty());
    }

    #[test]
    fn user_left_accepted_from_host() {
        let h = MessageTestHarness::as_client();
        // Add a user first.
        h.dispatch(0, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0; 3] });
        assert_eq!(h.ui().connected_users.len(), 1);
        // Remove them.
        h.dispatch(0, PeerMessage::UserLeft { user_id: 5 });
        assert!(h.ui().connected_users.is_empty());
    }

    #[test]
    fn user_left_dropped_from_non_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0; 3] });
        h.dispatch(99, PeerMessage::UserLeft { user_id: 5 }); // from non-host
        assert_eq!(h.ui().connected_users.len(), 1, "Should not have been removed");
    }

    #[test]
    fn user_left_also_removes_cursor() {
        let h = MessageTestHarness::as_client();
        // Simulate cursor from peer 5.
        h.dispatch(0, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0; 3] });
        h.dispatch(5, PeerMessage::CursorPosition { user_id: 5, pos: Some([100.0, 200.0]) });
        assert!(!h.ui().cursors.is_empty());

        h.dispatch(0, PeerMessage::UserLeft { user_id: 5 });
        assert!(h.ui().cursors.iter().all(|c| c.user_id != 5));
    }

    // ─── Co-host promotion ───────────────────────────────────────────────

    #[test]
    fn promote_accepted_from_host() {
        // We are client (user_id=1, Peer role), host is user_id=0.
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::PromoteToCoHost { user_id: 1 });

        // Our role should be updated.
        let mesh = h.mesh.lock();
        assert_eq!(mesh.my_role, PeerRole::CoHost);
        drop(mesh);

        let s = h.ui();
        assert_eq!(s.role, PeerRole::CoHost);

        // Event should be emitted.
        let event = h.event_inbox.drain().into_iter().next().unwrap();
        match event {
            SessionEvent::PeerPromoted { user_id } => assert_eq!(user_id, 1),
            _ => panic!("Expected PeerPromoted event"),
        }
    }

    #[test]
    fn promote_dropped_from_non_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::PromoteToCoHost { user_id: 1 });
        // Role should not change.
        assert!(h.mesh.lock().my_role.is_peer());
    }

    #[test]
    fn promote_other_peer_updates_mesh() {
        // We are client (user_id=1), host promotes user 2.
        let h = MessageTestHarness::new(1, PeerRole::Peer, vec![(0, PeerRole::Host), (2, PeerRole::Peer)], 0);
        h.dispatch(0, PeerMessage::PromoteToCoHost { user_id: 2 });

        let mesh = h.mesh.lock();
        assert_eq!(mesh.peers.get(&2).unwrap().role, PeerRole::CoHost);
        assert!(mesh.my_role.is_peer()); // Our role unchanged.
    }

    // ─── Frame source ────────────────────────────────────────────────────

    #[test]
    fn frame_source_changed_accepted_from_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::FrameSourceChanged { source_user_id: 2 });
        assert_eq!(h.mesh.lock().frame_source_id, 2);
        assert_eq!(h.ui().frame_source_id, 2);
    }

    #[test]
    fn frame_source_changed_dropped_from_non_authority() {
        let h = MessageTestHarness::as_client();
        h.dispatch(99, PeerMessage::FrameSourceChanged { source_user_id: 99 });
        assert_eq!(h.mesh.lock().frame_source_id, 0, "Frame source should not change");
    }

    #[test]
    fn frame_dropped_from_wrong_source() {
        let h = MessageTestHarness::as_client().with_frame_source(0);

        // Send from user 99 (not the frame source).
        h.dispatch(
            99,
            PeerMessage::Frame {
                replay_id: 1,
                clock: 0.0,
                frame_index: 0,
                total_frames: 10,
                game_duration: 600.0,
                commands: vec![],
            },
        );
        // Frame should not arrive (no channel registered, and even if there were one,
        // the wrong sender should be rejected).
        let rx = h.with_frame_channel(1);
        // Re-dispatch to test with channel present.
        h.dispatch(
            99,
            PeerMessage::Frame {
                replay_id: 1,
                clock: 0.0,
                frame_index: 0,
                total_frames: 10,
                game_duration: 600.0,
                commands: vec![],
            },
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn frame_accepted_from_correct_source() {
        let h = MessageTestHarness::as_client().with_frame_source(0);
        let rx = h.with_frame_channel(1);

        h.dispatch(
            0,
            PeerMessage::Frame {
                replay_id: 1,
                clock: 30.0,
                frame_index: 5,
                total_frames: 100,
                game_duration: 1200.0,
                commands: vec![],
            },
        );
        let frame = rx.try_recv().expect("frame should arrive via channel");
        assert_eq!(frame.replay_id, 1);
        assert_eq!(frame.frame_index, 5);
    }

    /// Placed ship ranges belong to the battle being sent, so the host takes them only from the
    /// frame source.
    #[test]
    fn the_host_holds_placed_ship_ranges_only_from_the_frame_source() {
        let h = MessageTestHarness::new(0, PeerRole::Host, vec![(1, PeerRole::CoHost), (2, PeerRole::Peer)], 0)
            .with_frame_source(1);
        let ranges = wt_collab_protocol::types::PlacedShipRanges { space_size: 1400.0, hulls: Vec::new() };

        h.dispatch(2, PeerMessage::PlacedShipRanges { replay_id: 1, ranges: ranges.clone() });
        assert!(h.ui().placed_ship_ranges.is_empty());
        assert_eq!(h.ui().placed_ship_ranges_version, 0);

        h.dispatch(1, PeerMessage::PlacedShipRanges { replay_id: 1, ranges: ranges.clone() });
        assert_eq!(h.ui().placed_ship_ranges.get(&1), Some(&ranges));
        assert_eq!(h.ui().placed_ship_ranges_version, 1);
    }

    /// A client hears another peer's ranges, and the ranges a late joiner is caught up with,
    /// from the host rather than from the frame source.
    #[test]
    fn a_client_holds_placed_ship_ranges_the_host_passes_on() {
        let h = MessageTestHarness::as_client().with_frame_source(5);
        let ranges = wt_collab_protocol::types::PlacedShipRanges { space_size: 1400.0, hulls: Vec::new() };

        h.dispatch(0, PeerMessage::PlacedShipRanges { replay_id: 1, ranges: ranges.clone() });

        assert_eq!(h.ui().placed_ship_ranges.get(&1), Some(&ranges));
        assert_eq!(h.ui().placed_ship_ranges_version, 1);
    }

    /// A peer that joins late is caught up with the placed ships' ranges after the replay they
    /// are on, unless it speaks a revision that cannot decode them.
    #[test]
    fn a_late_joiner_is_caught_up_with_placed_ship_ranges_it_decodes() {
        let mut held = SessionState::default();
        held.open_replays.push(OpenReplay {
            replay_id: 1,
            replay_name: "test.wowsreplay".into(),
            map_image_png: Vec::new(),
            game_version: "13.5".into(),
            map_name: "spaces/01_solomon_islands".into(),
            display_name: "Solomon Islands".into(),
        });
        held.placed_ship_ranges
            .insert(1, wt_collab_protocol::types::PlacedShipRanges { space_size: 1400.0, hulls: Vec::new() });

        let current = replay_catch_up(&held, WireVersion::PlacedRanges);
        assert!(matches!(
            &current[..],
            [PeerMessage::ReplayOpened { replay_id: 1, .. }, PeerMessage::PlacedShipRanges { replay_id: 1, .. }]
        ));

        for older in [WireVersion::Scoped, WireVersion::Unscoped] {
            let caught_up = replay_catch_up(&held, older);
            assert!(matches!(&caught_up[..], [PeerMessage::ReplayOpened { replay_id: 1, .. }]), "{older:?}");
        }
    }

    // ─── Replay lifecycle ────────────────────────────────────────────────

    #[test]
    fn replay_opened_accepted_from_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            0,
            PeerMessage::ReplayOpened {
                replay_id: 1,
                replay_name: "test.wowsreplay".into(),
                map_image_png: vec![0u8; 10],
                game_version: "13.5".into(),
                map_name: "spaces/01_solomon_islands".into(),
                display_name: "Solomon Islands".into(),
            },
        );
        let s = h.ui();
        assert_eq!(s.open_replays.len(), 1);
        assert_eq!(s.open_replays[0].replay_id, 1);
    }

    #[test]
    fn replay_opened_dropped_from_non_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            99,
            PeerMessage::ReplayOpened {
                replay_id: 1,
                replay_name: "test.wowsreplay".into(),
                map_image_png: vec![],
                game_version: "13.5".into(),
                map_name: "spaces/01_solomon_islands".into(),
                display_name: "Solomon Islands".into(),
            },
        );
        assert!(h.ui().open_replays.is_empty());
    }

    #[test]
    fn replay_closed_removes_replay_and_clears_annotations() {
        let h = MessageTestHarness::as_client();
        // Open a replay.
        h.dispatch(
            0,
            PeerMessage::ReplayOpened {
                replay_id: 1,
                replay_name: "test.wowsreplay".into(),
                map_image_png: vec![],
                game_version: "13.5".into(),
                map_name: "spaces/01_solomon_islands".into(),
                display_name: "Solomon Islands".into(),
            },
        );
        // Add some annotation state.
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });

        // Close the replay.
        h.dispatch(0, PeerMessage::ReplayClosed { replay_id: 1 });
        let s = h.ui();
        assert!(s.open_replays.is_empty());
        assert!(s.current_annotation_sync.is_none(), "Annotations should be cleared on replay close");
    }

    #[test]
    fn replay_closed_dropped_from_non_host() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            0,
            PeerMessage::ReplayOpened {
                replay_id: 1,
                replay_name: "test.wowsreplay".into(),
                map_image_png: vec![],
                game_version: "13.5".into(),
                map_name: "spaces/01_solomon_islands".into(),
                display_name: "Solomon Islands".into(),
            },
        );
        h.dispatch(99, PeerMessage::ReplayClosed { replay_id: 1 });
        assert_eq!(h.ui().open_replays.len(), 1, "Should not have been closed");
    }

    // ─── Cursor handling ─────────────────────────────────────────────────

    #[test]
    fn cursor_position_creates_entry() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: Some([100.0, 200.0]) });
        let s = h.ui();
        assert_eq!(s.cursors.len(), 1);
        assert_eq!(s.cursors[0].user_id, 0);
        assert_eq!(s.cursors[0].pos, Some([100.0, 200.0]));
    }

    #[test]
    fn cursor_position_updates_existing() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: Some([100.0, 200.0]) });
        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: Some([300.0, 400.0]) });
        let s = h.ui();
        assert_eq!(s.cursors.len(), 1);
        assert_eq!(s.cursors[0].pos, Some([300.0, 400.0]));
    }

    #[test]
    fn cursor_none_clears_position() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: Some([100.0, 200.0]) });
        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: None });
        let s = h.ui();
        assert_eq!(s.cursors.len(), 1);
        assert_eq!(s.cursors[0].pos, None);
    }

    #[test]
    fn scoped_cursor_keeps_its_window() {
        let h = MessageTestHarness::as_client();
        let at = CursorAt { scope: CursorScope::Board(4), pos: [100.0, 200.0] };

        h.dispatch(0, PeerMessage::ScopedCursorPosition { user_id: 0, at: Some(at) });

        let s = h.ui();
        assert_eq!((s.cursors[0].pos, s.cursors[0].scope), (Some(at.pos), Some(at.scope)));
    }

    #[test]
    fn unscoped_cursor_has_no_window() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            0,
            PeerMessage::ScopedCursorPosition {
                user_id: 0,
                at: Some(CursorAt { scope: CursorScope::Board(4), pos: [1.0, 2.0] }),
            },
        );

        h.dispatch(0, PeerMessage::CursorPosition { user_id: 0, pos: Some([100.0, 200.0]) });

        assert_eq!(h.ui().cursors[0].scope, None);
    }

    /// Adds a peer to the harness's mesh that speaks `version`, returning what it is sent.
    fn peer_speaking(
        h: &MessageTestHarness,
        user_id: u64,
        version: WireVersion,
    ) -> tokio::sync::mpsc::Receiver<Arc<Vec<u8>>> {
        let (msg_tx, sent) = tokio::sync::mpsc::channel(4);
        h.mesh.lock().peers.insert(user_id, MeshPeer { msg_tx, version, ..make_mesh_peer(user_id, PeerRole::Peer) });

        sent
    }

    #[test]
    fn host_relays_a_cursor_in_the_form_each_peer_decodes() {
        let h = MessageTestHarness::new(0, PeerRole::Host, vec![], 0);
        let mut scoped = peer_speaking(&h, 2, WireVersion::Scoped);
        let mut unscoped = peer_speaking(&h, 3, WireVersion::Unscoped);
        let at = CursorAt { scope: CursorScope::Replay(9), pos: [100.0, 200.0] };

        h.dispatch(1, PeerMessage::ScopedCursorPosition { user_id: 1, at: Some(at) });

        let received = |sent: &mut tokio::sync::mpsc::Receiver<Arc<Vec<u8>>>| {
            let framed = sent.try_recv().expect("the cursor is relayed");
            deserialize_message(&framed[4..]).unwrap()
        };
        assert!(
            matches!(received(&mut scoped), PeerMessage::ScopedCursorPosition { user_id: 1, at: Some(seen) } if seen == at)
        );
        assert!(matches!(
            received(&mut unscoped),
            PeerMessage::CursorPosition { user_id: 1, pos: Some([100.0, 200.0]) }
        ));
    }

    /// Placed ship ranges reach a peer that decodes them, and are kept from a peer on an older
    /// revision, which could not.
    #[test]
    fn host_relays_placed_ship_ranges_only_to_peers_that_decode_them() {
        let h = MessageTestHarness::new(0, PeerRole::Host, vec![], 0).with_frame_source(1);
        let mut current = peer_speaking(&h, 2, WireVersion::PlacedRanges);
        let mut scoped = peer_speaking(&h, 3, WireVersion::Scoped);
        let mut unscoped = peer_speaking(&h, 4, WireVersion::Unscoped);
        let ranges = wt_collab_protocol::types::PlacedShipRanges { space_size: 1400.0, hulls: Vec::new() };

        h.dispatch(1, PeerMessage::PlacedShipRanges { replay_id: 9, ranges: ranges.clone() });

        let framed = current.try_recv().expect("the ranges are relayed");
        assert!(matches!(
            deserialize_message(&framed[4..]).unwrap(),
            PeerMessage::PlacedShipRanges { replay_id: 9, ranges: seen } if seen == ranges
        ));
        assert!(scoped.try_recv().is_err(), "a /3 peer is not sent them");
        assert!(unscoped.try_recv().is_err(), "a /2 peer is not sent them");
    }

    /// A client hears every peer's cursor from the host, each under the id of the peer who moved it.
    #[test]
    fn relayed_cursor_moves_the_peer_who_sent_it() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [1, 2, 3] });

        h.dispatch(0, PeerMessage::CursorPosition { user_id: 5, pos: Some([100.0, 200.0]) });

        let s = h.ui();
        let [cursor] = &s.cursors[..] else { panic!("one cursor, not one for the host as well") };
        assert_eq!((cursor.user_id, cursor.name.as_str()), (5, "Eve"));
    }

    /// A peer that is not the host cannot move another user's cursor.
    #[test]
    fn peer_cannot_move_another_users_cursor() {
        let h = MessageTestHarness::new(0, PeerRole::Host, vec![(2, PeerRole::Peer)], 0);

        h.dispatch(2, PeerMessage::CursorPosition { user_id: 3, pos: Some([100.0, 200.0]) });

        let s = h.ui();
        assert_eq!(s.cursors.iter().map(|c| c.user_id).collect::<Vec<_>>(), [2]);
    }

    // ─── Ping handling ───────────────────────────────────────────────────

    #[test]
    fn ping_adds_entry_when_settings_unlocked() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::Ping { user_id: 0, pos: [100.0, 200.0], color: [200, 200, 200] });
        let s = h.ui();
        assert_eq!(s.pings.len(), 1);
        assert_eq!(s.pings[0].user_id, 0);
        assert_eq!(s.pings[0].pos, [100.0, 200.0]);
    }

    #[test]
    fn ping_always_accepted() {
        // Pings are NOT settings-gated — they are always accepted.
        let h = MessageTestHarness::as_client().with_permissions(false, true);
        h.dispatch(99, PeerMessage::Ping { user_id: 99, pos: [100.0, 200.0], color: [200, 200, 200] });
        assert_eq!(h.ui().pings.len(), 1);
    }

    // ─── Handshake messages ignored post-handshake ───────────────────────

    #[test]
    fn join_ignored_post_handshake() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            99,
            PeerMessage::Join {
                name: "Hacker".into(),
                client_type: ClientType::Desktop { toolkit_version: "1.0".into() },
            },
        );
        // Should not crash or change state.
        assert!(h.ui().connected_users.is_empty());
    }

    #[test]
    fn session_info_ignored_post_handshake() {
        let h = MessageTestHarness::as_client();
        h.dispatch(
            99,
            PeerMessage::SessionInfo {
                toolkit_version: "1.0".into(),
                peers: vec![],
                assigned_identity: PeerIdentity { user_id: 99, name: "X".into(), color: [0; 3] },
                frame_source_id: 99,
                open_replays: vec![],
            },
        );
        // Should be silently ignored.
    }

    // ─── Co-host as authority ────────────────────────────────────────────

    #[test]
    fn cohost_can_send_authority_messages() {
        // We are client, host is 0, co-host is 2.
        let h = MessageTestHarness::new(1, PeerRole::Peer, vec![(0, PeerRole::Host), (2, PeerRole::CoHost)], 0);
        // Co-host sends Permissions — should be accepted.
        h.dispatch(2, PeerMessage::Permissions { annotations_locked: true, settings_locked: false });
        assert!(h.ui().permissions.annotations_locked);
    }

    #[test]
    fn cohost_can_send_render_options() {
        let h = MessageTestHarness::new(1, PeerRole::Peer, vec![(0, PeerRole::Host), (2, PeerRole::CoHost)], 0);
        let opts = CollabRenderOptions { show_advantage: true, ..Default::default() };
        h.dispatch(2, PeerMessage::RenderOptions(opts));
        assert_eq!(h.ui().render_options_version, 1);
        assert!(h.ui().current_render_options.as_ref().unwrap().show_advantage);
    }

    #[test]
    fn cohost_cannot_promote() {
        // PromoteToCoHost is host-only (not just authority).
        let h = MessageTestHarness::new(1, PeerRole::Peer, vec![(0, PeerRole::Host), (2, PeerRole::CoHost)], 0);
        h.dispatch(2, PeerMessage::PromoteToCoHost { user_id: 1 });
        assert!(h.mesh.lock().my_role.is_peer(), "Co-host should not be able to promote");
    }

    #[test]
    fn cohost_cannot_send_user_joined() {
        let h = MessageTestHarness::new(1, PeerRole::Peer, vec![(0, PeerRole::Host), (2, PeerRole::CoHost)], 0);
        h.dispatch(2, PeerMessage::UserJoined { user_id: 5, name: "Eve".into(), color: [0; 3] });
        assert!(h.ui().connected_users.is_empty());
    }

    // ─── Version bumping ─────────────────────────────────────────────────

    #[test]
    fn version_bumps_on_annotation_mutations() {
        let h = MessageTestHarness::as_client();
        assert_eq!(h.ui().annotation_sync_version, 0);

        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });
        assert_eq!(h.ui().annotation_sync_version, 1);

        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 2, annotation: test_annotation(), owner: 0 });
        assert_eq!(h.ui().annotation_sync_version, 2);

        h.dispatch(0, PeerMessage::RemoveAnnotation { board_id: None, id: 1 });
        assert_eq!(h.ui().annotation_sync_version, 3);

        h.dispatch(0, PeerMessage::ClearAnnotations { board_id: None });
        assert_eq!(h.ui().annotation_sync_version, 4);
    }

    #[test]
    fn version_bumps_on_render_options_and_toggles() {
        let h = MessageTestHarness::as_client();
        assert_eq!(h.ui().render_options_version, 0);

        h.dispatch(0, PeerMessage::RenderOptions(CollabRenderOptions::default()));
        assert_eq!(h.ui().render_options_version, 1);

        h.dispatch(0, PeerMessage::ToggleDisplayOption { field: DisplayOptionField::ShowHpBars, value: true });
        assert_eq!(h.ui().render_options_version, 2);
    }

    #[test]
    fn annotation_sync_replaces_entire_state() {
        let h = MessageTestHarness::as_client();
        // Add two annotations individually.
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 1, annotation: test_annotation(), owner: 0 });
        h.dispatch(0, PeerMessage::SetAnnotation { board_id: None, id: 2, annotation: test_annotation(), owner: 0 });
        assert_eq!(h.ui().current_annotation_sync.as_ref().unwrap().ids.len(), 2);

        // Full sync replaces everything.
        h.dispatch(
            0,
            PeerMessage::AnnotationSync {
                board_id: None,
                annotations: vec![test_annotation()],
                owners: vec![5],
                ids: vec![99],
            },
        );
        let sync = h.ui().current_annotation_sync.as_ref().unwrap().clone();
        assert_eq!(sync.ids, vec![99]);
        assert_eq!(sync.owners, vec![5]);
        assert_eq!(sync.annotations.len(), 1);
    }

    /// Counts the wakes it is sent.
    #[derive(Default)]
    struct CountedWakes(std::sync::atomic::AtomicUsize);

    impl CountedWakes {
        fn take(&self) -> usize {
            self.0.swap(0, std::sync::atomic::Ordering::Relaxed)
        }
    }

    impl crate::SessionWaker for CountedWakes {
        fn wake(&self) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The UI reads the session only when woken, and no peer reports back what the host itself
    /// asked for, so each such change wakes it.
    #[test]
    fn what_the_host_asks_for_wakes_the_ui() {
        let h = MessageTestHarness::new(0, PeerRole::Host, vec![(1, PeerRole::Peer)], 0);
        let wakes = Arc::new(CountedWakes::default());
        h.ui().waker = Some(Arc::clone(&wakes) as Arc<dyn crate::SessionWaker>);
        let ask = |cmd: SessionCommand| {
            let asked = follow_host_command(cmd, &CollabRenderOptions::default(), &h.mesh, &h.ui_state, &h.event_tx);
            assert!(asked.is_continue());
        };

        ask(SessionCommand::SetPermissions(Permissions { annotations_locked: true, settings_locked: false }));
        assert!(h.ui().permissions.annotations_locked);
        assert_eq!(wakes.take(), 1, "a lock");

        ask(SessionCommand::ReplayOpened {
            replay_id: 7,
            replay_name: "battle".into(),
            map_image_png: Vec::new(),
            game_version: "15.0".into(),
            map_name: "16_OC_bees_to_honey".into(),
            display_name: "Sleeping Giant".into(),
        });
        assert_eq!(h.ui().open_replays.len(), 1);
        assert_eq!(wakes.take(), 1, "a replay opened");

        ask(SessionCommand::OpenWindowForEveryone { window_id: 7 });
        assert!(h.ui().force_open_window_ids.contains(&7));
        assert_eq!(wakes.take(), 1, "a window opened for everyone");

        ask(SessionCommand::ReplayClosed { replay_id: 7 });
        assert!(h.ui().open_replays.is_empty());
        assert_eq!(wakes.take(), 1, "a replay closed");
    }

    // ─── Permissions update mesh state too ────────────────────────────────

    #[test]
    fn permissions_message_updates_mesh_state() {
        let h = MessageTestHarness::as_client();
        h.dispatch(0, PeerMessage::Permissions { annotations_locked: true, settings_locked: true });
        let m = h.mesh.lock();
        assert!(m.permissions.annotations_locked);
        assert!(m.permissions.settings_locked);
    }

    /// A peer task that panics ends the session with an error, as one that
    /// fails does, rather than leaving it shown as running.
    #[test]
    fn a_panicked_peer_task_ends_the_session_with_an_error() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().expect("a tokio runtime");
        let ui_state = Arc::new(Mutex::new(SessionState::default()));
        ui_state.lock().status = SessionStatus::Active;
        let inbox = crate::EventInbox::new(None);

        runtime.block_on(async {
            let task = tokio::spawn(async { panic!("the mesh state was inconsistent") });
            report_panic(task, inbox.sender(), Arc::clone(&ui_state)).await;
        });

        let reason = "internal error: the mesh state was inconsistent".to_owned();
        assert!(matches!(&inbox.drain()[..], [SessionEvent::Error(said)] if *said == reason));
        assert_eq!(ui_state.lock().status, SessionStatus::Error(reason));
    }
}
