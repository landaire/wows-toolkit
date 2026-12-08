//! Sanity checks for all collaborative session messages.
//!
//! Every receiver validates incoming `PeerMessage`s before processing them.
//! This prevents malformed data from a single peer from affecting other
//! participants. Permission / role enforcement is separate from structural
//! validation and is handled at the message-routing layer.

use std::fmt;

use crate::protocol::*;
use crate::types::Annotation;
use crate::types::PlacedShipRanges;

/// Validation error with a human-readable description.
#[derive(Debug)]
pub struct ValidationError(pub String);

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

// ─── Primitive helpers ──────────────────────────────────────────────────────

fn check_finite(v: f32, name: &str) -> Result<(), ValidationError> {
    if !v.is_finite() {
        return Err(ValidationError(format!("{name} is not finite: {v}")));
    }
    Ok(())
}

fn check_coord(v: f32, name: &str) -> Result<(), ValidationError> {
    check_finite(v, name)?;
    if !(COORD_MIN..=COORD_MAX).contains(&v) {
        return Err(ValidationError(format!("{name} out of range: {v} (expected {COORD_MIN}..{COORD_MAX})")));
    }
    Ok(())
}

fn check_position(pos: &[f32; 2], name: &str) -> Result<(), ValidationError> {
    check_coord(pos[0], &format!("{name}.x"))?;
    check_coord(pos[1], &format!("{name}.y"))?;
    Ok(())
}

fn check_string_len(s: &str, max: usize, name: &str) -> Result<(), ValidationError> {
    if s.len() > max {
        return Err(ValidationError(format!("{name} too long: {} > {max}", s.len())));
    }
    Ok(())
}

// ─── Annotation validation ──────────────────────────────────────────────────

/// Validate a single annotation's fields.
pub fn validate_annotation(ann: &Annotation) -> Result<(), ValidationError> {
    match ann {
        Annotation::Ship { pos, yaw, species, .. } => {
            check_position(pos, "Ship.pos")?;
            check_finite(*yaw, "Ship.yaw")?;
            check_string_len(species, MAX_STRING_LEN, "Ship.species")?;
        }
        Annotation::FreehandStroke { points, width, .. } => {
            if points.len() > MAX_FREEHAND_POINTS {
                return Err(ValidationError(format!(
                    "FreehandStroke has {} points (max {MAX_FREEHAND_POINTS})",
                    points.len()
                )));
            }
            for (i, p) in points.iter().enumerate() {
                check_position(p, &format!("FreehandStroke.points[{i}]"))?;
            }
            check_finite(*width, "FreehandStroke.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("FreehandStroke.width out of range: {width}")));
            }
        }
        Annotation::Line { start, end, width, .. } => {
            check_position(start, "Line.start")?;
            check_position(end, "Line.end")?;
            check_finite(*width, "Line.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Line.width out of range: {width}")));
            }
        }
        Annotation::Circle { center, radius, width, .. } => {
            check_position(center, "Circle.center")?;
            check_finite(*radius, "Circle.radius")?;
            if *radius <= 0.0 || *radius > MAX_RADIUS {
                return Err(ValidationError(format!("Circle.radius out of range: {radius}")));
            }
            check_finite(*width, "Circle.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Circle.width out of range: {width}")));
            }
        }
        Annotation::Rectangle { center, half_size, rotation, width, .. } => {
            check_position(center, "Rectangle.center")?;
            check_position(half_size, "Rectangle.half_size")?;
            check_finite(*rotation, "Rectangle.rotation")?;
            check_finite(*width, "Rectangle.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Rectangle.width out of range: {width}")));
            }
        }
        Annotation::Triangle { center, radius, rotation, width, .. } => {
            check_position(center, "Triangle.center")?;
            check_finite(*radius, "Triangle.radius")?;
            if *radius <= 0.0 || *radius > MAX_RADIUS {
                return Err(ValidationError(format!("Triangle.radius out of range: {radius}")));
            }
            check_finite(*rotation, "Triangle.rotation")?;
            check_finite(*width, "Triangle.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Triangle.width out of range: {width}")));
            }
        }
        Annotation::Arrow { points, width, .. } => {
            if points.len() > MAX_FREEHAND_POINTS {
                return Err(ValidationError(format!("Arrow has {} points (max {MAX_FREEHAND_POINTS})", points.len())));
            }
            for (i, p) in points.iter().enumerate() {
                check_position(p, &format!("Arrow.points[{i}]"))?;
            }
            check_finite(*width, "Arrow.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Arrow.width out of range: {width}")));
            }
        }
        Annotation::Measurement { start, end, width, .. } => {
            check_position(start, "Measurement.start")?;
            check_position(end, "Measurement.end")?;
            check_finite(*width, "Measurement.width")?;
            if *width <= 0.0 || *width > MAX_STROKE_WIDTH {
                return Err(ValidationError(format!("Measurement.width out of range: {width}")));
            }
        }
        Annotation::Text { pos, text, size, .. } => {
            check_position(pos, "Text.pos")?;
            if text.trim().is_empty() {
                return Err(ValidationError("Text.text is empty".to_owned()));
            }
            check_string_len(text, MAX_STRING_LEN, "Text.text")?;
            check_finite(*size, "Text.size")?;
            if !(MIN_TEXT_SIZE..=MAX_TEXT_SIZE).contains(size) {
                return Err(ValidationError(format!("Text.size out of range: {size}")));
            }
        }
    }
    Ok(())
}

// ─── Unified peer message validation ─────────────────────────────────────────

/// Validate a `PeerMessage`'s structural fields.
///
/// This does NOT check role-based permissions — only that all field values are
/// within acceptable bounds. Role enforcement is done at the routing layer.
pub fn validate_peer_message(msg: &PeerMessage) -> Result<(), ValidationError> {
    match msg {
        PeerMessage::Join { name, client_type } => {
            if name.is_empty() {
                return Err(ValidationError("Join.name is empty".into()));
            }
            check_string_len(name, MAX_DISPLAY_NAME_LEN, "Join.name")?;
            if let ClientType::Desktop { toolkit_version } = client_type {
                check_string_len(toolkit_version, 100, "Join.client_type.toolkit_version")?;
            }
        }

        PeerMessage::SessionInfo { toolkit_version, peers, assigned_identity, open_replays, .. } => {
            check_string_len(toolkit_version, 100, "SessionInfo.toolkit_version")?;
            if peers.len() > MAX_PEERS {
                return Err(ValidationError(format!("too many peers: {} > {MAX_PEERS}", peers.len())));
            }
            for p in peers {
                check_string_len(&p.name, MAX_DISPLAY_NAME_LEN, "PeerInfo.name")?;
                check_string_len(&p.endpoint_addr_json, MAX_ENDPOINT_ADDR_LEN, "PeerInfo.endpoint_addr_json")?;
            }
            check_string_len(&assigned_identity.name, MAX_DISPLAY_NAME_LEN, "assigned_identity.name")?;
            for r in open_replays {
                validate_replay_info(r)?;
            }
        }

        PeerMessage::Rejected { reason } => {
            check_string_len(reason, 500, "Rejected.reason")?;
        }

        PeerMessage::PeerAnnounce { peer } => {
            check_string_len(&peer.name, MAX_DISPLAY_NAME_LEN, "PeerAnnounce.name")?;
            check_string_len(&peer.endpoint_addr_json, MAX_ENDPOINT_ADDR_LEN, "PeerAnnounce.endpoint_addr_json")?;
        }

        PeerMessage::MeshHello { name, .. } => {
            check_string_len(name, MAX_DISPLAY_NAME_LEN, "MeshHello.name")?;
        }

        PeerMessage::CursorPosition { pos, .. } => {
            if let Some(p) = pos {
                check_position(p, "CursorPosition")?;
            }
        }

        PeerMessage::ScopedCursorPosition { at, .. } => {
            if let Some(at) = at {
                check_position(&at.pos, "ScopedCursorPosition")?;
            }
        }

        PeerMessage::SetAnnotation { annotation, .. } => {
            validate_annotation(annotation)?;
        }

        PeerMessage::RemoveAnnotation { .. } => {}

        PeerMessage::ClearAnnotations { .. } => {}

        PeerMessage::ToggleDisplayOption { .. } => {
            // DisplayOptionField is exhaustive — rkyv rejects unknown variants.
        }

        PeerMessage::Permissions { .. } => {}

        PeerMessage::RenderOptions(_) => {}

        PeerMessage::AnnotationSync { annotations, owners, ids, .. } => {
            if annotations.len() > MAX_ANNOTATIONS {
                return Err(ValidationError(format!(
                    "too many annotations: {} > {MAX_ANNOTATIONS}",
                    annotations.len()
                )));
            }
            if annotations.len() != owners.len() {
                return Err(ValidationError(format!(
                    "annotations/owners length mismatch: {} vs {}",
                    annotations.len(),
                    owners.len()
                )));
            }
            if annotations.len() != ids.len() {
                return Err(ValidationError(format!(
                    "annotations/ids length mismatch: {} vs {}",
                    annotations.len(),
                    ids.len()
                )));
            }
            for ann in annotations {
                validate_annotation(ann)?;
            }
        }

        PeerMessage::PlaybackState { speed, .. } => {
            check_finite(*speed, "PlaybackState.speed")?;
        }

        PeerMessage::UserJoined { name, .. } => {
            check_string_len(name, MAX_DISPLAY_NAME_LEN, "UserJoined.name")?;
        }

        PeerMessage::UserLeft { .. } => {}

        PeerMessage::PromoteToCoHost { .. } => {}

        PeerMessage::FrameSourceChanged { .. } => {}

        PeerMessage::Frame { clock, game_duration, frame_index, total_frames, commands, .. } => {
            check_finite(*clock, "Frame.clock")?;
            check_finite(*game_duration, "Frame.game_duration")?;
            if *frame_index > *total_frames {
                return Err(ValidationError(format!("frame_index ({frame_index}) > total_frames ({total_frames})")));
            }
            if commands.len() > MAX_COMMANDS_PER_FRAME {
                return Err(ValidationError(format!(
                    "too many draw commands: {} > {MAX_COMMANDS_PER_FRAME}",
                    commands.len()
                )));
            }
        }

        PeerMessage::ReplayOpened { replay_name, map_image_png, game_version, map_name, display_name, .. } => {
            validate_replay_info_fields(replay_name, map_image_png, game_version)?;
            check_string_len(map_name, MAX_STRING_LEN, "ReplayOpened.map_name")?;
            check_string_len(display_name, MAX_STRING_LEN, "ReplayOpened.display_name")?;
        }

        PeerMessage::ReplayClosed { .. } => {}

        PeerMessage::ShipRangeOverrides { .. } => {}

        PeerMessage::ShipTrailOverrides { hidden } => {
            if hidden.len() > MAX_PEERS * 24 {
                return Err(ValidationError(format!(
                    "ShipTrailOverrides too many entries: {} > {}",
                    hidden.len(),
                    MAX_PEERS * 24
                )));
            }
            for name in hidden {
                check_string_len(name, MAX_DISPLAY_NAME_LEN, "ShipTrailOverrides.hidden")?;
            }
        }

        PeerMessage::Ping { pos, .. } => {
            check_position(pos, "Ping.pos")?;
        }

        // ── Tactics board messages ──────────────────────────────────────
        PeerMessage::TacticsMapOpened { map_name, display_name, map_image_png, .. } => {
            check_string_len(map_name, MAX_STRING_LEN, "TacticsMapOpened.map_name")?;
            check_string_len(display_name, MAX_STRING_LEN, "TacticsMapOpened.display_name")?;
            if map_image_png.len() > MAX_MAP_IMAGE_SIZE {
                return Err(ValidationError(format!(
                    "TacticsMapOpened.map_image_png too large: {} > {MAX_MAP_IMAGE_SIZE}",
                    map_image_png.len()
                )));
            }
        }

        PeerMessage::TacticsMapClosed { .. } => {}

        PeerMessage::SetCapPoint { cap_point, .. } => {
            validate_wire_cap_point(cap_point, "SetCapPoint")?;
        }

        PeerMessage::RemoveCapPoint { .. } => {}

        PeerMessage::CapPointSync { cap_points, .. } => {
            if cap_points.len() > MAX_CAP_POINTS {
                return Err(ValidationError(format!(
                    "CapPointSync too many cap points: {} > {MAX_CAP_POINTS}",
                    cap_points.len()
                )));
            }
            for (i, cp) in cap_points.iter().enumerate() {
                validate_wire_cap_point(cp, &format!("CapPointSync[{i}]"))?;
            }
        }

        PeerMessage::OpenWindowForEveryone { .. } => {}

        PeerMessage::RequestAssets => {}

        PeerMessage::AssetBundle { .. } => {
            // Asset bundles are large but bounded by MAX_MESSAGE_SIZE at the framing layer.
        }

        PeerMessage::Heartbeat => {}

        PeerMessage::SelfSilhouette { data, width, height } => {
            // Basic sanity check: data length must match width * height * 4 (RGBA).
            let expected = (*width as usize) * (*height as usize) * 4;
            if data.len() != expected {
                return Err(ValidationError(format!(
                    "SelfSilhouette data length mismatch: {} != {expected} ({width}x{height}x4)",
                    data.len()
                )));
            }
        }

        PeerMessage::PlacedShipRanges { ranges, .. } => {
            validate_placed_ship_ranges(ranges)?;
        }
    }
    Ok(())
}

/// Validate a single `WireCapPoint` struct.
fn validate_wire_cap_point(cp: &WireCapPoint, ctx: &str) -> Result<(), ValidationError> {
    check_finite(cp.world_x, &format!("{ctx}.world_x"))?;
    check_finite(cp.world_z, &format!("{ctx}.world_z"))?;
    check_finite(cp.radius, &format!("{ctx}.radius"))?;
    if cp.radius <= 0.0 {
        return Err(ValidationError(format!("{ctx}.radius must be positive: {}", cp.radius)));
    }
    Ok(())
}

/// Validate what placed ships draw their range circles from.
fn validate_placed_ship_ranges(placed: &PlacedShipRanges) -> Result<(), ValidationError> {
    check_finite(placed.space_size, "PlacedShipRanges.space_size")?;
    if placed.space_size <= 0.0 {
        return Err(ValidationError(format!("PlacedShipRanges.space_size must be positive: {}", placed.space_size)));
    }
    // Each placed ship is one annotation, so there are never more hulls than annotations.
    if placed.hulls.len() > MAX_ANNOTATIONS {
        return Err(ValidationError(format!(
            "PlacedShipRanges too many hulls: {} > {MAX_ANNOTATIONS}",
            placed.hulls.len()
        )));
    }
    for hull in &placed.hulls {
        if let Some(name) = &hull.hull_name {
            check_string_len(name, MAX_STRING_LEN, "PlacedShipRanges.hull_name")?;
        }
        let ranges = &hull.ranges;
        let kilometres =
            [ranges.detection_km, ranges.air_detection_km].into_iter().flatten().map(|kilometres| kilometres.value());
        let metres =
            [ranges.main_battery_m, ranges.secondary_battery_m, ranges.torpedo_range_m, ranges.radar_m, ranges.hydro_m]
                .into_iter()
                .flatten()
                .map(|metres| metres.value());
        for value in kilometres.chain(metres) {
            check_finite(value, "PlacedShipRanges.ranges")?;
        }
    }
    Ok(())
}

/// Validate a `ReplayInfo` struct's fields.
pub fn validate_replay_info(r: &ReplayInfo) -> Result<(), ValidationError> {
    validate_replay_info_fields(&r.replay_name, &r.map_image_png, &r.game_version)?;
    check_string_len(&r.map_name, MAX_STRING_LEN, "ReplayInfo.map_name")?;
    check_string_len(&r.display_name, MAX_STRING_LEN, "ReplayInfo.display_name")?;
    Ok(())
}

fn validate_replay_info_fields(
    replay_name: &str,
    map_image_png: &[u8],
    game_version: &str,
) -> Result<(), ValidationError> {
    check_string_len(replay_name, MAX_STRING_LEN, "ReplayInfo.replay_name")?;
    check_string_len(game_version, 100, "ReplayInfo.game_version")?;
    if map_image_png.len() > MAX_MAP_IMAGE_SIZE {
        return Err(ValidationError(format!(
            "ReplayInfo.map_image_png too large: {} > {MAX_MAP_IMAGE_SIZE}",
            map_image_png.len()
        )));
    }
    Ok(())
}

/// Validate decompressed frame commands count.
pub fn validate_frame_commands_count(count: usize) -> Result<(), ValidationError> {
    if count > MAX_COMMANDS_PER_FRAME {
        return Err(ValidationError(format!("too many draw commands: {count} > {MAX_COMMANDS_PER_FRAME}")));
    }
    Ok(())
}
