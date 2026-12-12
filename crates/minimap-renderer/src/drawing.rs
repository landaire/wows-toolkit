use std::borrow::Cow;
use std::collections::HashMap;

use ab_glyph::Font;
use ab_glyph::FontArc;
use ab_glyph::PxScale;
use ab_glyph::ScaleFont;
use image::Rgb;
use image::RgbImage;
use image::RgbaImage;
use tiny_skia::BlendMode;
use tiny_skia::FillRule;
use tiny_skia::FilterQuality;
use tiny_skia::LineCap;
use tiny_skia::LineJoin;
use tiny_skia::Paint;
use tiny_skia::PathBuilder;
use tiny_skia::Pixmap;
use tiny_skia::PixmapPaint;
use tiny_skia::Stroke;
use tiny_skia::StrokeDash;
use tiny_skia::Transform;

use std::sync::Arc;

use crate::STATS_PANEL_WIDTH;
use crate::activity_feed as feed;
use crate::activity_feed::FeedIcon;
use crate::activity_feed::FlowItem;
use crate::activity_feed::FlowLayout;
use crate::activity_feed::PlacedContent;
use crate::activity_feed::RowExtent;
use crate::assets::GameFonts;
use crate::render_scale::RenderScale;
use crate::surface::Surface;

use crate::SHIP_ICON_OUTLINE_THICKNESS;

use crate::draw_command::ActivityFeedEntry;
use crate::draw_command::ActivityFeedKind;
use crate::draw_command::AnnotationShape;
use crate::draw_command::CAMERA_DIRECTION_ALPHA;
use crate::draw_command::CameraDirectionWedge;
use crate::draw_command::ChargeCount;
use crate::draw_command::ChatEntry;
use crate::draw_command::DrawCommand;
use crate::draw_command::FontHint;
use crate::draw_command::HitPoints;
use crate::draw_command::KillFeedEntry;
use crate::draw_command::LabelAnchor;
use crate::draw_command::RenderTarget;
use crate::draw_command::RosterBadge;
use crate::draw_command::RosterRow;
use crate::draw_command::RosterSide;
use crate::draw_command::RowShade;
use crate::draw_command::SharedText;
use crate::draw_command::ShipVisibility;
use crate::draw_command::timer_countdown;
use crate::panel_math::roster;
use crate::transition;
use crate::transition::AnimationClock;
use crate::transition::Fade;
use wows_replays::types::ElapsedClock;
use wows_replays::types::TimeRemaining;
use wt_translations::DefaultTextResolver;
use wt_translations::TextResolver;
use wt_translations::TranslatableText;

// ── Pixmap conversion helpers ──────────────────────────────────────────────

/// Convert an RGB image (no alpha) to a tiny-skia Pixmap (opaque RGBA, premultiplied).
fn rgb_to_pixmap(img: &RgbImage) -> Pixmap {
    let w = img.width();
    let h = img.height();
    let mut pm = Pixmap::new(w, h).expect("failed to create pixmap");
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            let px = img.get_pixel(x, y).0;
            let idx = (y * w + x) as usize * 4;
            data[idx] = px[0];
            data[idx + 1] = px[1];
            data[idx + 2] = px[2];
            data[idx + 3] = 255;
        }
    }
    pm
}

/// Convert a tiny-skia Pixmap (premultiplied RGBA) back to an RGB image.
fn pixmap_to_rgb(pm: &Pixmap) -> RgbImage {
    let mut rgb = Vec::with_capacity(pm.data().len() / 4 * 3);
    for pixel in pm.data().as_chunks::<4>().0 {
        rgb.extend_from_slice(&unpremultiplied(pixel));
    }

    RgbImage::from_raw(pm.width(), pm.height(), rgb).expect("a pixmap holds width times height pixels")
}

/// Writes a tiny-skia Pixmap over `out` as tightly packed opaque BGRA rows, with the colours
/// [`pixmap_to_rgb`] gives it.
fn pixmap_to_bgra(pm: &Pixmap, out: &mut Vec<u8>) {
    out.clear();
    out.reserve(pm.data().len());
    for pixel in pm.data().as_chunks::<4>().0 {
        let [red, green, blue] = unpremultiplied(pixel);
        out.extend_from_slice(&[blue, green, red, u8::MAX]);
    }
}

/// One premultiplied RGBA pixel's colour with its alpha divided back out.
fn unpremultiplied(pixel: &[u8; 4]) -> [u8; 3] {
    // The canvas is opaque almost everywhere, where there is nothing to divide out.
    if pixel[3] == u8::MAX {
        return [pixel[0], pixel[1], pixel[2]];
    }
    let a = pixel[3] as f32 / 255.0;
    if a > 0.001 {
        [
            (pixel[0] as f32 / a).min(255.0) as u8,
            (pixel[1] as f32 / a).min(255.0) as u8,
            (pixel[2] as f32 / a).min(255.0) as u8,
        ]
    } else {
        [0, 0, 0]
    }
}

/// Convert an RGBA image to a tiny-skia Pixmap (premultiplied alpha).
///
/// `None` for an image with no pixels, which is what an asset that failed to
/// load leaves behind: a frame missing one icon is worth more than a panic in
/// whatever thread is drawing it.
fn rgba_to_pixmap(img: &RgbaImage) -> Option<Pixmap> {
    let w = img.width();
    let h = img.height();
    let mut pm = Pixmap::new(w, h)?;
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            let px = img.get_pixel(x, y).0;
            let idx = (y * w + x) as usize * 4;
            let a = px[3] as f32 / 255.0;
            // Premultiply
            data[idx] = (px[0] as f32 * a) as u8;
            data[idx + 1] = (px[1] as f32 * a) as u8;
            data[idx + 2] = (px[2] as f32 * a) as u8;
            data[idx + 3] = px[3];
        }
    }
    Some(pm)
}

// ── Paint helpers ──────────────────────────────────────────────────────────

/// Create a solid-color paint with the given RGBA values.
fn solid_paint(r: u8, g: u8, b: u8, a: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, a);
    paint.anti_alias = true;
    paint
}

/// Create a solid-color paint from an [u8; 3] array with alpha.
fn color_paint(color: [u8; 3], alpha: f32) -> Paint<'static> {
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
    solid_paint(color[0], color[1], color[2], a)
}

// ── Text rendering directly onto Pixmap ────────────────────────────────────

/// Draw anti-aliased text onto a surface at (x, y) with the given color.
///
/// Uses ab_glyph's per-pixel coverage callback for proper anti-aliasing.
/// Coordinates are in canvas pixels (x = left edge, y = top edge of text); the
/// glyphs are outlined at the surface's scale, so they stay sharp on a larger
/// frame rather than being enlarged.
fn draw_text(pm: &mut Surface, color: [u8; 3], x: i32, y: i32, scale: PxScale, font: &impl Font, text: &str) {
    let factor = pm.scale().factor();
    let scale = PxScale { x: scale.x * factor, y: scale.y * factor };
    let scaled = font.as_scaled(scale);
    let (left, top) = pm.origin();
    let mut cursor_x = (x - left) as f32 * factor;
    let baseline_y = (y - top) as f32 * factor + scaled.ascent();
    let pixels = pm.pixels_mut();
    let w = pixels.width() as i32;
    let h = pixels.height() as i32;
    let data = pixels.data_mut();

    let mut last_glyph_id = None;
    for c in text.chars() {
        let glyph_id = scaled.glyph_id(c);
        if let Some(last) = last_glyph_id {
            cursor_x += scaled.kern(last, glyph_id);
        }
        let glyph = glyph_id.with_scale_and_position(scale, ab_glyph::point(cursor_x, baseline_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = gx as i32 + bounds.min.x as i32;
                let py = gy as i32 + bounds.min.y as i32;
                if px < 0 || px >= w || py < 0 || py >= h {
                    return;
                }
                let cov = coverage.clamp(0.0, 1.0);
                if cov < 0.01 {
                    return;
                }
                let idx = (py as usize * w as usize + px as usize) * 4;
                // Read existing premultiplied pixel
                let bg_r = data[idx] as f32;
                let bg_g = data[idx + 1] as f32;
                let bg_b = data[idx + 2] as f32;
                let bg_a = data[idx + 3] as f32;
                // Source color (premultiplied by coverage)
                let src_r = color[0] as f32 * cov;
                let src_g = color[1] as f32 * cov;
                let src_b = color[2] as f32 * cov;
                let src_a = 255.0 * cov;
                // Source-over compositing
                let inv_a = 1.0 - cov;
                data[idx] = (src_r + bg_r * inv_a).min(255.0) as u8;
                data[idx + 1] = (src_g + bg_g * inv_a).min(255.0) as u8;
                data[idx + 2] = (src_b + bg_b * inv_a).min(255.0) as u8;
                data[idx + 3] = (src_a + bg_a * inv_a).min(255.0) as u8;
            });
        }
        cursor_x += scaled.h_advance(glyph_id);
        last_glyph_id = Some(glyph_id);
    }
}

/// Measure the width and height of text at the given scale.
fn text_size(scale: PxScale, font: &impl Font, text: &str) -> (u32, u32) {
    let scaled = font.as_scaled(scale);
    let mut w = 0.0f32;
    let mut last_glyph_id = None;
    for c in text.chars() {
        let glyph_id = scaled.glyph_id(c);
        if let Some(last) = last_glyph_id {
            w += scaled.kern(last, glyph_id);
        }
        w += scaled.h_advance(glyph_id);
        last_glyph_id = Some(glyph_id);
    }
    let h = scaled.ascent() - scaled.descent();
    (w.ceil() as u32, h.ceil() as u32)
}

/// Draw text with a shadow (black offset by +1,+1).
fn draw_text_shadow(pm: &mut Surface, color: [u8; 3], x: i32, y: i32, scale: PxScale, font: &impl Font, text: &str) {
    draw_text(pm, [0, 0, 0], x + 1, y + 1, scale, font, text);
    draw_text(pm, color, x, y, scale, font, text);
}

/// Draw text ringed in black or white, whichever stands out from `color`, as
/// the egui renderer outlines a measurement's figures.
fn draw_outlined_text(pm: &mut Surface, color: [u8; 3], x: i32, y: i32, scale: PxScale, font: &impl Font, text: &str) {
    let luma = 0.299 * f32::from(color[0]) + 0.587 * f32::from(color[1]) + 0.114 * f32::from(color[2]);
    let outline = if luma > 128.0 { [0, 0, 0] } else { [255, 255, 255] };
    let reach = (scale.y * 0.1).clamp(1.0, 3.0).round() as i32;
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
        draw_text(pm, outline, x + dx * reach, y + dy * reach, scale, font, text);
    }
    draw_text(pm, color, x, y, scale, font, text);
}

// ── Drawing primitives ─────────────────────────────────────────────────────

/// Draw an anti-aliased line.
fn draw_line(pm: &mut Surface, x1: f32, y1: f32, x2: f32, y2: f32, color: [u8; 3], alpha: f32, width: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(x1, y1);
    pb.line_to(x2, y2);
    let Some(path) = pb.finish() else { return };
    let paint = color_paint(color, alpha);
    let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, miter_limit: 4.0, dash: None };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity());
}

/// Stroke or fill a run of points, closing it first when it is a polygon.
///
/// A width in map space rather than on screen: a reader drew the line over
/// the map, so it belongs to the map and thickens with it, unlike the
/// renderer's own strokes.
fn draw_run(pm: &mut Surface, points: &[(f32, f32)], closed: bool, filled: bool, color: [u8; 4], width: f32) {
    if points.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(points[0].0, points[0].1);
    for point in &points[1..] {
        pb.line_to(point.0, point.1);
    }
    if closed {
        pb.close();
    }
    let Some(path) = pb.finish() else { return };

    let rgb = [color[0], color[1], color[2]];
    let alpha = color[3] as f32 / 255.0;
    let paint = color_paint(rgb, alpha);
    if filled {
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity());
        return;
    }
    let stroke = Stroke {
        width: width.max(0.1),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
        dash: None,
    };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity());
}

/// Draw an anti-aliased filled circle.
fn draw_filled_circle(pm: &mut Surface, cx: f32, cy: f32, radius: f32, color: [u8; 3], alpha: f32) {
    let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let paint = color_paint(color, alpha);
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity());
}

/// Draw an anti-aliased circle outline.
fn draw_circle_outline(pm: &mut Surface, cx: f32, cy: f32, radius: f32, color: [u8; 3], alpha: f32, width: f32) {
    let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let paint = color_paint(color, alpha);
    let stroke = Stroke { width, line_cap: LineCap::Butt, line_join: LineJoin::Miter, miter_limit: 4.0, dash: None };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity());
}

/// Draw an anti-aliased dashed circle outline.
fn draw_dashed_circle(pm: &mut Surface, cx: f32, cy: f32, radius: f32, color: [u8; 3], alpha: f32, width: f32) {
    let Some(path) = PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let paint = color_paint(color, alpha);
    // Dash pattern: 8px on, 8px off
    let dash = StrokeDash::new(vec![8.0, 8.0], 0.0);
    let stroke = Stroke { width, line_cap: LineCap::Butt, line_join: LineJoin::Miter, miter_limit: 4.0, dash };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity());
}

/// Draw a filled rectangle.
fn draw_filled_rect(pm: &mut Surface, x: f32, y: f32, w: f32, h: f32, color: [u8; 3], alpha: f32) {
    let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) else {
        return;
    };
    let paint = color_paint(color, alpha);
    pm.fill_rect(rect, &paint, Transform::identity());
}

fn draw_rounded_rect(pm: &mut Surface, x: f32, y: f32, w: f32, h: f32, radius: f32, color: [u8; 3], alpha: f32) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    let Some(path) = pb.finish() else {
        return;
    };
    let paint = color_paint(color, alpha);
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity());
}

// ── Composite drawing functions ────────────────────────────────────────────

/// Draw a capture point zone: filled circle + progress pie + outline + label.
fn draw_capture_point(
    pm: &mut Surface,
    x: f32,
    y: f32,
    radius: f32,
    color: [u8; 3],
    alpha: f32,
    label: &str,
    progress: f32,
    invader_color: Option<[u8; 3]>,
    flag_icon: Option<&RgbaImage>,
    fonts: &GameFonts,
    scale: f32,
) {
    // Base filled circle with owner's color
    draw_filled_circle(pm, x, y, radius, color, alpha);

    // If capture in progress, draw a pie-slice fill in the invader's color
    if progress > 0.001
        && let Some(inv_color) = invader_color
    {
        let fill_alpha = alpha + 0.10;
        // Pie-slice from top (-PI/2), sweeping clockwise by progress * 2*PI
        let start_angle = -std::f32::consts::FRAC_PI_2;
        let sweep = progress * std::f32::consts::TAU;

        let mut pb = PathBuilder::new();
        pb.move_to(x, y);
        // Starting point on circle
        let sx = x + radius * (start_angle).cos();
        let sy = y + radius * (start_angle).sin();
        pb.line_to(sx, sy);

        // Approximate the arc with line segments (smooth enough at this scale)
        let steps = ((sweep / std::f32::consts::TAU) * 64.0).max(4.0) as i32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let angle = start_angle + sweep * t;
            let px = x + radius * angle.cos();
            let py = y + radius * angle.sin();
            pb.line_to(px, py);
        }
        pb.close();

        if let Some(path) = pb.finish() {
            let paint = color_paint(inv_color, fill_alpha);
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity());
        }
    }

    // Circle outline
    let outline_color = if let Some(ic) = invader_color
        && progress > 0.001
    {
        ic
    } else {
        color
    };
    draw_circle_outline(pm, x, y, radius, outline_color, 0.6, 2.0);

    // Centered label: icon for base-type, text for domination
    if let Some(icon) = flag_icon {
        draw_icon(pm, icon, x, y, scale);
    } else {
        let label_scale = fonts.scale(16.0 * scale);
        let (tw, th) = text_size(label_scale, &fonts.primary, label);
        let tx = x as i32 - tw as i32 / 2;
        let ty = y as i32 - th as i32 / 2;
        draw_text_shadow(pm, [255, 255, 255], tx, ty, label_scale, &fonts.primary, label);
    }
}

/// Draw player name and/or ship name labels centered above a ship icon.
fn draw_ship_labels(
    pm: &mut Surface,
    x: f32,
    y: f32,
    player_name: Option<&str>,
    ship_name: Option<&str>,
    name_color: Option<[u8; 3]>,
    fonts: &GameFonts,
    scale: f32,
) {
    let line_height = (12.0 * scale).round().max(1.0) as i32;
    let line_count = player_name.is_some() as i32 + ship_name.is_some() as i32;
    if line_count == 0 {
        return;
    }

    // Apply armament color to ship_name if shown, otherwise player_name
    let color_on_ship = ship_name.is_some();

    let x = x.round() as i32;
    let y = y.round() as i32;

    // Position lines above the icon (icon radius ~12px)
    let base_y = y - (14.0 * scale).round() as i32 - line_count * line_height;
    let mut cur_y = base_y;

    if let Some(name) = player_name {
        let (font, scale) = fonts.font_and_scale(name, 10.0 * scale);
        let color = if !color_on_ship { name_color.unwrap_or([255, 255, 255]) } else { [255, 255, 255] };
        let (w, _) = text_size(scale, font, name);
        let tx = x - w as i32 / 2;
        draw_text_shadow(pm, color, tx, cur_y, scale, font, name);
        cur_y += line_height;
    }
    if let Some(name) = ship_name {
        let (font, scale) = fonts.font_and_scale(name, 10.0 * scale);
        let color = name_color.unwrap_or([255, 255, 255]);
        let (w, _) = text_size(scale, font, name);
        let tx = x - w as i32 / 2;
        draw_text_shadow(pm, color, tx, cur_y, scale, font, name);
    }
}

/// Draw a health bar below a ship icon.
/// A ship's HP bar filled to `fill`, with the HP lost from there to `chunk`
/// drawn lighter.
fn draw_health_bar(
    pm: &mut Surface,
    x: f32,
    y: f32,
    fill: f32,
    chunk: f32,
    fill_color: [u8; 3],
    bg_color: [u8; 3],
    bg_alpha: f32,
    scale: f32,
) {
    let bar_w = 20.0 * scale;
    let bar_h = 3.0 * scale;
    let bar_x = x - bar_w / 2.0;
    let bar_y = y + 10.0 * scale;

    let fill_w = (fill.clamp(0.0, 1.0) * bar_w).round();
    let chunk_w = (chunk.clamp(0.0, 1.0) * bar_w).round().max(fill_w);

    // Background portion
    if chunk_w < bar_w {
        draw_filled_rect(pm, bar_x + chunk_w, bar_y, bar_w - chunk_w, bar_h, bg_color, bg_alpha);
    }
    if chunk_w > fill_w {
        draw_filled_rect(
            pm,
            bar_x + fill_w,
            bar_y,
            chunk_w - fill_w,
            bar_h,
            transition::CHUNK_RGB,
            transition::CHUNK_ALPHA,
        );
    }
    // Filled portion
    if fill_w > 0.0 {
        draw_filled_rect(pm, bar_x, bar_y, fill_w, bar_h, fill_color, 1.0);
    }
}

/// Draws what `paint` draws onto `pm` at `opacity`, as one layer, so shapes
/// and text that overlap fade together, as the egui backend fades each shape.
/// The layer covers only `bounds`, a canvas rectangle `[x, y, w, h]`; what is
/// drawn past it is left off.
fn draw_faded(pm: &mut Surface, opacity: f32, bounds: [f32; 4], paint: impl FnOnce(&mut Surface)) {
    if opacity <= 0.0 {
        return;
    }
    if opacity >= 1.0 {
        paint(pm);
        return;
    }
    let [x, y, w, h] = bounds;
    let (left, top) = (x.floor() as i32, y.floor() as i32);
    let (right, bottom) = ((x + w).ceil() as i32, (y + h).ceil() as i32);
    if right <= left || bottom <= top {
        return;
    }
    let Some(mut layer) = Surface::new_at(left, top, (right - left) as u32, (bottom - top) as u32, pm.scale()) else {
        return;
    };
    paint(&mut layer);

    let layer_paint = PixmapPaint { opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Nearest };
    pm.draw_surface(left, top, &layer, &layer_paint);
}

/// The icon a live ship is drawn with: its species' variant for its
/// visibility, else the species', else the generic one.
fn live_ship_icon<'a>(
    icons: &'a HashMap<String, ShipIcon>,
    species: Option<&str>,
    visibility: ShipVisibility,
    is_self: bool,
) -> Option<&'a ShipIcon> {
    let fallback_key = match (visibility, is_self) {
        (ShipVisibility::Visible, true) => "Auxiliary_self",
        (ShipVisibility::Visible, false) => "Auxiliary",
        (ShipVisibility::MinimapOnly | ShipVisibility::Undetected, _) => "Auxiliary_invisible",
    };
    let Some(species) = species else {
        return icons.get(fallback_key);
    };
    let variant_key = match (visibility, is_self) {
        (ShipVisibility::Visible, true) => format!("{species}_self"),
        (ShipVisibility::Visible, false) => species.to_owned(),
        (ShipVisibility::MinimapOnly | ShipVisibility::Undetected, _) => format!("{species}_invisible"),
    };

    icons.get(&variant_key).or_else(|| icons.get(species)).or_else(|| icons.get(fallback_key))
}

fn draw_submarine_status(
    pm: &mut Surface,
    x: f32,
    y: f32,
    battery: Option<f32>,
    depth_meters: f32,
    has_hp_bar: bool,
    fonts: &GameFonts,
    scale: f32,
) {
    if let Some(fraction) = battery {
        let bar_w = 20.0 * scale;
        let bar_h = 3.0 * scale;
        let bar_x = x - bar_w / 2.0;
        let bar_y = y + if has_hp_bar { 15.0 * scale } else { 10.0 * scale };
        draw_filled_rect(pm, bar_x, bar_y, bar_w, bar_h, [18, 32, 42], 0.9);
        let fill_w = (fraction.clamp(0.0, 1.0) * bar_w).round();
        if fill_w > 0.0 {
            draw_filled_rect(pm, bar_x, bar_y, fill_w, bar_h, [80, 210, 255], 1.0);
        }

        let bolt_x = bar_x - 5.0 * scale;
        let bolt_y = bar_y - 1.0 * scale;
        let color = [255, 220, 70];
        let width = (1.2 * scale).max(1.0);
        draw_line(pm, bolt_x, bolt_y, bolt_x + 3.0 * scale, bolt_y, color, 1.0, width);
        draw_line(pm, bolt_x + 3.0 * scale, bolt_y, bolt_x + 1.0 * scale, bolt_y + 3.0 * scale, color, 1.0, width);
        draw_line(
            pm,
            bolt_x + 1.0 * scale,
            bolt_y + 3.0 * scale,
            bolt_x + 4.0 * scale,
            bolt_y + 3.0 * scale,
            color,
            1.0,
            width,
        );
        draw_line(pm, bolt_x + 4.0 * scale, bolt_y + 3.0 * scale, bolt_x, bolt_y + 7.0 * scale, color, 1.0, width);
    }

    let text = format!("{depth_meters:.0} m");
    let (font, text_scale) = fonts.font_and_scale(&text, 9.0 * scale);
    draw_text_shadow(
        pm,
        [190, 235, 255],
        (x + 13.0 * scale).round() as i32,
        (y + 5.0 * scale).round() as i32,
        text_scale,
        font,
        &text,
    );
}

/// Draw a small HUD raster with yaw and optional team-color tinting.
#[allow(clippy::too_many_arguments)]
fn draw_raster_ship_icon(
    pm: &mut Surface,
    icon: &RgbaImage,
    x: f32,
    y: f32,
    yaw: f32,
    color: Option<[u8; 3]>,
    opacity: f32,
    scale: f32,
) {
    let iw = icon.width();
    let ih = icon.height();
    let cx = iw as f32 / 2.0;
    let cy = ih as f32 / 2.0;

    // Create a tinted copy of the icon as a Pixmap
    let mut icon_pm = Pixmap::new(iw, ih).expect("failed to create icon pixmap");
    let data = icon_pm.data_mut();
    for iy in 0..ih {
        for ix in 0..iw {
            let px = icon.get_pixel(ix, iy).0;
            let idx = (iy * iw + ix) as usize * 4;
            let a = px[3] as f32 / 255.0;
            if a < 0.01 {
                continue;
            }
            let (r, g, b) = if let Some(c) = color {
                // Tint: use luminance as intensity
                let luminance = (px[0] as f32 * 0.299 + px[1] as f32 * 0.587 + px[2] as f32 * 0.114) / 255.0;
                ((c[0] as f32 * luminance) as u8, (c[1] as f32 * luminance) as u8, (c[2] as f32 * luminance) as u8)
            } else {
                (px[0], px[1], px[2])
            };
            // Premultiply
            data[idx] = (r as f32 * a) as u8;
            data[idx + 1] = (g as f32 * a) as u8;
            data[idx + 2] = (b as f32 * a) as u8;
            data[idx + 3] = px[3];
        }
    }

    // The SVG icons point upward (north = -Y). In game coordinates,
    // yaw=0 means east and increases counter-clockwise.
    // Screen rotation: R = PI/2 - yaw, converted to degrees for tiny-skia.
    let angle_deg = (std::f32::consts::FRAC_PI_2 - yaw).to_degrees();

    // Grow about the destination, put the icon's centre on it, then rotate
    // around it. An icon grows with the map, as the egui renderer's does.
    let transform = Transform::from_scale(scale, scale)
        .post_translate(x - cx * scale, y - cy * scale)
        .post_rotate_at(angle_deg, x, y);

    let paint = PixmapPaint { opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };

    pm.draw_pixmap(0, 0, icon_pm.as_ref(), &paint, transform);
}

/// Draw a plane/consumable icon (pre-colored RGBA, no rotation).
fn draw_icon(pm: &mut Surface, icon: &RgbaImage, x: f32, y: f32, scale: f32) {
    let iw = icon.width();
    let ih = icon.height();
    let Some(icon_pm) = rgba_to_pixmap(icon) else { return };
    let transform =
        Transform::from_scale(scale, scale).post_translate(x - iw as f32 * scale / 2.0, y - ih as f32 * scale / 2.0);
    let paint = PixmapPaint { opacity: 1.0, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };
    pm.draw_pixmap(0, 0, icon_pm.as_ref(), &paint, transform);
}

/// Draw an icon centered on `(x, y)`, scaled so its wider side is `size`
/// pixels, at `opacity`.
fn draw_icon_sized(pm: &mut Surface, icon: &RgbaImage, x: f32, y: f32, size: f32, opacity: f32) {
    let side = icon.width().max(icon.height()).max(1) as f32;
    let Some(icon_pm) = rgba_to_pixmap(icon) else { return };
    let scale = size / side;
    let transform = Transform::from_scale(scale, scale)
        .post_translate(x - icon.width() as f32 * scale / 2.0, y - icon.height() as f32 * scale / 2.0);
    let paint = PixmapPaint { opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };
    pm.draw_pixmap(0, 0, icon_pm.as_ref(), &paint, transform);
}

/// Draw the team score bar at the top of the frame.
///
/// Two independent progress bars growing toward the center. Each bar represents
/// progress toward 1000 points. Team 0 (friendly) grows left→center,
/// team 1 (enemy) grows right→center.
fn draw_score_bar(
    pm: &mut Surface,
    team0_score: i32,
    team1_score: i32,
    team0_bar: f32,
    team1_bar: f32,
    team0_color: [u8; 3],
    team1_color: [u8; 3],
    max_score: i32,
    team0_timer: Option<&str>,
    team1_timer: Option<&str>,
    advantage_label: &str,
    advantage_team: i32,
    fonts: &GameFonts,
    map_width: u32,
) {
    let width = map_width as f32;
    let bar_height = crate::HUD_HEIGHT as f32;
    let max_score = max_score as f32;
    let half = width / 2.0;
    let center_gap = 2.0f32; // small gap between the two bars

    // Dark background for the entire bar area
    draw_filled_rect(pm, 0.0, 0.0, width, bar_height, [30, 30, 30], 0.8);

    // Team 0 progress: grows from left edge toward center
    let t0_frac = (team0_bar / max_score).clamp(0.0, 1.0);
    let t0_width = t0_frac * (half - center_gap);
    if t0_width > 0.0 {
        draw_filled_rect(pm, 0.0, 0.0, t0_width, bar_height, team0_color, 1.0);
    }

    // Team 1 progress: grows from right edge toward center
    let t1_frac = (team1_bar / max_score).clamp(0.0, 1.0);
    let t1_width = t1_frac * (half - center_gap);
    if t1_width > 0.0 {
        draw_filled_rect(pm, width - t1_width, 0.0, t1_width, bar_height, team1_color, 1.0);
    }

    let font = &fonts.primary;
    let timer_color: [u8; 3] = [200, 200, 200];
    let pill_pad_x = 4.0f32;
    let pill_pad_y = 1.0f32;
    let pill_margin = 2.0f32;
    let pill_radius = 3.0f32;
    let pill_color: [u8; 3] = [0, 0, 0];
    let pill_alpha = 0.55f32;

    let score_scale = fonts.scale(14.0);
    let timer_scale = fonts.scale(12.0);
    let advantage_scale = fonts.scale(11.0);

    let t0 = format!("{}", team0_score);
    let t1 = format!("{}", team1_score);
    let (t0w, t0h) = text_size(score_scale, font, &t0);
    let (t1w, _) = text_size(score_scale, font, &t1);

    let pill_h = (t0h as f32 + pill_pad_y * 2.0).min(bar_height - pill_margin * 2.0);
    let pill_y = (bar_height - pill_h) / 2.0;
    let text_y = pill_y as i32 + pill_pad_y as i32;

    // ── Measure team 0 pill width ──
    let mut t0_total_w = t0w as f32;
    if let Some(timer) = team0_timer {
        let (tw, _) = text_size(timer_scale, font, timer);
        t0_total_w += 4.0 + tw as f32;
    }
    if advantage_team == 0 && !advantage_label.is_empty() {
        let (aw, _) = text_size(advantage_scale, font, advantage_label);
        t0_total_w += 6.0 + aw as f32;
    }

    // ── Measure team 1 pill width ──
    let mut t1_total_w = t1w as f32;
    if let Some(timer) = team1_timer {
        let (tw, _) = text_size(timer_scale, font, timer);
        t1_total_w += 4.0 + tw as f32;
    }
    if advantage_team == 1 && !advantage_label.is_empty() {
        let (aw, _) = text_size(advantage_scale, font, advantage_label);
        t1_total_w += 6.0 + aw as f32;
    }

    // ── Draw team 0 pill background + text ──
    let t0_pill_x = 8.0 - pill_pad_x;
    draw_rounded_rect(
        pm,
        t0_pill_x,
        pill_y,
        t0_total_w + pill_pad_x * 2.0,
        pill_h,
        pill_radius,
        pill_color,
        pill_alpha,
    );

    let mut t0_cursor = 8i32;
    draw_text(pm, [255, 255, 255], t0_cursor, text_y, score_scale, font, &t0);
    t0_cursor += t0w as i32;
    if let Some(timer) = team0_timer {
        t0_cursor += 4;
        draw_text(pm, timer_color, t0_cursor, text_y + 1, timer_scale, font, timer);
        let (tw, _) = text_size(timer_scale, font, timer);
        t0_cursor += tw as i32;
    }
    if advantage_team == 0 && !advantage_label.is_empty() {
        t0_cursor += 6;
        draw_text(pm, [255, 255, 255], t0_cursor, text_y + 2, advantage_scale, font, advantage_label);
    }

    // ── Draw team 1 pill background + text ──
    let t1_pill_x = width - 8.0 - t1_total_w - pill_pad_x;
    draw_rounded_rect(
        pm,
        t1_pill_x,
        pill_y,
        t1_total_w + pill_pad_x * 2.0,
        pill_h,
        pill_radius,
        pill_color,
        pill_alpha,
    );

    // Team 1 draws right-to-left: [advantage] [timer] [score]
    let mut t1_cursor = (width - 8.0) as i32; // right edge of score
    // Score (rightmost)
    let t1_x = t1_cursor - t1w as i32;
    draw_text(pm, [255, 255, 255], t1_x, text_y, score_scale, font, &t1);
    t1_cursor = t1_x;
    // Timer (left of score)
    if let Some(timer) = team1_timer {
        let (tw, _) = text_size(timer_scale, font, timer);
        t1_cursor -= 4;
        let tx = t1_cursor - tw as i32;
        draw_text(pm, timer_color, tx, text_y + 1, timer_scale, font, timer);
        t1_cursor = tx;
    }
    // Advantage (leftmost)
    if advantage_team == 1 && !advantage_label.is_empty() {
        let (aw, _) = text_size(advantage_scale, font, advantage_label);
        t1_cursor -= 6;
        let ax = t1_cursor - aw as i32;
        draw_text(pm, [255, 255, 255], ax, text_y + 2, advantage_scale, font, advantage_label);
    }
}

/// Draw the game timer.
fn draw_timer(
    pm: &mut Surface,
    countdown: Option<TimeRemaining>,
    elapsed: ElapsedClock,
    fonts: &GameFonts,
    map_width: u32,
) {
    let font = &fonts.primary;
    let center_x = map_width as i32 / 2;
    let main_scale = fonts.scale(16.0);
    let small_scale = fonts.scale(11.0);

    if let Some(countdown) = countdown {
        // Show time remaining as main timer (centered)
        let remaining = countdown.shown_seconds();
        let r_mins = remaining / 60;
        let r_secs = remaining % 60;
        let remaining_text = format!("{:02}:{:02}", r_mins, r_secs);
        let (rw, _) = text_size(main_scale, font, &remaining_text);
        let rx = center_x - rw as i32 / 2;
        draw_text_shadow(pm, [255, 255, 255], rx, 2, main_scale, font, &remaining_text);

        // Show elapsed as smaller text below
        let e_mins = (elapsed.seconds() as i32) / 60;
        let e_secs = (elapsed.seconds() as i32) % 60;
        let elapsed_text = format!("+{:02}:{:02}", e_mins, e_secs);
        let (ew, _) = text_size(small_scale, font, &elapsed_text);
        let ex = center_x - ew as i32 / 2;
        draw_text_shadow(pm, [180, 180, 180], ex, 18, small_scale, font, &elapsed_text);
    } else {
        // Fallback: just show elapsed time centered (no timeLeft data yet)
        let mins = (elapsed.seconds() as i32) / 60;
        let secs = (elapsed.seconds() as i32) % 60;
        let text = format!("{:02}:{:02}", mins, secs);
        let (w, _) = text_size(main_scale, font, &text);
        let x = center_x - w as i32 / 2;
        draw_text_shadow(pm, [255, 255, 255], x, 2, main_scale, font, &text);
    }
}

fn draw_pre_battle_countdown(
    pm: &mut Surface,
    seconds: i64,
    fonts: &GameFonts,
    resolver: &dyn TextResolver,
    map_width: u32,
) {
    let text = format!("{}", seconds);
    let subtitle = resolver.resolve(&TranslatableText::PreBattleLabel);
    let glow_color: [u8; 3] = [255, 200, 50]; // gold
    draw_battle_result_overlay(pm, &text, Some(&subtitle), glow_color, true, fonts, map_width);
}

/// Map a DeathCause to the icon key used in the death_cause_icons HashMap.
///
/// Keys correspond to the base name portion of `icon_frag_{key}.png` files
/// in `gui/battle_hud/icon_frag/`.
fn death_cause_icon_key(
    cause: Option<&wows_replays::analyzer::decoder::Recognized<wows_replays::analyzer::decoder::DeathCause>>,
) -> &'static str {
    use wows_replays::analyzer::decoder::DeathCause;
    match cause.and_then(|cause| cause.known()) {
        Some(DeathCause::Artillery | DeathCause::ApShell | DeathCause::HeShell | DeathCause::CsShell) => "main_caliber",
        Some(DeathCause::Secondaries) => "atba",
        Some(DeathCause::Torpedo | DeathCause::AerialTorpedo) => "torpedo",
        Some(DeathCause::Fire) => "burning",
        Some(DeathCause::Flooding) => "flood",
        Some(DeathCause::DiveBomber) => "bomb",
        Some(DeathCause::SkipBombs) => "skip",
        Some(DeathCause::AerialRocket) => "rocket",
        Some(DeathCause::Detonation) => "detonate",
        Some(DeathCause::Ramming) => "ram",
        Some(DeathCause::DepthCharge | DeathCause::AerialDepthCharge) => "depthbomb",
        Some(DeathCause::Missile) => "missile",
        _ => "main_caliber",
    }
}

/// Draw rich kill feed entries in the top-right corner.
///
/// Layout per line (right-aligned):
/// `KILLER_NAME [icon] ship_name  [cause]  VICTIM_NAME [icon] ship_name`
fn draw_kill_feed(
    pm: &mut Surface,
    entries: &[KillFeedEntry],
    fonts: &GameFonts,
    ship_icons: &HashMap<String, ShipIcon>,
    death_cause_icons: &HashMap<String, RgbaImage>,
    right_edge: u32,
    arrival: Option<crate::draw_command::KillFeedArrival>,
    clock: Option<AnimationClock>,
) {
    // How far right a new entry starts before it slides into place.
    const SLIDE_IN: f32 = 24.0;

    let default_font = &fonts.primary;
    let default_name_scale = fonts.scale(12.0);
    let line_height = 20i32;
    let right_margin = 4i32;
    let icon_size = crate::ICON_SIZE as i32;
    let cause_icon_size = icon_size;
    let gap = 2i32; // gap between elements
    // `right_edge` is the canvas x at which entries align flush right.
    // Callers pass the minimap's right edge so the feed stays inside the map
    // area when team rosters reserve a right-side gutter.
    let width = right_edge as i32;

    let (_, text_h) = text_size(default_name_scale, default_font, "Ag");
    let text_h = text_h as i32;

    let shown = entries.len().min(5);
    let eased = arrival.map(|arrival| (arrival, transition::eased(clock, arrival.at, transition::SETTLE)));
    for (i, entry) in entries.iter().take(5).enumerate() {
        let (dx, dy, opacity) = match eased {
            Some((arrival, eased)) if eased < 1.0 => {
                if i >= shown.saturating_sub(arrival.added as usize) {
                    (SLIDE_IN * (1.0 - eased), 0.0, eased)
                } else {
                    (0.0, (arrival.moved_up as i32 * line_height) as f32 * (1.0 - eased), 1.0)
                }
            }
            _ => (0.0, 0.0, 1.0),
        };
        let (dx, dy) = (dx.round() as i32, dy.round() as i32);
        let y = crate::HUD_HEIGHT as i32 + i as i32 * line_height + dy;
        let icon_y = y + (text_h - icon_size) / 2;
        let strip = [0.0, (y - 2) as f32, width as f32 + SLIDE_IN + 2.0, (line_height + 4) as f32];
        draw_faded(pm, opacity, strip, |pm| {
            // Get death cause icon key
            let cause_key = death_cause_icon_key(entry.cause.as_ref());
            let has_cause_icon = death_cause_icons.contains_key(cause_key);
            let cause_w = if has_cause_icon { cause_icon_size } else { 0 } as u32;

            // Pick appropriate fonts for each text segment
            let killer_name = entry.killer_name.as_deref().unwrap_or("");
            let (killer_name_font, killer_name_scale) = fonts.font_and_scale(killer_name, 12.0);
            let (victim_name_font, victim_name_scale) = fonts.font_and_scale(&entry.victim_name, 12.0);
            let killer_ship = entry.killer_ship_name.as_deref().unwrap_or("");
            let victim_ship = entry.victim_ship_name.as_deref().unwrap_or("");
            let (killer_ship_font, killer_ship_scale) = fonts.font_and_scale(killer_ship, 12.0);
            let (victim_ship_font, victim_ship_scale) = fonts.font_and_scale(victim_ship, 12.0);

            // Measure all text segments
            let (killer_name_w, _) = text_size(killer_name_scale, killer_name_font, killer_name);
            let (killer_ship_w, _) = if !killer_ship.is_empty() {
                text_size(killer_ship_scale, killer_ship_font, killer_ship)
            } else {
                (0, 0)
            };
            let (victim_name_w, _) = text_size(victim_name_scale, victim_name_font, &entry.victim_name);
            let (victim_ship_w, _) = if !victim_ship.is_empty() {
                text_size(victim_ship_scale, victim_ship_font, victim_ship)
            } else {
                (0, 0)
            };

            // Determine if we have icons
            let has_killer_icon =
                entry.killer_species.is_some() && ship_icons.contains_key(entry.killer_species.as_deref().unwrap());
            let has_victim_icon =
                entry.victim_species.is_some() && ship_icons.contains_key(entry.victim_species.as_deref().unwrap());

            // Total width calculation:
            // killer_name [gap icon gap] killer_ship gap cause gap victim_name [gap icon gap] victim_ship
            let mut total_w = killer_name_w as i32;
            if has_killer_icon {
                total_w += gap + icon_size + gap;
            } else if killer_ship_w > 0 {
                total_w += gap;
            }
            if killer_ship_w > 0 {
                total_w += killer_ship_w as i32;
            }
            total_w += gap * 2 + cause_w as i32 + gap * 2;
            total_w += victim_name_w as i32;
            if has_victim_icon {
                total_w += gap + icon_size + gap;
            } else if victim_ship_w > 0 {
                total_w += gap;
            }
            if victim_ship_w > 0 {
                total_w += victim_ship_w as i32;
            }

            // Draw a semi-transparent background for readability
            let bg_x = (width - total_w - right_margin * 2 + dx) as f32;
            let bg_y = y as f32 - 1.0;
            draw_filled_rect(pm, bg_x, bg_y, (total_w + right_margin * 2) as f32, (line_height) as f32, [0, 0, 0], 0.5);

            let mut x = width - total_w - right_margin + dx;

            // Killer name (team-colored)
            draw_text_shadow(pm, entry.killer_color, x, y, killer_name_scale, killer_name_font, killer_name);
            x += killer_name_w as i32;

            // Killer ship icon (friendly=left, enemy=right)
            if has_killer_icon {
                x += gap;
                let icon = &ship_icons[entry.killer_species.as_deref().unwrap()];
                draw_kill_feed_icon(
                    pm,
                    icon.raster(),
                    x,
                    icon_y,
                    icon_size,
                    entry.killer_color,
                    !entry.killer_is_friendly,
                );
                x += icon_size + gap;
            } else if killer_ship_w > 0 {
                x += gap;
            }

            // Killer ship name
            if killer_ship_w > 0 {
                draw_text_shadow(pm, entry.killer_color, x, y, killer_ship_scale, killer_ship_font, killer_ship);
                x += killer_ship_w as i32;
            }

            // Death cause icon (or fallback gap)
            x += gap * 2;
            if let Some(cause_icon) = death_cause_icons.get(cause_key) {
                let cause_center_y = icon_y + cause_icon_size / 2;
                draw_icon(pm, cause_icon, (x + cause_icon_size / 2) as f32, cause_center_y as f32, 1.0);
            }
            x += cause_w as i32 + gap * 2;

            // Victim name (team-colored)
            draw_text_shadow(pm, entry.victim_color, x, y, victim_name_scale, victim_name_font, &entry.victim_name);
            x += victim_name_w as i32;

            // Victim ship icon (friendly=left, enemy=right)
            if has_victim_icon {
                x += gap;
                let icon = &ship_icons[entry.victim_species.as_deref().unwrap()];
                draw_kill_feed_icon(
                    pm,
                    icon.raster(),
                    x,
                    icon_y,
                    icon_size,
                    entry.victim_color,
                    !entry.victim_is_friendly,
                );
                x += icon_size + gap;
            } else if victim_ship_w > 0 {
                x += gap;
            }

            // Victim ship name
            if victim_ship_w > 0 {
                draw_text_shadow(pm, entry.victim_color, x, y, victim_ship_scale, victim_ship_font, victim_ship);
            }
        });
    }
}

/// Draw a small ship icon for the kill feed, tinted with team color.
/// If `flip` is true, the icon faces left (horizontally mirrored).
fn draw_kill_feed_icon(pm: &mut Surface, icon: &RgbaImage, x: i32, y: i32, size: i32, color: [u8; 3], flip: bool) {
    let iw = icon.width();
    let ih = icon.height();
    let scale = size as f32 / iw.max(ih) as f32;

    // Create a tinted icon pixmap
    let mut icon_pm = Pixmap::new(iw, ih).expect("failed to create icon pixmap");
    let data = icon_pm.data_mut();
    for iy in 0..ih {
        for ix in 0..iw {
            let px = icon.get_pixel(ix, iy).0;
            let idx = (iy * iw + ix) as usize * 4;
            let a = px[3] as f32 / 255.0;
            if a < 0.01 {
                continue;
            }
            let luminance = (px[0] as f32 * 0.299 + px[1] as f32 * 0.587 + px[2] as f32 * 0.114) / 255.0;
            let r = (color[0] as f32 * luminance) as u8;
            let g = (color[1] as f32 * luminance) as u8;
            let b = (color[2] as f32 * luminance) as u8;
            // Premultiply
            data[idx] = (r as f32 * a) as u8;
            data[idx + 1] = (g as f32 * a) as u8;
            data[idx + 2] = (b as f32 * a) as u8;
            data[idx + 3] = px[3];
        }
    }

    // The ship icons point up (north). For kill feed we want them pointing
    // right (victim) or left (killer). Rotate 90° CW for right, 90° CCW for left.
    let angle_deg = if flip { -90.0 } else { 90.0 };

    let cx = iw as f32 / 2.0;
    let cy = ih as f32 / 2.0;
    // Center the icon at (x + size/2, y + size/2) with scaling
    let dest_cx = x as f32 + size as f32 / 2.0;
    let dest_cy = y as f32 + size as f32 / 2.0;

    let transform = Transform::from_translate(dest_cx - cx * scale, dest_cy - cy * scale)
        .pre_scale(scale, scale)
        .post_rotate_at(angle_deg, dest_cx, dest_cy);

    let paint = PixmapPaint { opacity: 1.0, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Bilinear };

    pm.draw_pixmap(0, 0, icon_pm.as_ref(), &paint, transform);
}

/// Word-wrap text to fit within `max_width` pixels, breaking on word boundaries.
///
/// Returns a vector of lines. Each line fits within `max_width` when rendered at `scale`.
fn word_wrap(text: &str, max_width: u32, scale: PxScale, font: &impl Font) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current_line = String::new();

    for word in text.split_whitespace() {
        if current_line.is_empty() {
            // First word on the line — force-break if it alone exceeds max_width
            let (w, _) = text_size(scale, font, word);
            if w > max_width {
                force_break_word(word, max_width, scale, font, &mut lines);
                current_line = lines.pop().unwrap_or_default();
            } else {
                current_line = word.to_string();
            }
        } else {
            let candidate = format!("{} {}", current_line, word);
            let (w, _) = text_size(scale, font, &candidate);
            if w > max_width {
                // Push the current line and start a new one
                lines.push(current_line);
                // The new word itself might also be too wide
                let (ww, _) = text_size(scale, font, word);
                if ww > max_width {
                    force_break_word(word, max_width, scale, font, &mut lines);
                    current_line = lines.pop().unwrap_or_default();
                } else {
                    current_line = word.to_string();
                }
            } else {
                current_line = candidate;
            }
        }
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Break a single word into lines that each fit within `max_width`.
/// Completed lines are pushed to `lines`; the last (possibly partial) segment
/// is also pushed so the caller can pop it to continue accumulating.
fn force_break_word(word: &str, max_width: u32, scale: PxScale, font: &impl Font, lines: &mut Vec<String>) {
    let mut segment = String::new();
    for ch in word.chars() {
        let candidate = format!("{}{}", segment, ch);
        let (w, _) = text_size(scale, font, &candidate);
        if w > max_width && !segment.is_empty() {
            lines.push(segment);
            segment = ch.to_string();
        } else {
            segment = candidate;
        }
    }
    if !segment.is_empty() {
        lines.push(segment);
    }
}

/// Truncate `text` with ellipsis so it fits within `max_width` pixels.
/// Returns the original string if it already fits.
fn truncate_to_fit(text: &str, max_width: u32, scale: PxScale, font: &impl Font) -> String {
    let (w, _) = text_size(scale, font, text);
    if w <= max_width {
        return text.to_string();
    }
    let ellipsis = "..";
    let (ew, _) = text_size(scale, font, ellipsis);
    if ew >= max_width {
        return ellipsis.to_string();
    }
    let target = max_width - ew;
    let mut truncated = String::new();
    for ch in text.chars() {
        let candidate = format!("{}{}", truncated, ch);
        let (cw, _) = text_size(scale, font, &candidate);
        if cw > target {
            break;
        }
        truncated = candidate;
    }
    format!("{}{}", truncated, ellipsis)
}

/// Text style of a run in the activity feed.
#[derive(Clone, Copy)]
struct FeedStyle<'f> {
    font: &'f FontArc,
    scale: PxScale,
    color: [u8; 3],
}

struct FeedRowLayout<'e, 'f> {
    header: FlowLayout<'e, FeedStyle<'f>, FeedIcon<'e>>,
    message: Option<FlowLayout<'e, FeedStyle<'f>, FeedIcon<'e>>>,
}

impl FeedRowLayout<'_, '_> {
    fn height(&self) -> f32 {
        feed::row_height(self.header.lines, self.message.as_ref().map(|message| message.lines))
    }
}

/// Icons and fonts the activity feed draws with.
struct FeedAssets<'a> {
    fonts: &'a GameFonts,
    ship_icons: &'a HashMap<String, ShipIcon>,
    death_cause_icons: &'a HashMap<String, RgbaImage>,
}

impl<'a> FeedAssets<'a> {
    fn icon(&self, icon: &FeedIcon<'_>) -> Option<&'a RgbaImage> {
        match icon {
            FeedIcon::KillShip { species, .. } | FeedIcon::ChatShip { species, .. } => {
                self.ship_icons.get(*species).map(ShipIcon::raster)
            }
            FeedIcon::DeathCause(kill) => self.death_cause_icons.get(death_cause_icon_key(kill.cause.as_ref())),
        }
    }

    fn layout_row<'e>(&self, entry: &'e ActivityFeedEntry, inner_w: f32) -> FeedRowLayout<'e, 'a> {
        let fonts = self.fonts;
        let measure = |style: FeedStyle<'_>, text: &str| text_size(style.scale, style.font, text).0 as f32;

        let header_items = feed::header_items(
            &entry.kind,
            feed::ICON_SIZE,
            |text, color| {
                let (font, scale) = fonts.font_and_scale(text, feed::NAME_FONT_SIZE);
                FeedStyle { font, scale, color }
            },
            |icon| self.icon(icon).is_some(),
        );
        let header = feed::flow(&header_items, inner_w, feed::ITEM_GAP, measure);

        let message = match &entry.kind {
            ActivityFeedKind::Chat(chat) => {
                let font = match chat.font_hint {
                    FontHint::Primary => &fonts.primary,
                    FontHint::Fallback(idx) => fonts.fallbacks.get(idx).unwrap_or(&fonts.primary),
                };
                let style = FeedStyle { font, scale: fonts.scale(feed::MESSAGE_FONT_SIZE), color: chat.message_color };
                let items: [FlowItem<'e, FeedStyle<'a>, FeedIcon<'e>>; 1] =
                    [FlowItem::Text { text: Cow::Borrowed(&chat.message), style }];
                Some(feed::flow(&items, inner_w, feed::ITEM_GAP, measure))
            }
            ActivityFeedKind::Kill(_) => None,
        };

        FeedRowLayout { header, message }
    }

    fn draw_row(&self, pm: &mut Surface, layout: &FeedRowLayout<'_, '_>, shade: RowShade, top: f32, width: f32) {
        if shade == RowShade::Banded {
            draw_filled_rect(
                pm,
                feed::BAND_INSET,
                top,
                width - 2.0 * feed::BAND_INSET,
                layout.height(),
                feed::BANDED_ROW_RGB,
                feed::BANDED_ROW_ALPHA,
            );
        }

        let lines_top = top + feed::ROW_PADDING;
        for piece in &layout.header.pieces {
            let x = feed::SIDE_PADDING + piece.x;
            let line_top = lines_top + piece.line as f32 * feed::NAME_LINE_HEIGHT;
            match &piece.content {
                PlacedContent::Text { text, style } => {
                    let (_, text_h) = text_size(style.scale, style.font, text);
                    let text_y = line_top + (feed::NAME_LINE_HEIGHT - text_h as f32) / 2.0;
                    draw_text_shadow(pm, style.color, x as i32, text_y as i32, style.scale, style.font, text);
                }
                PlacedContent::Icon { icon } => {
                    let Some(image) = self.icon(icon) else { continue };
                    let icon_y = line_top + (feed::NAME_LINE_HEIGHT - feed::ICON_SIZE) / 2.0;
                    let size = feed::ICON_SIZE as i32;
                    match *icon {
                        // Friendly ships face left, enemies right.
                        FeedIcon::KillShip { color, friendly, .. } => {
                            draw_kill_feed_icon(pm, image, x as i32, icon_y as i32, size, color, !friendly);
                        }
                        FeedIcon::ChatShip { color, .. } => {
                            draw_kill_feed_icon(pm, image, x as i32, icon_y as i32, size, color, false);
                        }
                        FeedIcon::DeathCause(_) => {
                            let half = feed::ICON_SIZE / 2.0;
                            draw_icon(pm, image, x + half, icon_y + half, 1.0);
                        }
                    }
                }
            }
        }

        let Some(message) = &layout.message else { return };
        let message_top = lines_top + layout.header.lines.max(1) as f32 * feed::NAME_LINE_HEIGHT;
        for piece in &message.pieces {
            let PlacedContent::Text { text, style } = &piece.content else { continue };
            let y = message_top + piece.line as f32 * feed::MESSAGE_LINE_HEIGHT;
            draw_text_shadow(
                pm,
                style.color,
                (feed::SIDE_PADDING + piece.x) as i32,
                y as i32,
                style.scale,
                style.font,
                text,
            );
        }
    }
}

/// Draw the stats panel's merged kill and chat feed.
fn draw_activity_feed(
    pm: &mut Surface,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    entries: &[ActivityFeedEntry],
    assets: &FeedAssets<'_>,
) {
    draw_filled_rect(pm, x as f32, y as f32, width as f32, height as f32, [24, 28, 36], 0.8);
    draw_line(pm, x as f32 + 4.0, y as f32, (x + width - 4) as f32, y as f32, [55, 60, 72], 0.6, 1.0);

    // Rows are drawn on a copy of the panel so ones sliding past its edges
    // are cut off there.
    let inset = feed::AREA_INSET;
    let area_h = height as f32 - 2.0 * inset;
    if width <= 0 || area_h <= 0.0 {
        return;
    }
    let Some(panel_rect) = tiny_skia::IntRect::from_xywh(x, y, width as u32, height as u32) else { return };
    let Some(mut panel) = pm.clone_rect(panel_rect) else { return };

    let inner_w = width as f32 - 2.0 * feed::SIDE_PADDING;
    let mut layouts: Vec<FeedRowLayout<'_, '_>> = Vec::new();
    let rows = feed::stack_rows(entries.len(), area_h, |index| {
        let entry = &entries[index];
        let layout = assets.layout_row(entry, inner_w);
        let height = layout.height();
        layouts.push(layout);
        RowExtent { height, reveal: entry.reveal }
    });

    for row in rows {
        let entry = &entries[row.index];
        // `stack_rows` asked for rows once each, newest first.
        let layout = &layouts[entries.len() - 1 - row.index];
        let top = inset + row.top;
        if row.opacity >= 1.0 {
            assets.draw_row(&mut panel, layout, entry.shade, top, width as f32);
            continue;
        }

        // A fading row is drawn on its own layer, then blended in. The layer
        // keeps the row's offset within a pixel so it lands where an opaque
        // row would.
        let layer_top = top.floor();
        let layer_h = (top - layer_top + layout.height()).ceil() as u32 + 1;
        let Some(mut layer) = Surface::new(width as u32, layer_h, pm.scale()) else { continue };
        assets.draw_row(&mut layer, layout, entry.shade, top - layer_top, width as f32);
        let paint =
            PixmapPaint { opacity: row.opacity, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Nearest };
        panel.draw_surface(0, layer_top as i32, &layer, &paint);
    }

    let paint = PixmapPaint { opacity: 1.0, blend_mode: BlendMode::Source, quality: FilterQuality::Nearest };
    pm.draw_surface(panel_rect.x(), panel_rect.y(), &panel, &paint);
}

/// Draw the chat overlay on the left side of the minimap.
///
/// Each entry shows:
///   Line 1: `[CLAN] PlayerName` (truncated to fit)
///   Line 2: `<ship_icon> ShipName:`
///   Line 3+: message text, word-wrapped
/// The whole thing sits in a semi-translucent dark box.
fn draw_chat_overlay(
    pm: &mut Surface,
    entries: &[ChatEntry],
    fonts: &GameFonts,
    ship_icons: &HashMap<String, ShipIcon>,
    y_offset: u32,
    x_offset: u32,
) {
    let font = &fonts.primary;
    if entries.is_empty() {
        return;
    }

    let minimap_w = crate::MINIMAP_SIZE;
    let max_box_width = (minimap_w / 4) as i32; // 1/4 of minimap = 192px
    let margin = 6i32;
    let inner_width = (max_box_width - margin * 2) as u32;
    let header_scale = fonts.scale(11.0);
    let msg_scale = fonts.scale(11.0);
    let line_height = 14i32;
    let entry_gap = 6i32;
    let icon_size = 12i32;

    // Pre-compute layout for each entry
    struct EntryLayout {
        /// Line 1: truncated "[CLAN] PlayerName"
        name_line: String,
        /// Color for clan tag portion (if present)
        clan_color: Option<[u8; 3]>,
        /// Length of clan tag prefix (including brackets and space), 0 if none
        clan_prefix_len: usize,
        /// Line 2: ship species key for icon + ship name
        ship_line: Option<String>,
        ship_species: Option<SharedText>,
        /// Message lines (word-wrapped)
        msg_lines: Vec<String>,
        total_height: i32,
    }

    let mut layouts: Vec<EntryLayout> = Vec::new();
    let mut total_height = margin; // top padding

    for entry in entries {
        // Line 1: "[CLAN] PlayerName" -- pick font based on player name
        let clan_prefix = if !entry.clan_tag.is_empty() { format!("[{}] ", entry.clan_tag) } else { String::new() };
        let full_name_line = format!("{}{}", clan_prefix, entry.player_name);
        let (name_font, name_font_scale) = fonts.font_and_scale(&entry.player_name, 11.0);
        let name_line = truncate_to_fit(&full_name_line, inner_width, name_font_scale, name_font);
        let clan_color =
            if !entry.clan_tag.is_empty() { Some(entry.clan_color.unwrap_or(entry.team_color)) } else { None };

        // Line 2: ship icon + ship name (if available)
        let has_ship_line = entry.ship_name.is_some();
        let ship_line = entry.ship_name.as_ref().map(|name| {
            let (sf, ss) = fonts.font_and_scale(name, 11.0);
            let icon_reserved = (icon_size + 2) as u32;
            let available = inner_width.saturating_sub(icon_reserved);
            truncate_to_fit(name, available, ss, sf)
        });

        // Message lines (word-wrapped), using the font selected by font_hint
        let msg_font = match entry.font_hint {
            FontHint::Primary => &fonts.primary,
            FontHint::Fallback(i) => fonts.fallbacks.get(i).unwrap_or(&fonts.primary),
        };
        let entry_msg_scale = fonts.scale_for_hint(11.0, entry.font_hint);
        let msg_lines = word_wrap(&entry.message, inner_width, entry_msg_scale, msg_font);

        let line_count = 1 + has_ship_line as i32 + msg_lines.len() as i32;
        let entry_height = line_count * line_height;

        total_height += entry_height + entry_gap;
        layouts.push(EntryLayout {
            name_line,
            clan_color,
            clan_prefix_len: clan_prefix.len(),
            ship_line,
            ship_species: entry.ship_species.clone(),
            msg_lines,
            total_height: entry_height,
        });
    }
    total_height -= entry_gap; // remove trailing gap
    total_height += margin; // bottom padding

    // Position: middle-left of the minimap area, shifted right by the
    // left-side roster gutter (if any) so chat stays inside the map.
    let box_x = x_offset as i32;
    let map_mid_y = y_offset as i32 + (minimap_w as i32) / 2;
    let box_y = map_mid_y - total_height / 2;

    // Find the overall max opacity for the background alpha
    let max_opacity = entries.iter().map(|e| e.opacity).fold(0.0f32, f32::max);

    // Draw semi-translucent background
    draw_filled_rect(
        pm,
        box_x as f32,
        box_y as f32,
        max_box_width as f32,
        total_height as f32,
        [0, 0, 0],
        0.35 * max_opacity,
    );

    // Draw each entry
    let mut cur_y = box_y + margin;
    for (entry, layout) in entries.iter().zip(layouts.iter()) {
        let opacity = entry.opacity;
        if opacity < 0.01 {
            cur_y += layout.total_height + entry_gap;
            continue;
        }

        let apply_opacity = |color: [u8; 3], op: f32| -> [u8; 3] {
            [(color[0] as f32 * op) as u8, (color[1] as f32 * op) as u8, (color[2] as f32 * op) as u8]
        };

        // Line 1: [CLAN] PlayerName
        let x = box_x + margin;
        if let Some(clan_rgb) = layout.clan_color {
            // Draw clan prefix in clan color, rest in team color
            let clan_text: String = layout.name_line.chars().take(layout.clan_prefix_len).collect();
            let name_text: String = layout.name_line.chars().skip(layout.clan_prefix_len).collect();
            let (cw, _) = text_size(header_scale, font, &clan_text);
            draw_text(pm, apply_opacity(clan_rgb, opacity), x, cur_y, header_scale, font, &clan_text);
            draw_text(
                pm,
                apply_opacity(entry.team_color, opacity),
                x + cw as i32,
                cur_y,
                header_scale,
                font,
                &name_text,
            );
        } else {
            draw_text(pm, apply_opacity(entry.team_color, opacity), x, cur_y, header_scale, font, &layout.name_line);
        }
        cur_y += line_height;

        // Line 2: ship icon + ship name
        if let Some(ref ship_name) = layout.ship_line {
            let mut sx = x;
            if let Some(species_key) = &layout.ship_species {
                if let Some(icon) = ship_icons.get(species_key.as_str()) {
                    let icon_y = cur_y + (line_height - icon_size) / 2;
                    draw_kill_feed_icon(
                        pm,
                        icon.raster(),
                        sx,
                        icon_y,
                        icon_size,
                        apply_opacity(entry.team_color, opacity),
                        false,
                    );
                }
                sx += icon_size + 2;
            }
            draw_text(pm, apply_opacity(entry.team_color, opacity), sx, cur_y, header_scale, font, ship_name);
            cur_y += line_height;
        }

        // Message lines (using font selected by font_hint)
        let msg_font: &FontArc = match entry.font_hint {
            FontHint::Primary => &fonts.primary,
            FontHint::Fallback(i) => fonts.fallbacks.get(i).unwrap_or(&fonts.primary),
        };
        let msg_color = apply_opacity(entry.message_color, opacity);
        for line in &layout.msg_lines {
            draw_text(pm, msg_color, box_x + margin, cur_y, msg_scale, msg_font, line);
            cur_y += line_height;
        }

        cur_y += entry_gap;
    }
}

/// Draw the 10x10 grid overlay with labels.
/// Draws the map's ten-by-ten grid and its row and column labels.
///
/// Lines and labels sit in map space, so they move and grow with the map when
/// it is zoomed; the stroke does not, which is what keeps a line one pixel
/// wide at every zoom. The egui renderer's grid behaves the same way.
fn draw_grid(pm: &mut Surface, viewport: MapViewport, fonts: &GameFonts) {
    let font = &fonts.primary;
    let cell = MINIMAP_SIZE as f32 / 10.0;
    let grid_color = [180, 180, 180];
    let alpha = 0.25f32;
    let label_scale = fonts.scale(11.0);

    for i in 1..10 {
        let offset = i as f32 * cell;
        draw_line(
            pm,
            viewport.x(offset),
            viewport.y(0.0),
            viewport.x(offset),
            viewport.y(MINIMAP_SIZE as f32),
            grid_color,
            alpha,
            1.0,
        );
        draw_line(
            pm,
            viewport.x(0.0),
            viewport.y(offset),
            viewport.x(MINIMAP_SIZE as f32),
            viewport.y(offset),
            grid_color,
            alpha,
            1.0,
        );
    }

    for i in 0..10 {
        let label = format!("{}", i + 1);
        let x = viewport.x(i as f32 * cell + cell / 2.0 - 3.0) as i32;
        let y = viewport.y(2.0) as i32;
        draw_text_shadow(pm, [255, 255, 255], x, y, label_scale, font, &label);
    }
    let labels_row = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'];
    for (i, &ch) in labels_row.iter().enumerate() {
        let label = ch.to_string();
        let x = viewport.x(3.0) as i32;
        let y = viewport.y(i as f32 * cell + cell / 2.0 - 5.0) as i32;
        draw_text_shadow(pm, [255, 255, 255], x, y, label_scale, font, &label);
    }
}

/// The drawn map at `viewport` and `scale`: the art resampled to the window,
/// with the grid over it.
///
/// Sampled through the viewport rather than cropped and resized, because the
/// window's edges do not fall on whole source pixels and a crop would have to
/// round them.
fn build_map_base(map: &RgbImage, viewport: MapViewport, scale: RenderScale, fonts: &GameFonts) -> Surface {
    let size = MINIMAP_SIZE;
    let width = drawn_map_width(viewport);
    let (pixel_width, pixel_height) = (scale.pixels(width), scale.pixels(size));
    let mut art = RgbImage::from_pixel(pixel_width, pixel_height, Rgb([30, 40, 60]));
    if viewport.is_whole_map() && scale == RenderScale::ONE {
        // The art is already drawn at the map's own size, so the whole map is
        // a copy. Resampling it would land on the same pixels at four times
        // the cost, and every preview and every exported frame pays this.
        for y in 0..size.min(map.height()) {
            for x in 0..size.min(map.width()) {
                art.put_pixel(x, y, *map.get_pixel(x, y));
            }
        }
    } else if map.width() > 0 && map.height() > 0 {
        // An output pixel's centre, in the canvas pixels `to_map` takes,
        // where a whole number is the centre of a canvas pixel.
        let factor = scale.factor();
        let canvas = |pixel: u32| (pixel as f32 + 0.5) / factor - 0.5;
        for y in 0..pixel_height {
            for x in 0..pixel_width {
                let (sx, sy) = viewport.to_map(canvas(x), canvas(y));
                art.put_pixel(x, y, sample_bilinear(map, sx, sy));
            }
        }
    }
    let mut base = Surface::from_pixels(rgb_to_pixmap(&art), width, size, scale);
    draw_grid(&mut base, viewport, fonts);
    base
}

/// How wide the drawn map is, in whole pixels.
///
/// A window wider than it is tall is drawn on a wider layer: the map it
/// shows is wider, not squeezed into the same square.
pub fn drawn_map_width(viewport: MapViewport) -> u32 {
    (viewport.drawn_width().round() as u32).max(1)
}

/// `image` at a fractional point, blended from the four pixels around it.
///
/// Zooming magnifies, so nearest sampling would show the map's own pixels as
/// squares. A point outside the image takes the nearest edge pixel, which
/// only happens on the half-pixel border.
fn sample_bilinear(image: &RgbImage, x: f32, y: f32) -> Rgb<u8> {
    let (width, height) = (image.width(), image.height());
    let clamp_x = |value: i64| value.clamp(0, width as i64 - 1) as u32;
    let clamp_y = |value: i64| value.clamp(0, height as i64 - 1) as u32;

    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let (x0, y0) = (x0 as i64, y0 as i64);

    let corners = [
        image.get_pixel(clamp_x(x0), clamp_y(y0)).0,
        image.get_pixel(clamp_x(x0 + 1), clamp_y(y0)).0,
        image.get_pixel(clamp_x(x0), clamp_y(y0 + 1)).0,
        image.get_pixel(clamp_x(x0 + 1), clamp_y(y0 + 1)).0,
    ];
    let weights = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];

    let mut out = [0u8; 3];
    for (channel, value) in out.iter_mut().enumerate() {
        let sum: f32 = corners.iter().zip(weights).map(|(corner, weight)| corner[channel] as f32 * weight).sum();
        *value = sum.round().clamp(0.0, 255.0) as u8;
    }
    Rgb(out)
}

/// Draw a large centered battle result text with a colored glow effect.
///
/// The glow is created by drawing the text multiple times at increasing offsets
/// with decreasing opacity in the glow color, creating a soft halo effect.
fn draw_battle_result_overlay(
    pm: &mut Surface,
    text: &str,
    subtitle: Option<&str>,
    glow_color: [u8; 3],
    subtitle_above: bool,
    fonts: &GameFonts,
    map_width: u32,
) {
    let font = &fonts.primary;
    let w = map_width;
    let h = pm.height();

    let font_height = w as f32 / 8.0;
    let scale = fonts.scale(font_height);
    let (tw, th) = text_size(scale, font, text);

    let sub_scale = fonts.scale(font_height / 4.0);
    let sub_height = subtitle.map(|s| text_size(sub_scale, font, s).1).unwrap_or(0);
    let gap = if subtitle.is_some() { 8 } else { 0 };
    let total_height = th + gap as u32 + sub_height;

    let x = (w as i32 - tw as i32) / 2;
    let center_y = (h as i32 - total_height as i32) / 2;

    // When subtitle is above, subtitle comes first then main text;
    // when below, main text comes first then subtitle.
    let (main_y, sub_y) = if subtitle_above {
        (center_y + sub_height as i32 + gap, center_y)
    } else {
        (center_y, center_y + th as i32 + gap)
    };

    // Dark shadow behind text for contrast, then colored glow, then white text
    let glow_layers: &[(i32, [u8; 3], f32)] = &[
        (8, [0, 0, 0], 0.15),
        (6, [0, 0, 0], 0.25),
        (4, glow_color, 0.30),
        (3, glow_color, 0.45),
        (2, glow_color, 0.60),
        (1, glow_color, 0.80),
    ];
    let offsets: &[(i32, i32)] = &[(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    for &(dist, color, opacity) in glow_layers {
        let c =
            [(color[0] as f32 * opacity) as u8, (color[1] as f32 * opacity) as u8, (color[2] as f32 * opacity) as u8];
        for &(dx, dy) in offsets {
            draw_text(pm, c, x + dx * dist, main_y + dy * dist, scale, font, text);
        }
    }
    draw_text(pm, [255, 255, 255], x, main_y, scale, font, text);

    // Subtitle
    if let Some(sub) = subtitle {
        let (sw, _) = text_size(sub_scale, font, sub);
        let sx = (w as i32 - sw as i32) / 2;
        // Subtle dark outline for readability
        for &(dx, dy) in offsets {
            draw_text(pm, [0, 0, 0], sx + dx * 2, sub_y + dy * 2, sub_scale, font, sub);
        }
        draw_text(pm, [200, 200, 200], sx, sub_y, sub_scale, font, sub);
    }
}

// ── Stats panel helpers ─────────────────────────────────────────────────────

/// Tint a silhouette image (alpha-masked) with a solid color.
fn tint_silhouette(img: &RgbaImage, color: [u8; 3]) -> RgbaImage {
    let mut out = img.clone();
    for px in out.pixels_mut() {
        let a = px.0[3];
        if a > 0 {
            px.0[0] = color[0];
            px.0[1] = color[1];
            px.0[2] = color[2];
            // Keep original alpha
        }
    }
    out
}

/// HP bar color lerp: soft green at full HP, lerped through amber to a muted
/// red. The previous gradient ran between pure primaries (`[0,255,0]` →
/// `[255,255,0]` → `[255,0,0]`) which read as eye-searing lime / sodium yellow
/// against the roster background; these stops desaturate the endpoints while
/// keeping the same semantic gradient.
fn hp_bar_color_lerp(fraction: f32) -> [u8; 3] {
    const GREEN: [f32; 3] = [85.0, 175.0, 110.0];
    const AMBER: [f32; 3] = [220.0, 195.0, 90.0];
    const RED: [f32; 3] = [215.0, 95.0, 85.0];
    let lerp = |a: [f32; 3], b: [f32; 3], t: f32| -> [u8; 3] {
        let t = t.clamp(0.0, 1.0);
        [(a[0] + (b[0] - a[0]) * t) as u8, (a[1] + (b[1] - a[1]) * t) as u8, (a[2] + (b[2] - a[2]) * t) as u8]
    };
    if fraction > 0.5 { lerp(AMBER, GREEN, (fraction - 0.5) / 0.5) } else { lerp(RED, AMBER, fraction / 0.5) }
}

/// Draw an RGBA image at a non-centered position (top-left corner).
fn draw_icon_at(pm: &mut Surface, icon: &RgbaImage, x: i32, y: i32) {
    let Some(icon_pm) = rgba_to_pixmap(icon) else { return };
    pm.draw_pixmap(x, y, icon_pm.as_ref(), &PixmapPaint::default(), Transform::identity());
}

/// Format a number with thousands separators (e.g. 12345 → "12,345").
fn format_number(n: i64) -> String {
    if n < 0 {
        return format!("-{}", format_number(-n));
    }
    let s = n.to_string();
    let mut result = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }
    result.chars().rev().collect()
}

/// Short display name for a ribbon variant (for the compact stats panel).
fn damage_label_color_rgb(label: &str) -> [u8; 3] {
    match label {
        "AP" => [255, 200, 80],
        "HE" => [255, 140, 50],
        "SAP" => [200, 180, 255],
        "MAIN" => [255, 200, 80],
        "SEC" => [255, 170, 60],
        "TORP" => [100, 200, 255],
        "FIRE" => [255, 120, 50],
        "FLOOD" => [80, 160, 255],
        "BOMB" => [220, 180, 100],
        "ROCKET" => [230, 150, 80],
        "DC" => [160, 200, 160],
        "RAM" => [200, 100, 100],
        "MISSILE" => [220, 130, 220],
        _ => [180, 180, 180],
    }
}

// ── Team roster rendering ──────────────────────────────────────────────────

/// What a team roster draws with besides the surface.
struct RosterAssets<'a> {
    fonts: &'a GameFonts,
    ship_icons: &'a HashMap<String, ShipIcon>,
    consumable_icons: &'a HashMap<String, RgbaImage>,
    death_cause_icons: &'a HashMap<String, RgbaImage>,
    text_resolver: &'a dyn TextResolver,
    clock: Option<AnimationClock>,
}

/// Text set in the font that renders it, cut to a width with an ellipsis.
struct FittedText<'f, 't> {
    font: &'f FontArc,
    scale: PxScale,
    text: Cow<'t, str>,
    width: f32,
    height: f32,
}

impl<'f, 't> FittedText<'f, 't> {
    /// `text` at `size` in whichever of `fonts` renders it, cut with an
    /// ellipsis to `max_width`. The ellipsis is the single character where
    /// that font has a glyph for it and three full stops where it does not.
    fn new(fonts: &'f GameFonts, text: &'t str, size: f32, max_width: f32) -> Self {
        let (font, scale) = fonts.font_and_scale(text, size);
        let ellipsis = if font.glyph_id('\u{2026}').0 != 0 { "\u{2026}" } else { "..." };
        let text = crate::panel_math::ellipsize(text, max_width.max(0.0), ellipsis, |part| {
            text_size(scale, font, part).0 as f32
        });
        let (width, height) = text_size(scale, font, &text);
        Self { font, scale, text, width: width as f32, height: height as f32 }
    }

    /// `text` whole at `size`.
    fn whole(fonts: &'f GameFonts, text: &'t str, size: f32) -> Self {
        Self::new(fonts, text, size, f32::INFINITY)
    }

    /// Draws the text from `x`, in the middle of `line` vertically.
    fn draw(&self, pm: &mut Surface, color: [u8; 3], x: f32, line: roster::Area) {
        let y = line.text_top(self.height).round() as i32;
        draw_text(pm, color, x.round() as i32, y, self.scale, self.font, &self.text);
    }

    /// Draws the text over a black shadow, for text over a bar or an icon.
    fn draw_shadowed(&self, pm: &mut Surface, color: [u8; 3], x: f32, line: roster::Area) {
        let y = line.text_top(self.height).round() as i32;
        draw_text(pm, [0, 0, 0], x.round() as i32 + 1, y + 1, self.scale, self.font, &self.text);
        draw_text(pm, color, x.round() as i32, y, self.scale, self.font, &self.text);
    }
}

/// Draws a team's roster panel at `(x, y)`, `width` by `height`, and records
/// each row and each consumable icon in `regions`.
///
/// The rows are where [`roster::rows`] puts them, as in the egui backend.
#[allow(clippy::too_many_arguments)]
fn draw_team_roster(
    pm: &mut Surface,
    side: RosterSide,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rows: &[RosterRow],
    assets: &RosterAssets<'_>,
    focus: RosterFocus,
    regions: &mut Vec<DrawnRegion>,
) {
    let (ox, oy, w, h) = (x as f32, y as f32, width as f32, height as f32);
    let accent = side.accent_rgb();
    draw_filled_rect(pm, ox, oy, w, h, roster::BACKGROUND_RGB, roster::BACKGROUND_ALPHA);

    draw_roster_header(pm, side, ox, oy, w, rows, assets);

    let is_dead: Vec<bool> = rows.iter().map(|row| row.is_dead).collect();
    let (density, layouts) = roster::rows(w, h, &is_dead);
    // Rows still sliding go last, over an opaque ground, so a row they pass is hidden under them.
    let sliding = |row: &RosterRow| roster::slides_over(row.is_dead, row.place.as_ref(), assets.clock);
    let staying = rows.iter().zip(&layouts).filter(|(row, _)| !sliding(row));
    let moving = rows.iter().zip(&layouts).filter(|(row, _)| sliding(row));
    for (row, layout) in staying.chain(moving) {
        let at = |dead: bool| {
            let moving = roster::moving_row(w, density, *layout, row.place.as_ref(), dead, assets.clock);
            roster::row_placed(moving, ox, oy, 1.0)
        };
        let layout = at(row.is_dead);
        let area = layout.area;
        if sliding(row) {
            draw_filled_rect(pm, area.x, area.y, area.w, area.h, roster::BACKGROUND_RGB, 1.0);
        }
        regions.push(DrawnRegion {
            rect: [area.x, area.y, area.w, area.h],
            kind: RegionKind::RosterRow { entity_id: row.entity_id },
        });

        // A row that just sank fades from its alive style to its dead one as it shrinks.
        let dead_style = row.dead_style(assets.clock);
        if row.is_dead && dead_style < 1.0 {
            let clip = [area.x, area.y, area.w, area.h];
            let alive = RosterRow { is_dead: false, ..row.clone() };
            let alive_layout = at(false);
            draw_faded(pm, 1.0 - dead_style, clip, |pm| {
                draw_roster_row(pm, side, accent, &alive, &alive_layout, assets, focus, &mut Vec::new());
            });
            draw_faded(pm, dead_style, clip, |pm| {
                draw_roster_row(pm, side, accent, row, &layout, assets, focus, regions);
            });
        } else {
            draw_roster_row(pm, side, accent, row, &layout, assets, focus, regions);
        }
    }
}

/// The header: team label and alive count, team HP figures, team HP bar.
fn draw_roster_header(
    pm: &mut Surface,
    side: RosterSide,
    ox: f32,
    oy: f32,
    w: f32,
    rows: &[RosterRow],
    assets: &RosterAssets<'_>,
) {
    let fonts = assets.fonts;
    let accent = side.accent_rgb();
    let header = roster::header(w);
    let line = header.text.placed(ox, oy, 1.0);

    let total_current: f32 = rows.iter().filter_map(|row| row.hp).map(|hp| hp.current.max(0.0)).sum();
    let total_max: f32 = rows.iter().filter_map(|row| row.hp).map(|hp| hp.max).sum();
    let hp_text = format!("{} / {}", format_number(total_current as i64), format_number(total_max as i64));
    let hp = FittedText::whole(fonts, &hp_text, roster::PLAYER_NAME_SIZE);
    let hp_x = line.right() - hp.width;
    hp.draw(pm, roster::STATS_RGB, hp_x, line);

    let label = assets.text_resolver.resolve(&match side {
        RosterSide::Friendly => TranslatableText::RosterAllies,
        RosterSide::Enemy => TranslatableText::RosterEnemies,
    });
    let label = FittedText::new(fonts, &label, roster::HEADER_TEXT_SIZE, line.w * 0.5);
    label.draw(pm, accent, line.x, line);

    let alive = rows.iter().filter(|row| !row.is_dead).count() as u32;
    let alive_text = assets.text_resolver.resolve(&TranslatableText::RosterAlive { alive, total: rows.len() as u32 });
    let alive_x = line.x + label.width + 2.0 * roster::GAP;
    let alive_label = FittedText::new(fonts, &alive_text, roster::PLAYER_NAME_SIZE, hp_x - roster::GAP - alive_x);
    alive_label.draw(pm, roster::PLAYER_NAME_RGB, alive_x, line);

    let bar = header.bar.placed(ox, oy, 1.0);
    draw_filled_rect(pm, bar.x, bar.y, bar.w, bar.h, crate::panel_math::darken(accent, 0.4), 0.95);
    if let Some((fill, chunk)) = crate::panel_math::team_health_shown(rows, assets.clock) {
        if chunk > fill {
            let (x, w) = (bar.x + bar.w * fill, bar.w * (chunk - fill));
            draw_filled_rect(pm, x, bar.y, w, bar.h, transition::CHUNK_RGB, transition::CHUNK_ALPHA);
        }
        draw_filled_rect(pm, bar.x, bar.y, bar.w * fill, bar.h, accent, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_roster_row(
    pm: &mut Surface,
    side: RosterSide,
    accent: [u8; 3],
    row: &RosterRow,
    layout: &roster::RowLayout,
    assets: &RosterAssets<'_>,
    focus: RosterFocus,
    regions: &mut Vec<DrawnRegion>,
) {
    let fonts = assets.fonts;
    let area = layout.area;
    let dead = row.is_dead;
    let expanded = focus.expanded == Some(row.entity_id);
    let hovered = focus.hovered == Some(row.entity_id);
    let pinned = focus.pinned == Some(row.entity_id);

    if row.is_self {
        draw_filled_rect(pm, area.x, area.y, area.w, area.h, accent, roster::SELF_TINT_ALPHA);
        let stripe = layout.stripe;
        draw_filled_rect(pm, stripe.x, stripe.y, stripe.w, stripe.h, accent, 1.0);
    }
    if expanded {
        draw_filled_rect(pm, area.x, area.y, area.w, area.h, [255, 255, 255], roster::EXPANDED_ALPHA);
        let (left, top, right, bottom) = (area.x + 0.5, area.y + 0.5, area.right() - 0.5, area.bottom() - 0.5);
        let outline = [(left, top), (right, top), (right, bottom), (left, bottom)];
        draw_run(pm, &outline, true, false, [accent[0], accent[1], accent[2], 255], 1.0);
    } else if hovered {
        draw_filled_rect(pm, area.x, area.y, area.w, area.h, [255, 255, 255], roster::HOVER_ALPHA);
    }
    draw_filled_rect(
        pm,
        area.x + roster::PAD_X,
        area.bottom() - 1.0,
        area.w - 2.0 * roster::PAD_X,
        1.0,
        [255, 255, 255],
        roster::SEPARATOR_ALPHA,
    );

    if let Some(icon) = row.class_icon_key.as_ref().and_then(|key| assets.ship_icons.get(key.as_str())) {
        let raster = icon.raster();
        let slot = layout.class_icon;
        let scale = slot.w / raster.width().max(raster.height()).max(1) as f32;
        let (tint, opacity) = if dead { (roster::DEAD_ICON_RGB, 0.5) } else { (accent, 1.0) };
        let (cx, cy) = (slot.x + slot.w * 0.5, slot.y + slot.h * 0.5);
        draw_raster_ship_icon(pm, raster, cx, cy, side.icon_yaw(), Some(tint), opacity, scale);
    }

    // First line, right to left: pin, chevron, kills, damage; the names get what is left.
    let title = layout.title;
    let mut right = title.right();
    if hovered || pinned {
        // The front end draws the pin control; the frame keeps its room clear and records it.
        right -= title.h;
        regions.push(DrawnRegion {
            rect: [right, title.y, title.h, title.h],
            kind: RegionKind::RosterPin { entity_id: row.entity_id },
        });
        right -= roster::GAP;
    }
    if expanded || hovered {
        let (cx, cy) = (right - roster::CHEVRON_WIDTH * 0.5, title.y + title.h * 0.5);
        let (points, color) = if expanded {
            ([(cx - 4.0, cy - 2.0), (cx + 4.0, cy - 2.0), (cx, cy + 3.0)], accent)
        } else {
            ([(cx - 2.0, cy - 4.0), (cx + 3.0, cy), (cx - 2.0, cy + 4.0)], roster::PLAYER_NAME_RGB)
        };
        draw_run(pm, &points, true, true, [color[0], color[1], color[2], 255], 1.0);
        right -= roster::CHEVRON_WIDTH + roster::GAP;
    }
    let stats_color = if dead { roster::DEAD_TEXT_RGB } else { roster::STATS_RGB };
    if row.kills > 0 {
        let kills_text = row.kills.to_string();
        let kills = FittedText::whole(fonts, &kills_text, roster::STAT_SIZE);
        right -= kills.width;
        kills.draw(pm, stats_color, right, title);
        if let Some(icon) = assets.death_cause_icons.get("frags") {
            let size = roster::STAT_SIZE;
            right -= size + 2.0;
            let opacity = if dead { 0.6 } else { 1.0 };
            draw_icon_sized(pm, icon, right + size * 0.5, title.y + title.h * 0.5, size, opacity);
        }
        right -= roster::GAP;
    }
    let damage_text = format_number(row.damage_dealt.round() as i64);
    let damage = FittedText::whole(fonts, &damage_text, roster::STAT_SIZE);
    right -= damage.width;
    damage.draw(pm, stats_color, right, title);
    let names_room = right - roster::GAP - title.x;

    let player_text = match &row.clan_tag {
        Some(tag) => format!("[{tag}] {}", row.player_name),
        None => row.player_name.to_string(),
    };
    let spotted = row.is_spotted && !dead;
    let dot_room = if spotted { roster::GAP + 2.0 * roster::SPOTTED_DOT_RADIUS } else { 0.0 };
    let ship_color = if dead { roster::DEAD_TEXT_RGB } else { roster::SHIP_NAME_RGB };
    let player_color = if dead { roster::DEAD_MUTED_RGB } else { roster::PLAYER_NAME_RGB };

    let (ship_room, player_room) = match layout.detail {
        Some(_) => (names_room - dot_room, 0.0),
        None => roster::split_title(
            names_room - dot_room,
            FittedText::whole(fonts, &row.ship_name, roster::SHIP_NAME_SIZE).width,
            FittedText::whole(fonts, &player_text, roster::PLAYER_NAME_SIZE).width,
        ),
    };
    let ship = FittedText::new(fonts, &row.ship_name, roster::SHIP_NAME_SIZE, ship_room);
    ship.draw(pm, ship_color, title.x, title);
    let ship_end = title.x + ship.width;
    if spotted {
        let cx = ship_end + roster::GAP + roster::SPOTTED_DOT_RADIUS;
        draw_filled_circle(pm, cx, title.y + title.h * 0.5, roster::SPOTTED_DOT_RADIUS, roster::SPOTTED_RGB, 1.0);
    }

    match layout.detail {
        Some(detail) => draw_roster_detail(pm, row, &player_text, detail, assets, regions),
        None => {
            let player = FittedText::new(fonts, &player_text, roster::PLAYER_NAME_SIZE, player_room);
            player.draw(pm, player_color, ship_end + dot_room + roster::GAP, title);
        }
    }

    if let Some(strip) = layout.consumables {
        draw_roster_consumables(pm, row, layout, strip, assets, regions);
    }

    if let (Some(bar), Some(hp), Some(shown)) = (layout.hp_bar, row.hp, row.shown_health(assets.clock)) {
        draw_roster_hp_bar(pm, row, hp, shown, bar);
        if let Some(line) = layout.hp_text {
            let text = format_number(hp.current.max(0.0) as i64);
            let figure = FittedText::whole(fonts, &text, roster::HP_TEXT_SIZE);
            figure.draw_shadowed(pm, roster::STATS_RGB, line.right() - figure.width, line);
        }
    }
}

/// The second line of a full row: player name, then the badges that fit,
/// each support badge recorded in `regions`.
fn draw_roster_detail(
    pm: &mut Surface,
    row: &RosterRow,
    player_text: &str,
    detail: roster::Area,
    assets: &RosterAssets<'_>,
    regions: &mut Vec<DrawnRegion>,
) {
    let fonts = assets.fonts;
    let badges: Vec<(&RosterBadge, Fade)> = row.drawn_badges().collect();
    let labels: Vec<String> = badges
        .iter()
        .map(|(badge, _)| match badge {
            RosterBadge::Support(support) => {
                support.remaining.map(|left| format!("{:.0}s", left.value().max(0.0))).unwrap_or_default()
            }
            RosterBadge::PingMark { hits, .. } => {
                assets.text_resolver.resolve(&TranslatableText::RosterPing { hits: *hits })
            }
        })
        .collect();
    let fitted: Vec<FittedText<'_, '_>> =
        labels.iter().map(|label| FittedText::whole(fonts, label, roster::SMALL_TEXT_SIZE)).collect();
    let widths: Vec<f32> = badges
        .iter()
        .zip(&fitted)
        .map(|((badge, _), label)| match badge {
            RosterBadge::Support(_) => {
                roster::support_badge_width(if label.text.is_empty() { 0.0 } else { label.width })
            }
            RosterBadge::PingMark { .. } => roster::ping_badge_width(label.width),
        })
        .collect();
    let (shown, name_room) = roster::fit_badges(detail.w, &widths);

    let name = FittedText::new(fonts, player_text, roster::PLAYER_NAME_SIZE, name_room);
    name.draw(pm, roster::PLAYER_NAME_RGB, detail.x, detail);

    let mut x = detail.x + name.width + roster::GAP;
    let cy = detail.y + detail.h * 0.5;
    for (((badge, fade), label), width) in badges.iter().zip(&fitted).zip(&widths).take(shown) {
        let size = roster::BADGE_SIZE * fade.scale(assets.clock);
        if let RosterBadge::Support(_) = badge
            && !fade.is_ended()
        {
            let full = roster::BADGE_SIZE;
            regions.push(DrawnRegion {
                rect: [x, cy - full * 0.5, *width, full],
                kind: RegionKind::RosterSupport { entity_id: row.entity_id },
            });
        }
        let bounds = [x - 1.0, detail.y, *width + 2.0, detail.h];
        draw_faded(pm, fade.opacity(assets.clock), bounds, |pm| match badge {
            RosterBadge::Support(support) => {
                let icon_x = x + roster::BADGE_SIZE * 0.5;
                match assets.consumable_icons.get(support.icon_key.as_str()) {
                    Some(icon) => draw_icon_sized(pm, icon, icon_x, cy, size, 1.0),
                    None => draw_filled_circle(pm, icon_x, cy, size * 0.5, [90, 90, 90], 0.9),
                }
                if !label.text.is_empty() {
                    label.draw(pm, roster::BADGE_LABEL_RGB, x + roster::BADGE_SIZE + roster::BADGE_LABEL_GAP, detail);
                }
            }
            RosterBadge::PingMark { color, .. } => {
                let pill_y = cy - size * 0.5;
                let fill = crate::panel_math::darken(*color, 0.3);
                draw_rounded_rect(pm, x, pill_y, *width, size, 3.0, fill, 0.9);
                label.draw(pm, *color, x + roster::BADGE_PAD_X, detail);
            }
        });
        x += width + roster::GAP;
    }
}

/// The consumable strip, one slot per consumable, each recorded in `regions`.
fn draw_roster_consumables(
    pm: &mut Surface,
    row: &RosterRow,
    layout: &roster::RowLayout,
    strip: roster::Area,
    assets: &RosterAssets<'_>,
    regions: &mut Vec<DrawnRegion>,
) {
    let fonts = assets.fonts;
    if row.consumables.is_empty() {
        // A faint asterisk says no inventory was captured for this ship
        // without shouting.
        let marker = FittedText::whole(fonts, "*", roster::SMALL_TEXT_SIZE);
        marker.draw(pm, [180, 180, 180], strip.x, strip);
        return;
    }
    for (index, consumable) in row.consumables.iter().enumerate() {
        let Some(slot) = layout.consumable_slot(index) else { break };
        regions.push(DrawnRegion {
            rect: [slot.x, slot.y, slot.w, slot.h],
            kind: RegionKind::RosterConsumable { entity_id: row.entity_id, index },
        });
        let charges_remaining = consumable.total_charges.remaining(consumable.charges_used);
        let exhausted = matches!(charges_remaining, ChargeCount::Finite(0));

        match assets.consumable_icons.get(consumable.icon_key.as_str()) {
            Some(icon) => {
                let opacity = if row.is_dead || exhausted { 0.4 } else { 0.86 };
                draw_icon_sized(pm, icon, slot.x + slot.w * 0.5, slot.y + slot.h * 0.5, slot.w, opacity);
            }
            None => draw_filled_rect(pm, slot.x, slot.y, slot.w, slot.h, [60, 60, 60], 0.7),
        }
        if let Some(lit) = consumable.activated_at {
            let alpha = transition::FLASH_ALPHA * (1.0 - transition::eased(assets.clock, lit, transition::FLASH));
            if alpha > 0.0 {
                draw_filled_rect(pm, slot.x, slot.y, slot.w, slot.h, [255, 255, 255], alpha);
            }
        }

        // Unlimited consumables stay blank; no number says "no cap". The
        // label and its 1 px shadow stay inside the slot.
        let forms = roster::slot_label_forms(consumable, row.is_dead);
        let measure = |text: &str, size: f32| {
            let (font, scale) = fonts.font_and_scale(text, size);
            text_size(scale, font, text).0 as f32
        };
        let Some((form, size)) = roster::fit_slot_label(&forms, slot.w - 1.0, measure) else { continue };
        let text = FittedText::whole(fonts, &forms[form], size);
        let line = roster::Area { y: slot.bottom() - 1.0 - text.height, h: text.height, ..slot };
        let x = slot.right() - 1.0 - text.width;
        text.draw_shadowed(pm, consumable.availability.charge_count_rgb(), x, line);
    }
}

/// An alive row's HP bar with the heal it can still restore: bright for the
/// next charge, dim for the rest of the pool.
fn draw_roster_hp_bar(pm: &mut Surface, row: &RosterRow, hp: HitPoints, (fill, chunk): (f32, f32), bar: roster::Area) {
    draw_filled_rect(pm, bar.x, bar.y, bar.w, bar.h, roster::HP_TRACK_RGB, 0.86);
    let fill_w = bar.w * fill;
    draw_filled_rect(pm, bar.x, bar.y, fill_w, bar.h, hp_bar_color_lerp(fill), 1.0);
    if let Some(color) = row.heal_availability.healable_rgb()
        && hp.healable > 0.0
    {
        let bright_w = (bar.w * (hp.healable_per_charge.min(hp.healable) / hp.max)).clamp(0.0, bar.w - fill_w);
        if bright_w > 0.0 {
            draw_filled_rect(pm, bar.x + fill_w, bar.y, bright_w, bar.h, color, 0.85);
        }
        let dim_w = ((bar.w * (hp.healable / hp.max)).min(bar.w - fill_w) - bright_w).max(0.0);
        if dim_w > 0.0 {
            let dim = crate::panel_math::darken(color, 0.5);
            draw_filled_rect(pm, bar.x + fill_w + bright_w, bar.y, dim_w, bar.h, dim, 0.85);
        }
    }
    if chunk > fill {
        let chunk_w = bar.w * (chunk - fill);
        draw_filled_rect(pm, bar.x + fill_w, bar.y, chunk_w, bar.h, transition::CHUNK_RGB, transition::CHUNK_ALPHA);
    }
}

use crate::CANVAS_HEIGHT;
use crate::HUD_HEIGHT;
use crate::MINIMAP_SIZE;
use crate::TEAM_ROSTER_WIDTH;

use crate::config::RenderOptions;
use crate::viewport::MapViewport;
use wows_replays::types::EntityId;

/// Which side panel the CLI canvas should reserve space for. Mirrors the
/// runtime decision the desktop renderer makes from
/// `RenderOptions.{show_stats_panel,show_team_rosters}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidePanelLayout {
    /// Just the minimap.
    None,
    /// Self-perspective stats panel on the right.
    StatsPanel,
    /// Team rosters in gutters on both sides of the minimap.
    TeamRosters,
}

impl SidePanelLayout {
    pub fn from_options(opts: &RenderOptions) -> Self {
        if opts.show_team_rosters {
            Self::TeamRosters
        } else if opts.show_stats_panel {
            Self::StatsPanel
        } else {
            Self::None
        }
    }
}

/// A parsed ship graphic normalized to [`crate::ICON_SIZE`] canvas pixels.
///
/// Map drawing retains the vector source. Small HUD and serialized icon
/// consumers use the separately retained raster.
#[derive(Clone)]
pub struct ShipIcon {
    source: Arc<ShipIconSource>,
}

struct ShipIconSource {
    tree: resvg::usvg::Tree,
    normalized: Transform,
    raster: RgbaImage,
}

impl ShipIcon {
    pub fn from_svg(data: &[u8]) -> Option<Self> {
        let tree = resvg::usvg::Tree::from_data(data, &resvg::usvg::Options::default()).ok()?;
        let (raster, normalized) = crate::assets::rasterize_svg_tree(&tree, crate::ICON_SIZE)?;

        Some(Self { source: Arc::new(ShipIconSource { tree, normalized, raster }) })
    }

    /// The fixed-size raster for HUD layout and raster asset serialization.
    pub fn raster(&self) -> &RgbaImage {
        &self.source.raster
    }

    /// Consume an icon for a raster-only asset bundle.
    pub fn into_raster(self) -> RgbaImage {
        match Arc::try_unwrap(self.source) {
            Ok(source) => source.raster,
            Err(source) => source.raster.clone(),
        }
    }
}

/// One reusable icon-sized work area, independent of the number of ships and zoom changes.
#[derive(Default)]
struct ShipIconRasterizer {
    pixels: Option<Pixmap>,
    outline: Option<Pixmap>,
    horizontal_distances: Vec<u32>,
    nearest_rows: Vec<usize>,
    row_boundaries: Vec<f32>,
}

impl Clone for ShipIconRasterizer {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl ShipIconRasterizer {
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        surface: &mut Surface,
        icon: &ShipIcon,
        x: f32,
        y: f32,
        yaw: f32,
        color: Option<[u8; 3]>,
        opacity: f32,
        zoom: f32,
        detected: bool,
        disconnected: bool,
    ) {
        let physical = surface.scale().factor();
        let factor = zoom * physical;
        let icon_size = crate::ICON_SIZE as f32;
        let radius = SHIP_ICON_OUTLINE_THICKNESS as f32 * factor;
        let side = ((icon_size * std::f32::consts::SQRT_2 * factor + 2.0 * radius).ceil() as u32) + 2;
        let left = (x * physical - side as f32 / 2.0).floor() as i32;
        let top = (y * physical - side as f32 / 2.0).floor() as i32;
        if left >= surface.pixels().width() as i32
            || top >= surface.pixels().height() as i32
            || left + side as i32 <= 0
            || top + side as i32 <= 0
        {
            return;
        }

        if self.pixels.as_ref().is_none_or(|pixels| pixels.width() != side) {
            self.pixels = Pixmap::new(side, side);
            self.outline = None;
        }
        let Some(pixels) = self.pixels.as_mut() else { return };
        pixels.data_mut().fill(0);
        let center_x = x * physical - left as f32;
        let center_y = y * physical - top as f32;
        let angle = (std::f32::consts::FRAC_PI_2 - yaw).to_degrees();
        let transform = icon
            .source
            .normalized
            .post_scale(factor, factor)
            .post_translate(center_x - icon_size * factor / 2.0, center_y - icon_size * factor / 2.0)
            .post_rotate_at(angle, center_x, center_y);
        resvg::render(&icon.source.tree, transform, &mut pixels.as_mut());

        let paint = PixmapPaint { opacity: 1.0, blend_mode: BlendMode::SourceOver, quality: FilterQuality::Nearest };
        if detected || disconnected {
            if self.outline.is_none() {
                self.outline = Pixmap::new(side, side);
            }
            if let Some(outline) = self.outline.as_mut() {
                make_ship_icon_outline(
                    pixels,
                    outline,
                    &mut self.horizontal_distances,
                    &mut self.nearest_rows,
                    &mut self.row_boundaries,
                    radius,
                );
                if detected {
                    color_ship_icon_outline(outline, [255, 215, 0]);
                    surface.pixels_mut().draw_pixmap(left, top, outline.as_ref(), &paint, Transform::identity(), None);
                }
                if disconnected {
                    // The disconnect outline uses the gold source's luminance, as HUD tinting does.
                    color_ship_icon_outline(outline, [202, 47, 47]);
                    surface.pixels_mut().draw_pixmap(left, top, outline.as_ref(), &paint, Transform::identity(), None);
                }
            }
        }
        if let Some(color) = color {
            for pixel in pixels.data_mut().as_chunks_mut::<4>().0 {
                let luminance = pixel[0] as f32 * 0.299 + pixel[1] as f32 * 0.587 + pixel[2] as f32 * 0.114;
                for (channel, tint) in pixel[..3].iter_mut().zip(color) {
                    *channel = (tint as f32 * luminance / 255.0) as u8;
                }
            }
        }
        let paint = PixmapPaint { opacity, ..paint };
        surface.pixels_mut().draw_pixmap(left, top, pixels.as_ref(), &paint, Transform::identity(), None);
    }
}

/// Dilate the current-resolution silhouette, including the space outside the icon square.
fn make_ship_icon_outline(
    source: &Pixmap,
    outline: &mut Pixmap,
    distances: &mut Vec<u32>,
    nearest_rows: &mut Vec<usize>,
    boundaries: &mut Vec<f32>,
    radius: f32,
) {
    let width = source.width() as usize;
    let height = source.height() as usize;
    let reach = radius.ceil() as usize;
    distances.resize(width * height, 0);
    nearest_rows.resize(height, 0);
    boundaries.resize(height + 1, 0.0);
    outline.data_mut().fill(0);

    for (source_row, row) in source.data().chunks_exact(width * 4).zip(distances.chunks_exact_mut(width)) {
        let mut distance = reach as u32 + 1;
        for (pixel, at) in source_row.as_chunks::<4>().0.iter().zip(row.iter_mut()) {
            distance = if pixel[3] > 128 { 0 } else { (distance + 1).min(reach as u32 + 1) };
            *at = distance;
        }
        distance = reach as u32 + 1;
        for at in row.iter_mut().rev() {
            distance = (*at).min(distance + 1);
            *at = distance;
        }
    }

    // The lower envelope of squared-distance parabolas gives a circular
    // dilation in linear time, independent of the halo's physical radius.
    let radius_squared = radius * radius;
    let coverage_radius = radius + 1.0;
    let coverage_radius_squared = coverage_radius * coverage_radius;
    for x in 0..width {
        let squared_distance = |row: usize| {
            let dx = distances[row * width + x] as f32;
            dx * dx
        };
        let mut last = 0;
        nearest_rows[0] = 0;
        boundaries[0] = f32::NEG_INFINITY;
        boundaries[1] = f32::INFINITY;
        for row in 1..height {
            let intersection = |previous: usize| {
                let row = row as f32;
                let previous = previous as f32;
                (squared_distance(row as usize) + row * row - squared_distance(previous as usize) - previous * previous)
                    / (2.0 * (row - previous))
            };
            let mut boundary = intersection(nearest_rows[last]);
            while boundary <= boundaries[last] {
                last -= 1;
                boundary = intersection(nearest_rows[last]);
            }
            last += 1;
            nearest_rows[last] = row;
            boundaries[last] = boundary;
            boundaries[last + 1] = f32::INFINITY;
        }

        let mut nearest = 0;
        for row in 0..height {
            while boundaries[nearest + 1] < row as f32 {
                nearest += 1;
            }
            let dy = row.abs_diff(nearest_rows[nearest]) as f32;
            let index = (row * width + x) * 4 + 3;
            if source.data()[index] <= 128 {
                let distance_squared = squared_distance(nearest_rows[nearest]) + dy * dy;
                let coverage = if distance_squared <= radius_squared {
                    1.0
                } else if distance_squared < coverage_radius_squared {
                    // Integrate the subpixel extension beyond the source pixel's edge.
                    coverage_radius - distance_squared.sqrt()
                } else {
                    0.0
                };
                outline.data_mut()[index] = (230.0 * coverage).round() as u8;
            }
        }
    }
}

fn color_ship_icon_outline(outline: &mut Pixmap, color: [u8; 3]) {
    for pixel in outline.data_mut().as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for (channel, color) in pixel[..3].iter_mut().zip(color) {
            *channel = (u32::from(color) * alpha / 255) as u8;
        }
    }
}

/// Software renderer that draws to a tiny-skia `Pixmap` for anti-aliased output.
///
/// Owns the map image, font, ship icons, plane icons, and consumable icons.
/// Implements `RenderTarget` by dispatching `DrawCommand`s to tiny-skia primitives.
///
/// Commands, regions and the map origin are all in canvas pixels; the frame
/// itself is drawn at the target's [`RenderScale`].
#[derive(Clone)]
pub struct ImageTarget {
    canvas: Surface,
    /// The map art, kept so the drawn map can be rebuilt when the viewport
    /// moves.
    ///
    /// This and the icon maps are never changed after construction, so they
    /// sit behind `Arc`s: a clone drawing frames in parallel shares them
    /// rather than copying a build's worth of icons.
    map_art: Arc<RgbImage>,
    /// Which part of the map frames show.
    viewport: MapViewport,
    /// The drawn map with its grid, at the current viewport and scale. Cloned
    /// at the start of each frame.
    map_base: Surface,
    /// What map-space commands draw on this frame.
    ///
    /// A layer of its own rather than the canvas, because it is exactly the
    /// map's rectangle: a zoomed-in ship near an edge is clipped by the layer
    /// instead of being painted over the score bar.
    map_layer: Surface,
    /// Whether the layer holds anything not yet composited onto the canvas.
    map_dirty: bool,
    /// Width of the minimap area (excludes side panels). Always `MINIMAP_SIZE`.
    map_width: u32,
    /// Horizontal offset (in canvas pixels) from the canvas's left edge to the
    /// minimap's left edge. Non-zero when team rosters reserve a left gutter.
    /// Map-coordinate draw commands add this offset; HUD elements that span
    /// the full canvas keep using `canvas.width()` directly.
    map_x_offset: u32,
    /// Width of the HUD strip. With team rosters, this spans the rosters plus
    /// the minimap so the score bar can stretch across both gutters; with the
    /// stats panel (or no side panel) it's just the minimap width.
    hud_width: u32,
    /// Which gutters this canvas was laid out with, which is what says
    /// whether there is room either side to widen into.
    layout: SidePanelLayout,
    fonts: GameFonts,
    ship_icons: Arc<HashMap<String, ShipIcon>>,
    ship_icon_rasterizer: ShipIconRasterizer,
    plane_icons: Arc<HashMap<String, RgbaImage>>,
    building_icons: Arc<HashMap<String, RgbaImage>>,
    consumable_icons: Arc<HashMap<String, RgbaImage>>,
    ribbon_icons: Arc<HashMap<String, RgbaImage>>,
    subribbon_icons: Arc<HashMap<String, RgbaImage>>,
    death_cause_icons: Arc<HashMap<String, RgbaImage>>,
    powerup_icons: Arc<HashMap<String, RgbaImage>>,
    /// Bounding rects [x, y, w, h] of previously placed config-circle labels in the current frame.
    placed_labels: Vec<[i32; 4]>,
    /// What this frame drew that a pointer can rest on. Cleared each frame.
    regions: Vec<DrawnRegion>,
    /// Which roster rows the reader is pointing at or has opened.
    roster_focus: RosterFocus,
    /// The layers map commands are split between while a roster row is hovered, `None` when
    /// none is.
    focus_layers: Option<FocusLayers>,
    /// Resolves translatable game text (battle results, advantage labels, etc.)
    text_resolver: Arc<dyn TextResolver>,
    /// The clock and speed transitions are evaluated at; `None` draws every
    /// transition finished.
    animation: Option<AnimationClock>,
}

impl ImageTarget {
    pub fn new(
        map_image: Option<RgbImage>,
        fonts: GameFonts,
        ship_icons: HashMap<String, ShipIcon>,
        plane_icons: HashMap<String, RgbaImage>,
        building_icons: HashMap<String, RgbaImage>,
        consumable_icons: HashMap<String, RgbaImage>,
        ribbon_icons: HashMap<String, RgbaImage>,
        subribbon_icons: HashMap<String, RgbaImage>,
        death_cause_icons: HashMap<String, RgbaImage>,
        powerup_icons: HashMap<String, RgbaImage>,
    ) -> Self {
        Self::with_stats_panel(
            map_image,
            fonts,
            ship_icons,
            plane_icons,
            building_icons,
            consumable_icons,
            ribbon_icons,
            subribbon_icons,
            death_cause_icons,
            powerup_icons,
            false,
        )
    }

    pub fn with_stats_panel(
        map_image: Option<RgbImage>,
        fonts: GameFonts,
        ship_icons: HashMap<String, ShipIcon>,
        plane_icons: HashMap<String, RgbaImage>,
        building_icons: HashMap<String, RgbaImage>,
        consumable_icons: HashMap<String, RgbaImage>,
        ribbon_icons: HashMap<String, RgbaImage>,
        subribbon_icons: HashMap<String, RgbaImage>,
        death_cause_icons: HashMap<String, RgbaImage>,
        powerup_icons: HashMap<String, RgbaImage>,
        stats_panel: bool,
    ) -> Self {
        let layout = if stats_panel { SidePanelLayout::StatsPanel } else { SidePanelLayout::None };
        Self::with_side_panel(
            map_image,
            fonts,
            ship_icons,
            plane_icons,
            building_icons,
            consumable_icons,
            ribbon_icons,
            subribbon_icons,
            death_cause_icons,
            powerup_icons,
            layout,
        )
    }

    pub fn with_side_panel(
        map_image: Option<RgbImage>,
        fonts: GameFonts,
        ship_icons: HashMap<String, ShipIcon>,
        plane_icons: HashMap<String, RgbaImage>,
        building_icons: HashMap<String, RgbaImage>,
        consumable_icons: HashMap<String, RgbaImage>,
        ribbon_icons: HashMap<String, RgbaImage>,
        subribbon_icons: HashMap<String, RgbaImage>,
        death_cause_icons: HashMap<String, RgbaImage>,
        powerup_icons: HashMap<String, RgbaImage>,
        layout: SidePanelLayout,
    ) -> Self {
        let map = map_image.unwrap_or_else(|| RgbImage::from_pixel(MINIMAP_SIZE, MINIMAP_SIZE, Rgb([30, 40, 60])));

        let (canvas_width, map_x_offset, hud_width) = match layout {
            SidePanelLayout::None => (MINIMAP_SIZE, 0, MINIMAP_SIZE),
            SidePanelLayout::StatsPanel => (MINIMAP_SIZE + STATS_PANEL_WIDTH, 0, MINIMAP_SIZE),
            SidePanelLayout::TeamRosters => {
                let cw = MINIMAP_SIZE + TEAM_ROSTER_WIDTH * 2;
                (cw, TEAM_ROSTER_WIDTH, cw)
            }
        };

        let viewport = MapViewport::default();
        let map_base = build_map_base(&map, viewport, RenderScale::ONE, &fonts);

        Self {
            canvas: Surface::new(canvas_width, CANVAS_HEIGHT, RenderScale::ONE).unwrap(),
            map_layer: map_base.clone(),
            map_base,
            map_art: Arc::new(map),
            viewport,
            map_dirty: true,
            map_width: MINIMAP_SIZE,
            map_x_offset,
            hud_width,
            layout,
            fonts,
            ship_icons: Arc::new(ship_icons),
            ship_icon_rasterizer: ShipIconRasterizer::default(),
            plane_icons: Arc::new(plane_icons),
            building_icons: Arc::new(building_icons),
            consumable_icons: Arc::new(consumable_icons),
            ribbon_icons: Arc::new(ribbon_icons),
            subribbon_icons: Arc::new(subribbon_icons),
            death_cause_icons: Arc::new(death_cause_icons),
            powerup_icons: Arc::new(powerup_icons),
            placed_labels: Vec::new(),
            regions: Vec::new(),
            roster_focus: RosterFocus::default(),
            focus_layers: None,
            text_resolver: Arc::new(DefaultTextResolver),
            animation: None,
        }
    }

    /// Set a custom text resolver for translating game text.
    pub fn set_text_resolver(&mut self, resolver: Arc<dyn TextResolver>) {
        self.text_resolver = resolver;
    }

    /// What the last frame drew that a pointer can rest on.
    pub fn drawn_regions(&self) -> &[DrawnRegion] {
        &self.regions
    }

    /// Evaluates transitions at `clock` from the next frame on; `None` draws
    /// every transition finished.
    pub fn set_animation_clock(&mut self, clock: Option<AnimationClock>) {
        self.animation = clock;
    }

    /// Styles the roster rows `focus` names from the next frame on.
    pub fn set_roster_focus(&mut self, focus: RosterFocus) {
        self.roster_focus = focus;
    }

    /// Where the map's top-left corner sits in a frame.
    ///
    /// The strip above it carries the score bar and the timer; the gutter
    /// beside it carries the team rosters, when there are any.
    pub fn map_origin(&self) -> (u32, u32) {
        (self.map_x_offset, HUD_HEIGHT)
    }

    /// `drawn`, a rectangle in the drawn map, on the canvas and cut to what
    /// the map shows of it. `None` when the map shows none of it.
    fn map_rect_on_canvas(&self, drawn: [f32; 4]) -> Option<[f32; 4]> {
        let [left, top, width, height] = drawn;
        let (map_width, map_height) = (self.viewport.drawn_width(), MINIMAP_SIZE as f32);
        let (right, bottom) = ((left + width).min(map_width), (top + height).min(map_height));
        let (left, top) = (left.max(0.0), top.max(0.0));
        if right <= left || bottom <= top {
            return None;
        }
        let (origin_x, origin_y) = (self.map_x_offset as f32, HUD_HEIGHT as f32);

        Some([origin_x + left, origin_y + top, right - left, bottom - top])
    }

    /// Which part of the map frames show.
    pub fn map_viewport(&self) -> MapViewport {
        self.viewport
    }

    /// Shows `viewport`'s part of the map from the next frame on.
    ///
    /// Redrawing the map art at the new zoom costs a resample, so a viewport
    /// that has not moved is left alone; a drag asks for the same one many
    /// times.
    pub fn set_map_viewport(&mut self, viewport: MapViewport) {
        if viewport == self.viewport {
            return;
        }
        self.viewport = viewport;
        self.map_base = build_map_base(&self.map_art, viewport, self.canvas.scale(), &self.fonts);
        // A wider window needs a wider canvas to put it on. Only where there
        // is room for one: the gutters a side panel takes are already spoken
        // for, so a viewport showing them keeps its shape.
        let wanted = match self.layout {
            SidePanelLayout::None => self.map_base.width(),
            _ => self.canvas.width(),
        };
        if wanted != self.canvas.width()
            && let Some(canvas) = Surface::new(wanted, CANVAS_HEIGHT, self.canvas.scale())
        {
            self.canvas = canvas;
            self.hud_width = wanted;
        }
    }

    /// Draws frames at `scale` from the next frame on.
    ///
    /// Like a viewport, a scale that has not changed is left alone: a new one
    /// costs a resample of the map art.
    pub fn set_render_scale(&mut self, scale: RenderScale) {
        if scale == self.canvas.scale() {
            return;
        }
        let Some(canvas) = Surface::new(self.canvas.width(), CANVAS_HEIGHT, scale) else { return };
        self.canvas = canvas;
        self.map_base = build_map_base(&self.map_art, self.viewport, scale, &self.fonts);
    }

    /// Puts what the map layer holds onto the canvas.
    ///
    /// Called before anything that is not a map element, so the HUD lands on
    /// top of the map whatever order the commands arrive in. The layer is
    /// left empty rather than reloaded, so a map element that arrives after a
    /// HUD element composites over it rather than under it.
    fn flush_map(&mut self) {
        if !self.map_dirty {
            return;
        }
        if let Some(layers) = &mut self.focus_layers {
            layers.flatten_onto(&mut self.map_layer);
        }
        self.canvas.composite(self.map_x_offset as i32, HUD_HEIGHT as i32, &self.map_layer);
        self.map_layer.clear();
        self.map_dirty = false;
    }

    /// Access the current frame as an RGB image (converted from Pixmap).
    pub fn frame(&self) -> RgbImage {
        pixmap_to_rgb(self.canvas.pixels())
    }

    /// Writes the current frame over `out` as tightly packed opaque BGRA rows, the layout a
    /// texture takes, with the same colours [`Self::frame`] has.
    pub fn write_bgra(&self, out: &mut Vec<u8>) {
        pixmap_to_bgra(self.canvas.pixels(), out);
    }

    /// Canvas dimensions, in the canvas pixels commands and regions are in.
    pub fn canvas_size(&self) -> (u32, u32) {
        (self.canvas.width(), self.canvas.height())
    }

    /// The frame's own dimensions, which are the canvas's at the render scale.
    pub fn frame_size(&self) -> (u32, u32) {
        let pixels = self.canvas.pixels();
        (pixels.width(), pixels.height())
    }
}

/// What a frame starts as, everywhere the map and the HUD do not reach.
const CANVAS_BACKGROUND: [u8; 3] = [20, 25, 35];

/// Something drawn into a frame that a reader can rest a pointer on.
///
/// A target draws the rosters itself, so nothing outside it knows where a
/// consumable icon ended up. Recording them as they are drawn is what lets a
/// front end put a hover over one without repeating the layout and drifting
/// from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnRegion {
    /// Left, top, width and height in canvas pixels.
    pub rect: [f32; 4],
    pub kind: RegionKind,
}

impl DrawnRegion {
    /// Whether `at` is inside this region, in canvas pixels.
    pub fn contains(&self, at: (f32, f32)) -> bool {
        let [left, top, width, height] = self.rect;
        at.0 >= left && at.0 < left + width && at.1 >= top && at.1 < top + height
    }
}

/// What a drawn region belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionKind {
    /// One of a roster row's consumable icons. The index is into that row's
    /// own `consumables`, so the caller reads the rest off the command it
    /// already has.
    RosterConsumable { entity_id: EntityId, index: usize },
    /// A whole roster row, alive or dead, consumables included.
    RosterRow { entity_id: EntityId },
    /// One of a roster row's support badges.
    RosterSupport { entity_id: EntityId },
    /// The support badge beside a ship on the map, as far as the map shows it.
    MapSupport { entity_id: EntityId },
    /// The room at the right of a hovered or pinned roster row's first line kept for its pin
    /// control.
    RosterPin { entity_id: EntityId },
}

/// Which roster rows a front end wants drawn as pointed at, opened or pinned, and which
/// ships it brings forward on the map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RosterFocus {
    /// The row under the pointer.
    pub hovered: Option<EntityId>,
    /// The row whose details are open.
    pub expanded: Option<EntityId>,
    /// The row whose ship stays in focus until the reader lets it go.
    pub pinned: Option<EntityId>,
    /// The ships drawn at full strength while the rest of the map is dimmed.
    pub map: MapFocus,
}

/// The ships a front end brings forward on the map: every map element that is
/// not one of theirs is drawn faintly. Empty draws the map as it is.
///
/// A pinned ship and a pointed-at one, each with the ship it aims at, so four
/// at most, which keeps the focus `Copy` and free of allocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapFocus([Option<EntityId>; 4]);

impl MapFocus {
    pub fn new(ship: EntityId, target: Option<EntityId>) -> Self {
        Self::default().with(ship, target)
    }

    /// This focus with `ship` and its `target` added.
    pub fn with(mut self, ship: EntityId, target: Option<EntityId>) -> Self {
        for entity_id in [Some(ship), target].into_iter().flatten() {
            if self.contains(entity_id) {
                continue;
            }
            if let Some(slot) = self.0.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(entity_id);
            }
        }

        self
    }

    pub fn contains(self, entity_id: EntityId) -> bool {
        self.0.contains(&Some(entity_id))
    }

    pub fn is_empty(self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    /// The focused ships, in the order they were added.
    pub fn ships(self) -> impl Iterator<Item = EntityId> {
        self.0.into_iter().flatten()
    }
}

/// Whether `cmd` draws on the map rather than over it.
///
/// The map's own elements move and grow with the viewport and are clipped to
/// the map's rectangle; the score bar, timer, kill feed, chat, results and
/// side panels do none of those things.
fn is_map_command(cmd: &DrawCommand) -> bool {
    matches!(
        cmd,
        DrawCommand::ShotTracer { .. }
            | DrawCommand::ShotTracerTip { .. }
            | DrawCommand::SecondaryShotTracer { .. }
            | DrawCommand::SecondaryShotTracerTip { .. }
            | DrawCommand::Torpedo { .. }
            | DrawCommand::Smoke { .. }
            | DrawCommand::BuffZone { .. }
            | DrawCommand::CapturePoint { .. }
            | DrawCommand::CameraDirection { .. }
            | DrawCommand::Building { .. }
            | DrawCommand::WeatherZone { .. }
            | DrawCommand::Ship { .. }
            | DrawCommand::HealthBar { .. }
            | DrawCommand::SubmarineStatus { .. }
            | DrawCommand::DeadShip { .. }
            | DrawCommand::Plane { .. }
            | DrawCommand::ConsumableRadius { .. }
            | DrawCommand::SubmarineSurveillanceRadius { .. }
            | DrawCommand::PingerWave { .. }
            | DrawCommand::PingedShip { .. }
            | DrawCommand::SubmarineColor { .. }
            | DrawCommand::SupportDelivery { .. }
            | DrawCommand::SupportBadge { .. }
            | DrawCommand::PatrolRadius { .. }
            | DrawCommand::ConsumableIcons { .. }
            | DrawCommand::PositionTrail { .. }
            | DrawCommand::ShipConfigCircle { .. }
            | DrawCommand::Annotation { .. }
            | DrawCommand::ShipAim { .. }
    )
}

/// How strongly map commands that are not a focused ship's still show.
const UNFOCUSED_OPACITY: f32 = 0.25;

/// The two layers a [`MapFocus`] splits the map's commands between: everything else, composited
/// faintly, and the focused ships' own, composited over it at full strength. Both are the map
/// layer's size and are flattened onto it before it reaches the canvas.
#[derive(Clone)]
struct FocusLayers {
    ships: MapFocus,
    unfocused: Surface,
    focused: Surface,
}

impl FocusLayers {
    /// Layers for a frame on `map`, reusing `kept` when it is already that size.
    fn for_frame(kept: Option<Self>, ships: MapFocus, map: &Surface) -> Option<Self> {
        let fits = |layer: &Surface| {
            (layer.width(), layer.height(), layer.scale()) == (map.width(), map.height(), map.scale())
        };
        match kept {
            Some(mut layers) if fits(&layers.focused) => {
                layers.ships = ships;
                layers.unfocused.clear();
                layers.focused.clear();
                Some(layers)
            }
            _ => Some(Self {
                ships,
                unfocused: Surface::new(map.width(), map.height(), map.scale())?,
                focused: Surface::new(map.width(), map.height(), map.scale())?,
            }),
        }
    }

    /// The layer `cmd` is drawn on.
    fn layer_for(&mut self, cmd: &DrawCommand) -> &mut Surface {
        let focused = command_entities(cmd).into_iter().flatten().any(|entity_id| self.ships.contains(entity_id));
        if focused { &mut self.focused } else { &mut self.unfocused }
    }

    /// Composites both layers onto `map` and empties them.
    fn flatten_onto(&mut self, map: &mut Surface) {
        let faint = PixmapPaint { opacity: UNFOCUSED_OPACITY, ..PixmapPaint::default() };
        map.draw_surface(0, 0, &self.unfocused, &faint);
        map.composite(0, 0, &self.focused);
        self.unfocused.clear();
        self.focused.clear();
    }
}

/// The ships `cmd` is drawn for: a ship's own icon, labels, bars, trail and ranges, its planes,
/// and the pings and supports that pass between two ships, which belong to both. Commands that
/// name no ship, such as shells, torpedoes, smoke, zones and the HUD, belong to none.
fn command_entities(cmd: &DrawCommand) -> [Option<EntityId>; 2] {
    match cmd {
        DrawCommand::Ship { entity_id, .. }
        | DrawCommand::HealthBar { entity_id, .. }
        | DrawCommand::DeadShip { entity_id, .. }
        | DrawCommand::CameraDirection { entity_id, .. }
        | DrawCommand::ConsumableRadius { entity_id, .. }
        | DrawCommand::ConsumableIcons { entity_id, .. }
        | DrawCommand::ShipConfigCircle { entity_id, .. }
        | DrawCommand::PositionTrail { entity_id, .. }
        | DrawCommand::SubmarineSurveillanceRadius { entity_id, .. }
        | DrawCommand::SubmarineStatus { entity_id, .. }
        | DrawCommand::SubmarineColor { entity_id, .. } => [Some(*entity_id), None],
        DrawCommand::Plane { owner_entity_id, .. } => [Some(*owner_entity_id), None],
        DrawCommand::PatrolRadius { plane_id, .. } => [Some(plane_id.owner_id()), None],
        DrawCommand::PingerWave { owner_id, .. } => [Some(*owner_id), None],
        DrawCommand::PingedShip { entity_id, owner_id, .. } => [Some(*entity_id), Some(*owner_id)],
        DrawCommand::SupportDelivery { caster_id, target_id, .. } => [Some(*caster_id), Some(*target_id)],
        DrawCommand::SupportBadge { entity_id, support, .. } => [Some(*entity_id), Some(support.caster_id)],
        DrawCommand::ShipAim { entity_id, target, .. } => [Some(*entity_id), target.map(|target| target.entity_id)],
        DrawCommand::ShotTracer { .. }
        | DrawCommand::ShotTracerTip { .. }
        | DrawCommand::SecondaryShotTracer { .. }
        | DrawCommand::SecondaryShotTracerTip { .. }
        | DrawCommand::Torpedo { .. }
        | DrawCommand::Smoke { .. }
        | DrawCommand::BuffZone { .. }
        | DrawCommand::CapturePoint { .. }
        | DrawCommand::Building { .. }
        | DrawCommand::WeatherZone { .. }
        | DrawCommand::Annotation { .. }
        | DrawCommand::TeamBuffs { .. }
        | DrawCommand::ScoreBar { .. }
        | DrawCommand::TeamAdvantage { .. }
        | DrawCommand::Timer { .. }
        | DrawCommand::PreBattleCountdown { .. }
        | DrawCommand::KillFeed { .. }
        | DrawCommand::ChatOverlay { .. }
        | DrawCommand::BattleResultOverlay { .. }
        | DrawCommand::StatsPanel { .. }
        | DrawCommand::StatsSilhouette { .. }
        | DrawCommand::StatsDamage { .. }
        | DrawCommand::StatsRibbons { .. }
        | DrawCommand::StatsActivityFeed { .. }
        | DrawCommand::TeamRoster { .. } => [None, None],
    }
}

impl RenderTarget for ImageTarget {
    fn begin_frame(&mut self) {
        // Everything outside the map is this one colour; the map is a layer
        // of its own, so that it can be drawn at a zoom without the rest of
        // the canvas moving.
        self.canvas.fill(tiny_skia::Color::from_rgba8(
            CANVAS_BACKGROUND[0],
            CANVAS_BACKGROUND[1],
            CANVAS_BACKGROUND[2],
            255,
        ));
        self.map_layer = self.map_base.clone();
        // The map art itself still has to reach the canvas, even for a frame
        // with nothing drawn on it.
        self.map_dirty = true;
        self.placed_labels.clear();
        self.regions.clear();
        let ships = self.roster_focus.map;
        self.focus_layers = if ships.is_empty() {
            None
        } else {
            FocusLayers::for_frame(self.focus_layers.take(), ships, &self.map_layer)
        };
    }

    fn draw(&mut self, cmd: &DrawCommand) {
        // With a ship in focus, a map element is drawn on whichever focus layer it belongs
        // to, swapped in as the map layer so that every arm below draws on it unchanged.
        if is_map_command(cmd)
            && let Some(mut layers) = self.focus_layers.take()
        {
            let layer = layers.layer_for(cmd);
            std::mem::swap(&mut self.map_layer, layer);
            self.draw(cmd);
            std::mem::swap(&mut self.map_layer, layer);
            self.focus_layers = Some(layers);
            return;
        }
        // Map elements go on the layer, which is the map's own rectangle;
        // everything else goes on the canvas, over whatever the layer holds.
        if is_map_command(cmd) {
            self.map_dirty = true;
        } else {
            self.flush_map();
        }
        let view = self.viewport;
        // What a map-space length is drawn at. Radii, icons, bars and the
        // labels beside them grow with the map; stroke widths do not, which
        // is what keeps a line readable at every zoom.
        let grow = view.zoom();
        match cmd {
            DrawCommand::ShotTracer { from, to, color } => {
                draw_line(
                    &mut self.map_layer,
                    view.x(from.x),
                    view.y(from.y),
                    view.x(to.x),
                    view.y(to.y),
                    *color,
                    1.0,
                    1.5,
                );
            }
            DrawCommand::ShotTracerTip { at, color } => {
                // A bit wider than the 1.5px tracer line so the ammo color is noticeable.
                draw_filled_circle(
                    &mut self.map_layer,
                    view.x(at.x),
                    view.y(at.y),
                    1.9 * grow,
                    *color,
                    crate::draw_command::SHOT_TIP_ALPHA,
                );
            }
            DrawCommand::SecondaryShotTracer { from, to, color } => {
                draw_line(
                    &mut self.map_layer,
                    view.x(from.x),
                    view.y(from.y),
                    view.x(to.x),
                    view.y(to.y),
                    *color,
                    crate::draw_command::SECONDARY_SHOT_ALPHA,
                    1.5,
                );
            }
            DrawCommand::SecondaryShotTracerTip { at, color } => {
                draw_filled_circle(
                    &mut self.map_layer,
                    view.x(at.x),
                    view.y(at.y),
                    1.9 * grow,
                    *color,
                    crate::draw_command::SECONDARY_SHOT_ALPHA,
                );
            }
            DrawCommand::Torpedo { pos, color } => {
                draw_filled_circle(&mut self.map_layer, view.x(pos.x), view.y(pos.y), 2.5 * grow, *color, 1.0);
            }
            DrawCommand::Smoke { pos, radius, color, alpha } => {
                draw_filled_circle(
                    &mut self.map_layer,
                    view.x(pos.x),
                    view.y(pos.y),
                    view.length(*radius as f32),
                    *color,
                    *alpha,
                );
            }
            DrawCommand::BuffZone { pos, radius, color, alpha, marker_name } => {
                let cx = view.x(pos.x);
                let cy = view.y(pos.y);
                let r = view.length(*radius as f32);
                // Filled circle
                draw_filled_circle(&mut self.map_layer, cx, cy, r, *color, *alpha);
                // Border ring
                draw_circle_outline(&mut self.map_layer, cx, cy, r, *color, 0.6, 1.5);
                // Draw powerup icon centered on zone
                if let Some(name) = marker_name
                    && let Some(icon) = self.powerup_icons.get(name.as_str())
                {
                    draw_icon(&mut self.map_layer, icon, cx, cy, grow);
                }
            }
            DrawCommand::CapturePoint { pos, radius, color, alpha, label, progress, invader_color, flag_icon } => {
                draw_capture_point(
                    &mut self.map_layer,
                    view.x(pos.x),
                    view.y(pos.y),
                    view.length(*radius as f32),
                    *color,
                    *alpha,
                    label,
                    *progress,
                    *invader_color,
                    flag_icon.as_deref(),
                    &self.fonts,
                    grow,
                );
            }
            DrawCommand::CameraDirection { pos, yaw, color, length, .. } => {
                let wedge = CameraDirectionWedge::new(*pos, *yaw, *length as f32);
                let corners = wedge.corners().map(|at| (view.x(at.x), view.y(at.y)));
                let alpha = (CAMERA_DIRECTION_ALPHA * 255.0) as u8;
                draw_run(&mut self.map_layer, &corners, true, true, [color[0], color[1], color[2], alpha], 0.0);
            }
            DrawCommand::Building { pos, color, icon_type, relation, .. } => {
                // Try to render an icon; fall back to a dot if no icon is available
                let icon_key = icon_type.map(|t| format!("{}_{}", t.icon_name(), relation.icon_suffix()));
                let icon = icon_key.as_ref().and_then(|k| self.building_icons.get(k));
                if let Some(icon) = icon {
                    draw_icon(&mut self.map_layer, icon, view.x(pos.x), view.y(pos.y), grow);
                } else {
                    draw_filled_circle(&mut self.map_layer, view.x(pos.x), view.y(pos.y), 2.5 * grow, *color, 1.0);
                }
            }
            DrawCommand::WeatherZone { pos, radius } => {
                // Semi-transparent light gray circle for weather zones (squalls/storms)
                draw_filled_circle(
                    &mut self.map_layer,
                    view.x(pos.x),
                    view.y(pos.y),
                    view.length(*radius as f32),
                    [255, 255, 255],
                    0.25,
                );
            }
            DrawCommand::Ship {
                pos,
                yaw,
                species,
                color,
                visibility,
                opacity,
                is_self,
                player_name,
                ship_name,
                is_detected_teammate,
                is_disconnected,
                name_color,
                ..
            } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);

                let Some(icon) = live_ship_icon(&self.ship_icons, species.as_deref(), *visibility, *is_self) else {
                    return;
                };

                self.ship_icon_rasterizer.draw(
                    &mut self.map_layer,
                    icon,
                    x,
                    y,
                    *yaw,
                    *color,
                    *opacity,
                    grow,
                    *is_detected_teammate,
                    *is_disconnected,
                );
                draw_ship_labels(
                    &mut self.map_layer,
                    x,
                    y,
                    player_name.as_deref(),
                    ship_name.as_deref(),
                    *name_color,
                    &self.fonts,
                    grow,
                );
            }
            DrawCommand::HealthBar {
                pos, fraction, fill_color, background_color, background_alpha, health, ..
            } => {
                let (fill, chunk) = match health {
                    Some(track) => (track.fill(self.animation), track.damage_chunk(self.animation)),
                    None => (*fraction, *fraction),
                };
                draw_health_bar(
                    &mut self.map_layer,
                    view.x(pos.x),
                    view.y(pos.y),
                    fill,
                    chunk,
                    *fill_color,
                    *background_color,
                    *background_alpha,
                    grow,
                );
            }
            DrawCommand::SubmarineStatus { pos, battery, depth, has_hp_bar, .. } => {
                draw_submarine_status(
                    &mut self.map_layer,
                    view.x(pos.x),
                    view.y(pos.y),
                    battery.map(|fraction| fraction.value()),
                    depth.value(),
                    *has_hp_bar,
                    &self.fonts,
                    grow,
                );
            }
            DrawCommand::DeadShip { pos, yaw, species, color, is_self, player_name, ship_name, sinking, .. } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);

                // The live icon shrinks and fades as the marker fades in.
                let shown =
                    sinking.map_or(1.0, |sinking| transition::eased(self.animation, sinking.at, transition::SETTLE));
                if let Some(sinking) = sinking
                    && shown < 1.0
                    && let Some(live) =
                        live_ship_icon(&self.ship_icons, species.as_deref(), sinking.visibility, *is_self)
                {
                    let size = 1.0 + (transition::SINK_SCALE - 1.0) * shown;
                    self.ship_icon_rasterizer.draw(
                        &mut self.map_layer,
                        live,
                        x,
                        y,
                        *yaw,
                        sinking.color,
                        sinking.opacity * (1.0 - shown),
                        grow * size,
                        false,
                        false,
                    );
                }

                let fallback_key = if *is_self { "Auxiliary_dead_self" } else { "Auxiliary_dead" };
                let icon = if let Some(sp) = species.as_ref() {
                    let variant_key = if *is_self { format!("{}_dead_self", sp) } else { format!("{}_dead", sp) };
                    self.ship_icons
                        .get(&variant_key)
                        .or_else(|| self.ship_icons.get(sp.as_str()))
                        .or_else(|| self.ship_icons.get(fallback_key))
                } else {
                    self.ship_icons.get(fallback_key)
                };

                let Some(icon) = icon else {
                    return;
                };

                self.ship_icon_rasterizer.draw(
                    &mut self.map_layer,
                    icon,
                    x,
                    y,
                    *yaw,
                    *color,
                    shown,
                    grow,
                    false,
                    false,
                );
                draw_ship_labels(
                    &mut self.map_layer,
                    x,
                    y,
                    player_name.as_deref(),
                    ship_name.as_deref(),
                    None,
                    &self.fonts,
                    grow,
                );
            }
            DrawCommand::Plane { pos, icon_key, player_name, ship_name, .. } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);
                let Some(icon) = self.plane_icons.get(icon_key.as_str()) else {
                    tracing::warn!(icon_key = icon_key.as_str(), "Missing plane icon, skipping");
                    return;
                };
                draw_icon(&mut self.map_layer, icon, x, y, grow);
                draw_ship_labels(
                    &mut self.map_layer,
                    x,
                    y,
                    player_name.as_deref(),
                    ship_name.as_deref(),
                    None,
                    &self.fonts,
                    grow,
                );
            }
            DrawCommand::ConsumableRadius { pos, radius_px, color, alpha, .. }
            | DrawCommand::SubmarineSurveillanceRadius { pos, radius_px, color, alpha, .. } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);
                let radius = view.length(*radius_px as f32);
                // Semi-transparent filled circle
                draw_filled_circle(&mut self.map_layer, x, y, radius, *color, *alpha);
                // Outline for visibility
                draw_circle_outline(&mut self.map_layer, x, y, radius, *color, 0.5, 2.0);
            }
            DrawCommand::PingerWave { origin, front, color, .. } => {
                draw_line(
                    &mut self.map_layer,
                    view.x(origin.x),
                    view.y(origin.y),
                    view.x(front.x),
                    view.y(front.y),
                    *color,
                    crate::draw_command::PINGER_TRACE_ALPHA,
                    crate::draw_command::PINGER_TRACE_WIDTH,
                );
                if let Some(shape) = crate::draw_command::PingerWaveFront::new(*origin, *front) {
                    let points: Vec<(f32, f32)> = shape.points.iter().map(|p| (view.x(p.x), view.y(p.y))).collect();
                    let alpha = (crate::draw_command::PINGER_FRONT_ALPHA * 255.0).round() as u8;
                    draw_run(
                        &mut self.map_layer,
                        &points,
                        false,
                        false,
                        [color[0], color[1], color[2], alpha],
                        crate::draw_command::PINGER_FRONT_WIDTH,
                    );
                }
            }
            DrawCommand::PingedShip {
                pos,
                yaw,
                source_bearing,
                ring,
                hits,
                remaining,
                lifetime,
                age,
                color,
                fade,
                ..
            } => {
                let opacity = fade.opacity(self.animation);
                if opacity <= 0.0 {
                    return;
                }
                let marks = crate::draw_command::PingMarkArcs::new(
                    *pos,
                    *yaw,
                    *source_bearing,
                    *ring,
                    *hits,
                    *remaining,
                    *lifetime,
                    *age,
                );
                let alpha = (crate::draw_command::PING_MARK_ALPHA * opacity * 255.0).round() as u8;
                let width = marks.width * fade.scale(self.animation);
                for arc in &marks.arcs {
                    let points: Vec<(f32, f32)> = arc.iter().map(|p| (view.x(p.x), view.y(p.y))).collect();
                    draw_run(&mut self.map_layer, &points, false, false, [color[0], color[1], color[2], alpha], width);
                }
            }
            DrawCommand::SubmarineColor { pos, color, .. } => {
                let (left, top, width, height) = crate::draw_command::submarine_color_bar(*pos);
                draw_filled_rect(
                    &mut self.map_layer,
                    view.x(left),
                    view.y(top),
                    view.length(width),
                    view.length(height),
                    *color,
                    1.0,
                );
            }
            DrawCommand::ShipAim { from, to, color, target, .. } => {
                let shape = crate::draw_command::AimShape::new(*from, *to, target.as_ref());
                let alpha = crate::draw_command::AIM_ALPHA;
                let width = crate::draw_command::AIM_LINE_WIDTH;
                for (start, end) in shape.dashes.iter().chain(&shape.crosshair) {
                    let (x1, y1, x2, y2) = (view.x(start.x), view.y(start.y), view.x(end.x), view.y(end.y));
                    draw_line(&mut self.map_layer, x1, y1, x2, y2, *color, alpha, width);
                }
                if let Some((center, radius)) = shape.ring {
                    let (x, y, r) = (view.x(center.x), view.y(center.y), view.length(radius));
                    draw_circle_outline(&mut self.map_layer, x, y, r, *color, alpha, width);
                }
            }
            DrawCommand::SupportDelivery { from, to, color, .. } => {
                for (start, end) in crate::draw_command::support_dashes(*from, *to) {
                    draw_line(
                        &mut self.map_layer,
                        view.x(start.x),
                        view.y(start.y),
                        view.x(end.x),
                        view.y(end.y),
                        *color,
                        crate::draw_command::SUPPORT_LINE_ALPHA,
                        crate::draw_command::SUPPORT_LINE_WIDTH,
                    );
                }
            }
            DrawCommand::SupportBadge { entity_id, pos, support, phase, active, fade } => {
                let opacity = fade.opacity(self.animation);
                if opacity <= 0.0 {
                    return;
                }
                let size = fade.scale(self.animation);
                let badge = crate::draw_command::SupportBadgeShape::new(*pos, *phase, active.len());
                let center = badge.center;
                // A badge appearing grows out of its own center.
                let place = |point: crate::map_data::MinimapPos| {
                    (view.x(center.x + (point.x - center.x) * size), view.y(center.y + (point.y - center.y) * size))
                };
                let (x, y) = place(center);
                let consumable_icons = &self.consumable_icons;
                let fonts = &self.fonts;
                // Room past the badge's own bounds for the countdown arc's stroke.
                const STROKE_ROOM: f32 = 3.0;
                let [left, top, width, height] = badge.bounds();
                let bounds = [
                    view.x(left) - STROKE_ROOM,
                    view.y(top) - STROKE_ROOM,
                    view.length(width) + 2.0 * STROKE_ROOM,
                    view.length(height) + 2.0 * STROKE_ROOM,
                ];
                draw_faded(&mut self.map_layer, opacity, bounds, |layer| {
                    draw_filled_circle(
                        layer,
                        x,
                        y,
                        view.length(badge.radius * size),
                        support.color,
                        crate::draw_command::SUPPORT_BADGE_DISC_ALPHA,
                    );
                    if let Some(icon) = consumable_icons.get(support.icon_key.as_str()) {
                        let icon_opacity = match phase {
                            crate::draw_command::SupportPhase::Delivery => {
                                crate::draw_command::SUPPORT_DELIVERY_ICON_ALPHA
                            }
                            crate::draw_command::SupportPhase::Timed { .. }
                            | crate::draw_command::SupportPhase::Unlimited => 1.0,
                        };
                        draw_icon_sized(layer, icon, x, y, view.length(badge.icon_size * size), icon_opacity);
                    }
                    let points: Vec<(f32, f32)> = badge.countdown.iter().map(|point| place(*point)).collect();
                    draw_run(
                        layer,
                        &points,
                        false,
                        false,
                        [255, 255, 255, 255],
                        crate::draw_command::SUPPORT_ARC_WIDTH,
                    );
                    if let Some(chip) = &badge.count_chip {
                        let (cx, cy) = place(chip.center);
                        let radius = view.length(chip.radius * size);
                        draw_filled_circle(
                            layer,
                            cx,
                            cy,
                            radius,
                            crate::draw_command::SUPPORT_COUNT_RGB,
                            crate::draw_command::SUPPORT_COUNT_ALPHA,
                        );
                        let label = FittedText::whole(
                            fonts,
                            &chip.label,
                            view.length(crate::draw_command::SUPPORT_COUNT_TEXT_SIZE * size),
                        );
                        let line = roster::Area { x: cx - radius, y: cy - radius, w: radius * 2.0, h: radius * 2.0 };
                        label.draw(layer, [255, 255, 255], cx - label.width * 0.5, line);
                    }
                });
                if !active.is_empty() && !fade.is_ended() {
                    let [left, top, width, height] = badge.bounds();
                    let drawn = [view.x(left), view.y(top), view.length(width), view.length(height)];
                    if let Some(rect) = self.map_rect_on_canvas(drawn) {
                        self.regions.push(DrawnRegion { rect, kind: RegionKind::MapSupport { entity_id: *entity_id } });
                    }
                }
            }
            DrawCommand::PatrolRadius { pos, radius_px, color, alpha, .. } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);
                // Filled circle only, no outline
                draw_filled_circle(&mut self.map_layer, x, y, view.length(*radius_px as f32), *color, *alpha);
            }
            DrawCommand::ConsumableIcons { pos, icon_keys, has_hp_bar, .. } => {
                let x = view.x(pos.x).round() as i32;
                let y = view.y(pos.y).round() as i32;
                let below = if *has_hp_bar { 37.0 } else { 35.0 };
                let base_y = y + (below * grow).round() as i32;
                let icon_size = (28.0 * grow).round().max(1.0) as i32;
                let gap = (1.0 * grow).round().max(1.0) as i32;
                let count = icon_keys.len() as i32;
                let total_w = count * icon_size + (count - 1) * gap;
                let start_x = x - total_w / 2 + icon_size / 2;
                for (i, icon_key) in icon_keys.iter().enumerate() {
                    if let Some(icon) = self.consumable_icons.get(icon_key.as_str()) {
                        let ix = start_x + i as i32 * (icon_size + gap);
                        draw_icon(&mut self.map_layer, icon, ix as f32, base_y as f32, grow);
                    }
                }
            }
            DrawCommand::ScoreBar {
                team0,
                team1,
                team0_color,
                team1_color,
                max_score,
                team0_timer,
                team1_timer,
                advantage,
                team0_track,
                team1_track,
            } => {
                let bar = |track: &Option<Arc<transition::Track<f32>>>, score: i32| {
                    track.as_ref().map_or(score as f32, |track| track.shown(self.animation, transition::SETTLE))
                };
                let (team0_bar, team1_bar) = (bar(team0_track, *team0), bar(team1_track, *team1));
                let advantage_label = advantage
                    .map(|(level, _)| self.text_resolver.resolve(&TranslatableText::Advantage(level)))
                    .unwrap_or_default();
                let advantage_team = advantage.map(|(_, team)| team as i32).unwrap_or(-1);
                draw_score_bar(
                    &mut self.canvas,
                    *team0,
                    *team1,
                    team0_bar,
                    team1_bar,
                    *team0_color,
                    *team1_color,
                    *max_score,
                    team0_timer.as_deref(),
                    team1_timer.as_deref(),
                    &advantage_label,
                    advantage_team,
                    &self.fonts,
                    self.hud_width,
                );
            }
            DrawCommand::TeamAdvantage { .. } => {
                // Advantage is now rendered inline in the score bar;
                // this command is retained for consumers that want the breakdown data.
            }
            DrawCommand::Timer { time_remaining, elapsed, remaining } => {
                let countdown = timer_countdown(*time_remaining, *remaining);
                draw_timer(&mut self.canvas, countdown, *elapsed, &self.fonts, self.hud_width);
            }
            DrawCommand::PreBattleCountdown { seconds } => {
                draw_pre_battle_countdown(
                    &mut self.canvas,
                    *seconds,
                    &self.fonts,
                    &*self.text_resolver,
                    self.hud_width,
                );
            }
            DrawCommand::TeamBuffs { friendly_buffs, enemy_buffs } => {
                let icon_size = 16i32;
                let gap = 2i32;
                let buff_y = HUD_HEIGHT as i32;
                let count_scale = self.fonts.scale(10.0);

                // Friendly buffs: left side of the minimap (shifted right by
                // the roster gutter when team rosters are on).
                let mut x = self.map_x_offset as i32 + 4i32;
                for (marker, count) in friendly_buffs {
                    if let Some(icon) = self.powerup_icons.get(marker.as_str()) {
                        let resized = image::imageops::resize(
                            icon,
                            icon_size as u32,
                            icon_size as u32,
                            image::imageops::FilterType::Nearest,
                        );
                        draw_icon(
                            &mut self.canvas,
                            &resized,
                            (x + icon_size / 2) as f32,
                            (buff_y + icon_size / 2) as f32,
                            1.0,
                        );
                        if *count > 1 {
                            let label = format!("{}", count);
                            draw_text_shadow(
                                &mut self.canvas,
                                [255, 255, 255],
                                x + icon_size,
                                buff_y + 4,
                                count_scale,
                                &self.fonts.primary,
                                &label,
                            );
                            let (tw, _) = text_size(count_scale, &self.fonts.primary, &label);
                            x += icon_size + tw as i32 + gap;
                        } else {
                            x += icon_size + gap;
                        }
                    }
                }

                // Enemy buffs: right side, starting from the minimap's right
                // edge (map_x_offset + map_width) rather than the canvas edge.
                let width = (self.map_x_offset + self.map_width) as i32;
                let mut x = width - 4;
                for (marker, count) in enemy_buffs {
                    if let Some(icon) = self.powerup_icons.get(marker.as_str()) {
                        let resized = image::imageops::resize(
                            icon,
                            icon_size as u32,
                            icon_size as u32,
                            image::imageops::FilterType::Nearest,
                        );
                        if *count > 1 {
                            let label = format!("{}", count);
                            let (tw, _) = text_size(count_scale, &self.fonts.primary, &label);
                            x -= tw as i32;
                            draw_text_shadow(
                                &mut self.canvas,
                                [255, 255, 255],
                                x,
                                buff_y + 4,
                                count_scale,
                                &self.fonts.primary,
                                &label,
                            );
                            x -= icon_size;
                        } else {
                            x -= icon_size;
                        }
                        draw_icon(
                            &mut self.canvas,
                            &resized,
                            (x + icon_size / 2) as f32,
                            (buff_y + icon_size / 2) as f32,
                            1.0,
                        );
                        x -= gap;
                    }
                }
            }
            DrawCommand::Annotation { shape, color, width } => {
                let rgb = [color[0], color[1], color[2]];
                let alpha = color[3] as f32 / 255.0;
                // A drawn line thickens with the map it was drawn on, so its
                // width is a map length rather than a stroke width.
                let drawn_width = width * grow;
                match shape {
                    AnnotationShape::Polyline { points } => {
                        let points: Vec<(f32, f32)> = points.iter().map(|at| (view.x(at.x), view.y(at.y))).collect();
                        draw_run(&mut self.map_layer, &points, false, false, *color, drawn_width);
                    }
                    AnnotationShape::Polygon { points, filled } => {
                        let points: Vec<(f32, f32)> = points.iter().map(|at| (view.x(at.x), view.y(at.y))).collect();
                        draw_run(&mut self.map_layer, &points, true, *filled, *color, drawn_width);
                    }
                    AnnotationShape::Circle { center, radius, filled } => {
                        let (x, y) = (view.x(center.x), view.y(center.y));
                        let radius = view.length(*radius);
                        if *filled {
                            draw_filled_circle(&mut self.map_layer, x, y, radius, rgb, alpha);
                        } else {
                            draw_circle_outline(&mut self.map_layer, x, y, radius, rgb, alpha, drawn_width);
                        }
                    }
                    AnnotationShape::Label { at, text, size, anchor } => {
                        let font = self.fonts.font_for_text(text);
                        let scale = self.fonts.scale(view.length(*size));
                        let (text_width, text_height) = text_size(scale, font, text);
                        let left = match anchor {
                            LabelAnchor::Center => view.x(at.x) - text_width as f32 / 2.0,
                            LabelAnchor::Left => view.x(at.x),
                        };
                        let top = view.y(at.y) - text_height as f32 / 2.0;
                        draw_outlined_text(&mut self.map_layer, rgb, left as i32, top as i32, scale, font, text);
                    }
                }
            }
            DrawCommand::PositionTrail { points, .. } => {
                for (pos, color) in points {
                    draw_filled_circle(&mut self.map_layer, view.x(pos.x), view.y(pos.y), grow, *color, 1.0);
                }
            }
            DrawCommand::ShipConfigCircle { pos, radius_px, color, alpha, dashed, label, .. } => {
                let x = view.x(pos.x);
                let y = view.y(pos.y);
                let r = view.length(*radius_px);
                if *dashed {
                    draw_dashed_circle(&mut self.map_layer, x, y, r, *color, *alpha, 1.0);
                } else {
                    draw_circle_outline(&mut self.map_layer, x, y, r, *color, *alpha, 1.0);
                }
                if let Some(text) = label {
                    let font = self.fonts.font_for_text(text);
                    let scale = self.fonts.scale(11.0 * grow);
                    let (tw, th) = text_size(scale, font, text);
                    let tw = tw as i32;
                    let th = th as i32;
                    let cx = x as i32;
                    let cy = y as i32;
                    let ri = r as i32;
                    let gap = (3.0 * grow).round().max(1.0) as i32;

                    // 8 candidate angles: top, top-right, right, bottom-right, bottom, bottom-left, left, top-left
                    let candidates: [(f32, f32); 8] = [
                        (0.0, -1.0),      // top
                        (0.707, -0.707),  // top-right
                        (1.0, 0.0),       // right
                        (0.707, 0.707),   // bottom-right
                        (0.0, 1.0),       // bottom
                        (-0.707, 0.707),  // bottom-left
                        (-1.0, 0.0),      // left
                        (-0.707, -0.707), // top-left
                    ];

                    let compute_rect = |cos: f32, sin: f32| -> [i32; 4] {
                        let ax = cx + ((ri + gap) as f32 * cos) as i32;
                        let ay = cy + ((ri + gap) as f32 * sin) as i32;
                        let lx = if cos < -0.3 {
                            ax - tw
                        } else if cos > 0.3 {
                            ax
                        } else {
                            ax - tw / 2
                        };
                        let ly = if sin < -0.3 {
                            ay - th
                        } else if sin > 0.3 {
                            ay
                        } else {
                            ay - th / 2
                        };
                        [lx, ly, tw, th]
                    };

                    let rects_overlap = |a: &[i32; 4], b: &[i32; 4]| -> bool {
                        a[0] < b[0] + b[2] && a[0] + a[2] > b[0] && a[1] < b[1] + b[3] && a[1] + a[3] > b[1]
                    };

                    let mut best = compute_rect(candidates[0].0, candidates[0].1);
                    for &(cos, sin) in &candidates {
                        let rect = compute_rect(cos, sin);
                        let overlaps = self.placed_labels.iter().any(|prev| rects_overlap(prev, &rect));
                        if !overlaps {
                            best = rect;
                            break;
                        }
                    }

                    self.placed_labels.push(best);
                    draw_text_shadow(&mut self.map_layer, *color, best[0], best[1], scale, font, text);
                }
            }
            DrawCommand::KillFeed { entries, arrival } => {
                draw_kill_feed(
                    &mut self.canvas,
                    entries,
                    &self.fonts,
                    &self.ship_icons,
                    &self.death_cause_icons,
                    self.map_x_offset + self.map_width,
                    *arrival,
                    self.animation,
                );
            }
            DrawCommand::ChatOverlay { entries } => {
                draw_chat_overlay(
                    &mut self.canvas,
                    entries,
                    &self.fonts,
                    &self.ship_icons,
                    HUD_HEIGHT,
                    self.map_x_offset,
                );
            }
            DrawCommand::BattleResultOverlay { result, finish_type, color, subtitle_above } => {
                let text = self.text_resolver.resolve(&TranslatableText::BattleResult(*result));
                let subtitle = finish_type
                    .as_ref()
                    .map(|ft| self.text_resolver.resolve(&TranslatableText::FinishType(ft.clone())).to_uppercase());
                draw_battle_result_overlay(
                    &mut self.canvas,
                    &text,
                    subtitle.as_deref(),
                    *color,
                    *subtitle_above,
                    &self.fonts,
                    self.hud_width,
                );
            }
            DrawCommand::StatsPanel { x, width } => {
                // Dark background for the stats panel area
                draw_filled_rect(
                    &mut self.canvas,
                    *x as f32,
                    0.0,
                    *width as f32,
                    CANVAS_HEIGHT as f32,
                    [30, 34, 42],
                    0.96,
                );
                // Subtle left border
                draw_line(&mut self.canvas, *x as f32, 0.0, *x as f32, CANVAS_HEIGHT as f32, [55, 60, 72], 0.8, 1.0);
            }
            DrawCommand::StatsSilhouette {
                x,
                y,
                width,
                height,
                ship_param_id: _,
                hp,
                heal_availability,
                player_name,
                clan_tag,
                clan_color,
                ship_name,
                silhouette,
            } => {
                let padding = 8;
                let inner_x = *x + padding;
                let inner_w = *width - padding * 2;

                // Draw clan tag + player name, and ship name above the silhouette
                let _name_scale = self.fonts.scale(12.0);
                let _small_scale = self.fonts.scale(10.0);
                let mut label_y = *y + 2;

                if player_name.is_some() || clan_tag.as_ref().is_some_and(|t| !t.is_empty()) {
                    let clan_prefix = clan_tag.as_ref().filter(|t| !t.is_empty()).map(|t| format!("[{t}] "));
                    let name_part = player_name.as_deref().unwrap_or("");

                    let (name_font, name_font_scale) = self.fonts.font_and_scale(name_part, 12.0);

                    // Measure total width for centering
                    let clan_w =
                        clan_prefix.as_ref().map(|cp| text_size(name_font_scale, name_font, cp).0).unwrap_or(0);
                    let name_w =
                        if !name_part.is_empty() { text_size(name_font_scale, name_font, name_part).0 } else { 0 };
                    let total_w = clan_w + name_w;
                    let mut cx = inner_x + (inner_w - total_w as i32) / 2;

                    if let Some(ref cp) = clan_prefix {
                        let cc = clan_color.unwrap_or([255, 255, 255]);
                        draw_text_shadow(&mut self.canvas, cc, cx, label_y, name_font_scale, name_font, cp);
                        cx += clan_w as i32;
                    }
                    if !name_part.is_empty() {
                        draw_text_shadow(
                            &mut self.canvas,
                            [255, 255, 255],
                            cx,
                            label_y,
                            name_font_scale,
                            name_font,
                            name_part,
                        );
                    }
                    label_y += 13;
                }
                if let Some(name) = ship_name {
                    let (ship_font, ship_font_scale) = self.fonts.font_and_scale(name, 10.0);
                    let (tw, _) = text_size(ship_font_scale, ship_font, name);
                    let tx = inner_x + (inner_w - tw as i32) / 2;
                    draw_text_shadow(&mut self.canvas, [180, 180, 180], tx, label_y, ship_font_scale, ship_font, name);
                    label_y += 13;
                }

                // Draw silhouette: gray base + colored HP + white healable overlay
                let sil_y = label_y + 1;
                let sil_h = (*y + *height - 18 - sil_y).max(20);
                if let Some(sil_img) = silhouette {
                    // Scale silhouette to fit the available area
                    let aspect = sil_img.width() as f32 / sil_img.height() as f32;
                    let fit_w = inner_w as u32;
                    let fit_h = sil_h as u32;
                    let (draw_w, draw_h) = if aspect > (fit_w as f32 / fit_h as f32) {
                        (fit_w, (fit_w as f32 / aspect) as u32)
                    } else {
                        ((fit_h as f32 * aspect) as u32, fit_h)
                    };
                    let draw_w = draw_w.max(1);
                    let draw_h = draw_h.max(1);

                    // Charcoal silhouette base (remainder = unhealable lost HP shows through)
                    let base_sil = tint_silhouette(sil_img, crate::draw_command::SILHOUETTE_BASE_RGB);
                    let resized_base =
                        image::imageops::resize(&base_sil, draw_w, draw_h, image::imageops::FilterType::Triangle);
                    let sil_x = inner_x + (inner_w - draw_w as i32) / 2;
                    let sil_cy = sil_y + (sil_h - draw_h as i32) / 2;
                    draw_icon_at(&mut self.canvas, &resized_base, sil_x, sil_cy);

                    if let Some(hp) = hp {
                        let regions = crate::panel_math::silhouette_regions(
                            hp.current,
                            hp.healable,
                            hp.healable_per_charge,
                            hp.max,
                        );

                        // Colored region: current HP portion
                        let hp_color = hp_bar_color_lerp(hp.fraction());
                        let hp_sil = tint_silhouette(sil_img, hp_color);
                        let resized_hp =
                            image::imageops::resize(&hp_sil, draw_w, draw_h, image::imageops::FilterType::Triangle);
                        let colored_px = (draw_w as f32 * regions.colored) as u32;
                        if colored_px > 0 {
                            let cropped = image::imageops::crop_imm(&resized_hp, 0, 0, colored_px, draw_h).to_image();
                            draw_icon_at(&mut self.canvas, &cropped, sil_x, sil_cy);
                        }

                        // Healable region: bright = HP the next heal charge restores,
                        // dim = the regenerable pool beyond that charge. Gray when a
                        // heal is ready, white while healing, hidden when unavailable.
                        if let Some(color) = heal_availability.healable_rgb() {
                            let mut draw_region = |fraction_start: f32, fraction_w: f32, tint: [u8; 3]| {
                                let region_x = (draw_w as f32 * fraction_start) as u32;
                                let region_w = (draw_w as f32 * fraction_w) as u32;
                                if region_w > 0 {
                                    let region_sil = tint_silhouette(sil_img, tint);
                                    let resized_region = image::imageops::resize(
                                        &region_sil,
                                        draw_w,
                                        draw_h,
                                        image::imageops::FilterType::Triangle,
                                    );
                                    let cropped =
                                        image::imageops::crop_imm(&resized_region, region_x, 0, region_w, draw_h)
                                            .to_image();
                                    draw_icon_at(&mut self.canvas, &cropped, sil_x + region_x as i32, sil_cy);
                                }
                            };
                            draw_region(regions.colored, regions.healable_bright, color);
                            draw_region(
                                regions.colored + regions.healable_bright,
                                regions.healable_dim,
                                crate::panel_math::darken(color, 0.5),
                            );
                        }
                    }
                }

                // HP text: "12,345 / 42,750"
                if let Some(hp) = hp {
                    let hp_text = format!("{} / {}", format_number(hp.current as i64), format_number(hp.max as i64));
                    let hp_scale = self.fonts.scale(14.0);
                    let (tw, _) = text_size(hp_scale, &self.fonts.primary, &hp_text);
                    let hp_text_x = inner_x + (inner_w - tw as i32) / 2;
                    draw_text_shadow(
                        &mut self.canvas,
                        [220, 220, 220],
                        hp_text_x,
                        *y + *height - 14,
                        hp_scale,
                        &self.fonts.primary,
                        &hp_text,
                    );
                }
            }
            DrawCommand::StatsDamage {
                x,
                y,
                width,
                breakdowns,
                damage_spotting,
                spotting_breakdowns,
                damage_potential,
                potential_breakdowns,
            } => {
                let padding = 8;
                let inner_x = *x + padding;
                let indent_x = inner_x + 12;
                let header_scale = self.fonts.scale(16.0);
                let breakdown_scale = self.fonts.scale(13.0);
                let header_row_h = 22;
                let breakdown_row_h = 18;
                let right_x = *x + *width - padding;

                let mut cur_y = *y + 4;

                // Total enemy damage header
                let total_damage: f64 = breakdowns.iter().map(|e| e.damage).sum();
                draw_text_shadow(
                    &mut self.canvas,
                    [200, 200, 200],
                    inner_x,
                    cur_y,
                    header_scale,
                    &self.fonts.primary,
                    "DMG",
                );
                let total_str = format_number(total_damage as i64);
                let (tw, _) = text_size(header_scale, &self.fonts.primary, &total_str);
                draw_text_shadow(
                    &mut self.canvas,
                    [255, 220, 100],
                    right_x - tw as i32,
                    cur_y,
                    header_scale,
                    &self.fonts.primary,
                    &total_str,
                );
                cur_y += header_row_h;

                // Indented breakdown rows
                for entry in breakdowns.iter() {
                    let color = damage_label_color_rgb(&entry.label);
                    draw_text_shadow(
                        &mut self.canvas,
                        [140, 140, 140],
                        indent_x,
                        cur_y,
                        breakdown_scale,
                        &self.fonts.primary,
                        &entry.label,
                    );
                    let val_str = format_number(entry.damage as i64);
                    let (tw, _) = text_size(breakdown_scale, &self.fonts.primary, &val_str);
                    draw_text_shadow(
                        &mut self.canvas,
                        color,
                        right_x - tw as i32,
                        cur_y,
                        breakdown_scale,
                        &self.fonts.primary,
                        &val_str,
                    );
                    cur_y += breakdown_row_h;
                }

                // Spotting + Potential with sub-breakdowns
                let summary_sections: [(&str, f64, &[_], [u8; 3]); 2] = [
                    ("SPOT", *damage_spotting, spotting_breakdowns, [120u8, 200, 255]),
                    ("POT", *damage_potential, potential_breakdowns, [180, 180, 180]),
                ];
                for (label, total, sub_breakdowns, color) in &summary_sections {
                    // Header row
                    draw_text_shadow(
                        &mut self.canvas,
                        [140, 140, 140],
                        inner_x,
                        cur_y,
                        breakdown_scale,
                        &self.fonts.primary,
                        label,
                    );
                    let val_str = format_number(*total as i64);
                    let (tw, _) = text_size(breakdown_scale, &self.fonts.primary, &val_str);
                    draw_text_shadow(
                        &mut self.canvas,
                        *color,
                        right_x - tw as i32,
                        cur_y,
                        breakdown_scale,
                        &self.fonts.primary,
                        &val_str,
                    );
                    cur_y += breakdown_row_h;

                    // Sub-breakdown rows
                    for entry in sub_breakdowns.iter() {
                        let sub_color = damage_label_color_rgb(&entry.label);
                        draw_text_shadow(
                            &mut self.canvas,
                            [140, 140, 140],
                            indent_x,
                            cur_y,
                            breakdown_scale,
                            &self.fonts.primary,
                            &entry.label,
                        );
                        let sub_val_str = format_number(entry.damage as i64);
                        let (tw, _) = text_size(breakdown_scale, &self.fonts.primary, &sub_val_str);
                        draw_text_shadow(
                            &mut self.canvas,
                            sub_color,
                            right_x - tw as i32,
                            cur_y,
                            breakdown_scale,
                            &self.fonts.primary,
                            &sub_val_str,
                        );
                        cur_y += breakdown_row_h;
                    }
                }
            }
            DrawCommand::StatsRibbons { x, y, width, ribbons } => {
                use crate::draw_command::STATS_RIBBON_CELL_W;
                use crate::draw_command::STATS_RIBBON_ICON;
                use crate::draw_command::STATS_RIBBON_ROW_H;
                let padding = 8;
                let inner_x = *x + padding;
                let inner_w = *width - padding * 2;
                let scale = self.fonts.scale(14.0);
                let icon_h = STATS_RIBBON_ICON;
                let cell_w = STATS_RIBBON_CELL_W;
                let gap = 2;

                let mut cur_x = inner_x;
                let mut cur_y = *y;
                for rc in ribbons.iter() {
                    // Fixed-width cell, wrapping by whole cells, matching the
                    // emitter's `inner_w / cell_w` row math so the activity feed
                    // below never overlaps a wrapped row.
                    if cur_x > inner_x && cur_x + cell_w > inner_x + inner_w {
                        cur_x = inner_x;
                        cur_y += STATS_RIBBON_ROW_H;
                    }
                    let sub_key = format!("sub{}", rc.icon_key);
                    let icon = if rc.is_subribbon {
                        self.subribbon_icons.get(&sub_key).or_else(|| self.ribbon_icons.get(rc.icon_key.as_str()))
                    } else {
                        self.ribbon_icons.get(rc.icon_key.as_str()).or_else(|| self.subribbon_icons.get(&sub_key))
                    };
                    let count_str = format!("x{}", rc.count);
                    let (_, th) = text_size(scale, &self.fonts.primary, &count_str);

                    // Icon at fixed height, aspect-preserved width (ribbon icons
                    // are wide); fall back to a truncated name when missing.
                    let lead_w = if let Some(img) = icon {
                        let w = if img.height() > 0 {
                            ((icon_h as f32 * img.width() as f32 / img.height() as f32).round() as i32).max(1)
                        } else {
                            icon_h
                        };
                        let resized = image::imageops::resize(
                            img,
                            w as u32,
                            icon_h as u32,
                            image::imageops::FilterType::Lanczos3,
                        );
                        draw_icon_at(&mut self.canvas, &resized, cur_x, cur_y);
                        w
                    } else {
                        let label: String = rc.display_name.chars().take(8).collect();
                        let (lw, _) = text_size(scale, &self.fonts.primary, &label);
                        draw_text_shadow(
                            &mut self.canvas,
                            [180, 180, 180],
                            cur_x,
                            cur_y,
                            scale,
                            &self.fonts.primary,
                            &label,
                        );
                        lw as i32
                    };
                    let count_y = cur_y + (icon_h - th as i32) / 2;
                    draw_text_shadow(
                        &mut self.canvas,
                        [255, 255, 255],
                        cur_x + lead_w + gap,
                        count_y,
                        scale,
                        &self.fonts.primary,
                        &count_str,
                    );
                    cur_x += cell_w;
                }
            }
            DrawCommand::StatsActivityFeed { x, y, width, height, entries } => {
                let assets = FeedAssets {
                    fonts: &self.fonts,
                    ship_icons: &self.ship_icons,
                    death_cause_icons: &self.death_cause_icons,
                };
                draw_activity_feed(&mut self.canvas, *x, *y, *width, *height, entries, &assets);
            }
            DrawCommand::TeamRoster { side, x, y, width, height, rows } => {
                draw_team_roster(
                    &mut self.canvas,
                    *side,
                    *x,
                    *y,
                    *width,
                    *height,
                    rows,
                    &RosterAssets {
                        fonts: &self.fonts,
                        ship_icons: &self.ship_icons,
                        consumable_icons: &self.consumable_icons,
                        death_cause_icons: &self.death_cause_icons,
                        text_resolver: self.text_resolver.as_ref(),
                        clock: self.animation,
                    },
                    self.roster_focus,
                    &mut self.regions,
                );
            }
        }
    }

    fn end_frame(&mut self) {
        self.flush_map();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_command::BatteryFraction;
    use crate::map_data::MinimapPos;
    use crate::viewport::MapViewport;
    use wowsunpack::game_params::types::Meters;

    /// Fine diagonals and curves are sampled from the SVG at the displayed
    /// resolution, not enlarged from the HUD raster.
    #[test]
    fn zoomed_ship_detail_matches_the_physical_svg_reference() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18">
            <path fill="#b0b0b0" d="M0 18L9 0L18 18Z"/>
            <path fill="white" d="M4 14Q9 2 14 14Q9 9 4 14Z"/>
            <path fill="none" stroke="#444" stroke-width=".23" d="M4 12L13 7"/>
        </svg>"##;
        let icon = ShipIcon::from_svg(svg).expect("a ship SVG");
        let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).expect("the SVG reference");
        let mut rasterizer = ShipIconRasterizer::default();

        for (zoom, physical) in [(4.0, 1.5), (6.0, 2.0), (10.0, 3.0)] {
            let scale = RenderScale::new(physical).expect("a physical scale");
            let mut drawn = Surface::new(400, 400, scale).expect("a surface");
            let mut enlarged = Surface::new(400, 400, scale).expect("a raster comparison");
            let mut reference = Pixmap::new(drawn.pixels().width(), drawn.pixels().height()).expect("a reference");
            let (x, y, yaw) = (200.25, 200.75, 0.37);
            rasterizer.draw(&mut drawn, &icon, x, y, yaw, None, 1.0, zoom, false, false);
            draw_raster_ship_icon(&mut enlarged, icon.raster(), x, y, yaw, None, 1.0, zoom);

            let factor = zoom * physical;
            let (center_x, center_y) = (x * physical, y * physical);
            let transform = Transform::from_scale(factor, factor)
                .post_translate(center_x - 9.0 * factor, center_y - 9.0 * factor)
                .post_rotate_at((std::f32::consts::FRAC_PI_2 - yaw).to_degrees(), center_x, center_y);
            resvg::render(&tree, transform, &mut reference.as_mut());
            let error = |pixels: &Pixmap| -> u64 {
                pixels
                    .data()
                    .iter()
                    .zip(reference.data())
                    .map(|(actual, expected)| u64::from(actual.abs_diff(*expected)))
                    .sum()
            };
            let covered = reference.data().as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 0).count() as u64;
            let vector_error = error(drawn.pixels());
            let raster_error = error(enlarged.pixels());
            assert!(vector_error * 2 < covered, "SVG sampling error {vector_error} at zoom {zoom}, scale {physical}");
            assert!(vector_error * 8 < raster_error, "the HUD raster loses detail at zoom {zoom}, scale {physical}");
        }
    }

    #[test]
    fn a_ship_halo_keeps_its_extent_tint_and_opacity_at_physical_scale() {
        let icon = ShipIcon::from_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><path fill="white" d="M0 0H18V18H0Z"/></svg>"#,
        ).expect("a square SVG");
        let scale = RenderScale::new(1.5).expect("a physical scale");
        let mut surface = Surface::new(128, 128, scale).expect("a surface");
        ShipIconRasterizer::default().draw(
            &mut surface,
            &icon,
            64.0,
            64.0,
            std::f32::consts::FRAC_PI_2,
            Some([80, 160, 240]),
            0.5,
            2.0,
            true,
            false,
        );

        let pixel = |x: usize, y: usize| {
            let offset = (y * surface.pixels().width() as usize + x) * 4;
            &surface.pixels().data()[offset..offset + 4]
        };
        assert_eq!(pixel(63, 96), &[230, 193, 0, 230], "the halo reaches six physical pixels outside the icon");
        assert_eq!(pixel(62, 96), &[0, 0, 0, 0], "the halo stops at its scaled radius");
        for (actual, expected) in pixel(96, 96).iter().zip([40u8, 80, 120, 128]) {
            assert!(actual.abs_diff(expected) <= 1, "the icon keeps team tint and half opacity");
        }
    }

    #[test]
    fn a_ship_outline_remains_visible_at_the_minimum_render_scale() {
        let icon = ShipIcon::from_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><path fill="white" d="M0 0H18V18H0Z"/></svg>"#,
        ).expect("a square SVG");
        let Some(mut target) = target_with_ship_icons(HashMap::from([("Cruiser".to_owned(), icon)])) else {
            return;
        };
        target.set_render_scale(RenderScale::MIN);
        let ship = |detected, disconnected| DrawCommand::Ship {
            entity_id: EntityId::from(7u32),
            pos: MinimapPos { x: 130.0, y: 130.0 },
            yaw: std::f32::consts::FRAC_PI_2,
            species: Some("Cruiser".into()),
            color: Some([0, 0, 255]),
            visibility: ShipVisibility::Visible,
            opacity: 1.0,
            is_self: false,
            player_name: None,
            ship_name: None,
            is_detected_teammate: detected,
            is_disconnected: disconnected,
            name_color: None,
        };
        target.begin_frame();
        target.draw(&ship(false, false));
        target.end_frame();
        let plain = target.frame();

        for (detected, disconnected) in [(true, false), (false, true)] {
            target.begin_frame();
            target.draw(&ship(detected, disconnected));
            target.end_frame();
            let outlined = target.frame();
            let visibly_outlined = (27..38).any(|x| {
                (27 + HUD_HEIGHT / 4..38 + HUD_HEIGHT / 4).any(|y| {
                    let without = plain.get_pixel(x, y).0;
                    let with = outlined.get_pixel(x, y).0;
                    with[0] > without[0].saturating_add(20)
                })
            });
            assert!(visibly_outlined, "the half-pixel outline is visible at minimum scale");
        }
    }

    /// A target with no game files behind it: no map art, no icons, and
    /// whatever font the machine has. `None` where it has none.
    fn target() -> Option<ImageTarget> {
        target_with_ship_icons(HashMap::new())
    }

    fn target_with_ship_icons(ship_icons: HashMap<String, ShipIcon>) -> Option<ImageTarget> {
        let fonts = crate::assets::test_fonts()?;
        Some(ImageTarget::new(
            None,
            fonts,
            ship_icons,
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
            HashMap::new(),
        ))
    }

    fn support(caster: u32, remaining: f32) -> crate::draw_command::SupportBuff {
        crate::draw_command::SupportBuff {
            caster_id: EntityId::from(caster),
            icon_key: "PCY082_SupportMG".into(),
            name: "Main Battery Boost".into(),
            description: SharedText::default(),
            caster_ship: "New Jersey".into(),
            caster_player: "caster".into(),
            color: [80, 200, 80],
            remaining: Some(crate::draw_command::Seconds::new(remaining)),
        }
    }

    fn support_badge(pos: MinimapPos, active: Vec<crate::draw_command::SupportBuff>) -> DrawCommand {
        let phase = match active.first() {
            Some(_) => crate::draw_command::SupportPhase::Timed {
                remaining: crate::draw_command::Seconds::new(20.0),
                duration: crate::draw_command::Seconds::new(50.0),
            },
            None => crate::draw_command::SupportPhase::Delivery,
        };
        DrawCommand::SupportBadge {
            entity_id: EntityId::from(7u32),
            pos,
            support: Arc::new(support(9, 20.0)),
            phase,
            active,
            fade: crate::transition::Fade::SETTLED,
        }
    }

    /// The map badge regions a frame of `commands` records at `viewport`.
    fn map_support_regions(
        mut target: ImageTarget,
        viewport: MapViewport,
        commands: &[DrawCommand],
    ) -> Vec<DrawnRegion> {
        target.set_map_viewport(viewport);
        target.begin_frame();
        for command in commands {
            target.draw(command);
        }
        target.end_frame();
        target
            .drawn_regions()
            .iter()
            .filter(|region| matches!(region.kind, RegionKind::MapSupport { .. }))
            .copied()
            .collect()
    }

    /// A map badge is recorded where it is drawn on the canvas: past the
    /// roster gutter and the HUD strip, and moved and grown by the zoom.
    #[test]
    fn a_map_support_badge_is_recorded_where_the_viewport_draws_it() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let target = || {
            ImageTarget::with_side_panel(
                None,
                fonts.clone(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                SidePanelLayout::TeamRosters,
            )
        };
        let pos = MinimapPos { x: 300.0, y: 200.0 };
        let badge = support_badge(pos, vec![support(9, 20.0)]);
        let [left, top, width, height] =
            crate::draw_command::SupportBadgeShape::new(pos, crate::draw_command::SupportPhase::Unlimited, 1).bounds();
        let (origin_x, origin_y) = (TEAM_ROSTER_WIDTH as f32, HUD_HEIGHT as f32);

        let whole = map_support_regions(target(), MapViewport::default(), std::slice::from_ref(&badge));
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].kind, RegionKind::MapSupport { entity_id: EntityId::from(7u32) });
        assert_eq!(whole[0].rect, [origin_x + left, origin_y + top, width, height]);

        let zoomed = MapViewport::new(2.0, (150.0, 100.0));
        let regions = map_support_regions(target(), zoomed, std::slice::from_ref(&badge));
        assert_eq!(regions.len(), 1);
        let expected = [origin_x + left * 2.0 - 150.0, origin_y + top * 2.0 - 100.0, width * 2.0, height * 2.0];
        for (got, want) in regions[0].rect.iter().zip(expected) {
            assert!((got - want).abs() < 1e-3, "{:?} against {expected:?}", regions[0].rect);
        }
        let center = (expected[0] + expected[2] / 2.0, expected[1] + expected[3] / 2.0);
        assert!(regions[0].contains(center), "the pointer on the drawn badge finds it");

        let off_view = MapViewport::new(2.0, (MINIMAP_SIZE as f32, MINIMAP_SIZE as f32));
        assert!(
            map_support_regions(target(), off_view, std::slice::from_ref(&badge)).is_empty(),
            "a badge the zoom leaves off the map is not under the rosters either"
        );
    }

    /// A badge standing for several supports is read from its count chip
    /// too, which reaches past the disc, zoomed and cut at the map's edge
    /// like the rest of it.
    #[test]
    fn a_counted_badge_is_recorded_with_its_chip() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let target = || {
            ImageTarget::with_side_panel(
                None,
                fonts.clone(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                SidePanelLayout::TeamRosters,
            )
        };
        let pos = MinimapPos { x: 300.0, y: 200.0 };
        let badge = support_badge(pos, vec![support(9, 20.0), support(10, 30.0)]);
        let shape = crate::draw_command::SupportBadgeShape::new(pos, crate::draw_command::SupportPhase::Unlimited, 2);
        let chip = shape.count_chip.clone().expect("two supports are counted");
        let [left, top, width, height] = shape.bounds();
        let (origin_x, origin_y) = (TEAM_ROSTER_WIDTH as f32, HUD_HEIGHT as f32);
        let near = |got: [f32; 4], want: [f32; 4]| {
            assert!(got.iter().zip(want).all(|(got, want)| (got - want).abs() < 1e-3), "{got:?} against {want:?}");
        };

        let zoomed = MapViewport::new(2.0, (150.0, 100.0));
        let regions = map_support_regions(target(), zoomed, std::slice::from_ref(&badge));
        let [region] = &regions[..] else { panic!("one region: {regions:?}") };
        near(region.rect, [origin_x + left * 2.0 - 150.0, origin_y + top * 2.0 - 100.0, width * 2.0, height * 2.0]);
        let chip_corner = (
            origin_x + (chip.center.x - chip.radius * 0.9) * 2.0 - 150.0,
            origin_y + (chip.center.y - chip.radius * 0.1) * 2.0 - 100.0,
        );
        assert!(region.contains(chip_corner), "the chip's far side, outside the disc, reads the badge");
        let disc_left = origin_x + (shape.center.x - shape.radius) * 2.0 - 150.0;
        assert!(chip_corner.0 < disc_left, "which the disc alone would not cover");

        // Panned so the chip's left four drawn pixels are off the map.
        let cut = MapViewport::new(2.0, (left * 2.0 + 4.0, 100.0));
        let regions = map_support_regions(target(), cut, std::slice::from_ref(&badge));
        let [region] = &regions[..] else { panic!("one region: {regions:?}") };
        near(region.rect, [origin_x, origin_y + top * 2.0 - 100.0, width * 2.0 - 4.0, height * 2.0]);
    }

    /// A badge whose support is still on its way has nothing working on the
    /// ship to read, so it records no region.
    #[test]
    fn a_support_on_its_way_records_no_map_region() {
        let Some(target) = target() else { return };

        let regions = map_support_regions(
            target,
            MapViewport::default(),
            &[support_badge(MinimapPos { x: 300.0, y: 200.0 }, Vec::new())],
        );

        assert!(regions.is_empty());
    }

    /// The pixel at `x`, `y` of a finished frame.
    fn pixel(frame: &RgbImage, x: u32, y: u32) -> [u8; 3] {
        frame.get_pixel(x, y).0
    }

    /// A frame written as BGRA for a texture has the colours the RGB frame has, translucent and
    /// empty pixels included.
    #[test]
    fn a_bgra_frame_has_the_colours_of_the_rgb_one() {
        let mut canvas = Pixmap::new(4, 1).expect("a pixmap of four pixels");
        let pixels = [[200, 120, 40, 255], [100, 60, 20, 128], [1, 1, 1, 2], [0, 0, 0, 0]];
        canvas.data_mut().copy_from_slice(pixels.as_flattened());

        let rgb = pixmap_to_rgb(&canvas);
        let mut bgra = Vec::new();
        pixmap_to_bgra(&canvas, &mut bgra);

        let swizzled: Vec<u8> =
            rgb.as_raw().as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*b, *g, *r, u8::MAX]).collect();
        assert_eq!(bgra, swizzled);
        assert_eq!(&bgra[..8], [40, 120, 200, 255, 39, 119, 199, 255], "opaque as stored, translucent unpremultiplied");
    }

    /// A torpedo sits where the viewport says it does, and is drawn at all.
    ///
    /// The positive half of the clipping test below: without it, a test that
    /// found nothing on the HUD would pass even if nothing were drawn.
    #[test]
    fn a_map_element_lands_where_the_viewport_puts_it() {
        let Some(mut target) = target() else { return };
        target.set_map_viewport(MapViewport::new(4.0, (0.0, 0.0)));
        target.begin_frame();
        target.draw(&DrawCommand::Torpedo { pos: MinimapPos { x: 50.0, y: 50.0 }, color: [255, 0, 0] });
        target.end_frame();

        let frame = target.frame();
        // Four times its map position, and the map starts below the HUD.
        let (x, y) = (200, 200 + HUD_HEIGHT);
        assert_eq!(pixel(&frame, x, y), [255, 0, 0], "the torpedo is where the zoom puts it");
    }

    /// A map element the viewport pushes off the map does not reach the strip
    /// the score bar and the timer live on.
    ///
    /// The map draws on a layer of its own for exactly this: the layer is the
    /// map's rectangle, so anything outside it is clipped rather than painted
    /// over the HUD.
    #[test]
    fn a_map_element_pushed_off_the_map_does_not_reach_the_hud() {
        let Some(mut target) = target() else { return };
        // Panned far enough down that a torpedo near the top of the map would
        // land two hundred pixels above the map's own top edge.
        target.set_map_viewport(MapViewport::new(4.0, (0.0, 400.0)));
        target.begin_frame();
        target.draw(&DrawCommand::Torpedo { pos: MinimapPos { x: 50.0, y: 50.0 }, color: [255, 0, 0] });
        target.end_frame();

        let frame = target.frame();
        for y in 0..HUD_HEIGHT {
            for x in 0..frame.width() {
                assert_eq!(pixel(&frame, x, y), [20, 25, 35], "nothing was drawn on the HUD strip at {x},{y}");
            }
        }
    }

    /// Going back to the whole map leaves no trace of the zoom.
    ///
    /// One renderer is shared by every preview of a map, so a frame drawn
    /// zoomed must not change what the next plain frame looks like.
    #[test]
    fn a_viewport_is_not_remembered_between_frames() {
        let (Some(mut zoomed), Some(mut plain)) = (target(), target()) else { return };

        zoomed.set_map_viewport(MapViewport::new(6.0, (300.0, 120.0)));
        zoomed.begin_frame();
        zoomed.draw(&DrawCommand::Torpedo { pos: MinimapPos { x: 60.0, y: 60.0 }, color: [255, 0, 0] });
        zoomed.end_frame();

        zoomed.set_map_viewport(MapViewport::default());
        zoomed.begin_frame();
        zoomed.end_frame();

        plain.begin_frame();
        plain.end_frame();

        assert_eq!(zoomed.frame(), plain.frame(), "the frame is the one a renderer that never zoomed draws");
    }

    /// The map itself reaches the canvas, on a frame with nothing drawn on it.
    ///
    /// The layer is composited rather than drawn straight onto the canvas, so
    /// a frame that carried no commands at all could have been left blank.
    #[test]
    fn a_frame_with_no_commands_still_carries_the_map() {
        let Some(mut target) = target() else { return };
        target.begin_frame();
        target.end_frame();

        let frame = target.frame();
        // The stand-in map art the target falls back to, which is not the
        // background the canvas starts as.
        assert_eq!(pixel(&frame, 400, 400 + HUD_HEIGHT), [30, 40, 60]);
        assert_eq!(pixel(&frame, 400, 4), [20, 25, 35], "and the HUD strip is still the background");
    }

    /// A drawing's label is written in its color, ringed in black where the color is light, and
    /// starts at its position when anchored on the left.
    #[test]
    fn a_label_is_outlined_and_anchored() {
        let Some(mut target) = target() else { return };
        target.begin_frame();
        target.draw(&DrawCommand::Annotation {
            shape: AnnotationShape::Label {
                at: MinimapPos { x: 400.0, y: 400.0 },
                text: "4.6 km".to_owned(),
                size: 12.0,
                anchor: LabelAnchor::Left,
            },
            color: [240, 230, 50, 255],
            width: 2.0,
        });
        target.end_frame();

        let frame = target.frame();
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 24);
        // From just right of the grid line at the middle of the map, which is not the label's.
        let around: Vec<(u32, [u8; 3])> = (387..460)
            .flat_map(|x| (390 + HUD_HEIGHT..410 + HUD_HEIGHT).map(move |y| (x, y)))
            .map(|(x, y)| (x, pixel(&frame, x, y)))
            .collect();
        assert!(around.iter().any(|(_, at)| near(*at, [240, 230, 50])), "the text is in its color");
        assert!(around.iter().any(|(_, at)| near(*at, [0, 0, 0])), "ringed in black");
        let drawn_left = around.iter().filter(|(_, at)| *at != [30, 40, 60]).map(|(x, _)| *x).min();
        assert!(drawn_left.is_some_and(|x| x >= 397), "nothing left of its position but the ring: {drawn_left:?}");
    }

    fn camera_direction(pos: MinimapPos) -> DrawCommand {
        DrawCommand::CameraDirection {
            entity_id: wows_replays::types::EntityId::from(7u32),
            pos,
            yaw: 0.0,
            color: [255, 0, 0],
            length: crate::ICON_SIZE as i32,
        }
    }

    /// A wedge looking east from the icon center reaches one icon length at
    /// the zoom the icon is drawn at, and nothing behind the center.
    #[test]
    fn a_camera_direction_reaches_one_icon_length_from_the_center() {
        let Some(mut target) = target() else { return };
        target.set_map_viewport(MapViewport::new(2.0, (0.0, 0.0)));
        target.begin_frame();
        target.draw(&camera_direction(MinimapPos { x: 100.25, y: 100.25 }));
        target.end_frame();

        let frame = target.frame();
        let (x, y) = (200, 200 + HUD_HEIGHT);
        let icon = 2 * crate::ICON_SIZE;
        let map = [30, 40, 60];
        assert_ne!(pixel(&frame, x + 2, y), map, "the wide end is filled at the center");
        assert_ne!(pixel(&frame, x + icon * 3 / 4, y), map, "the wedge runs along the look direction");
        assert_eq!(pixel(&frame, x + icon + 2, y), map, "and stops one icon length out");
        assert_eq!(pixel(&frame, x - 3, y), map, "nothing is drawn behind the center");
    }

    /// A ship icon drawn after its wedge covers it, and the wedge shows past
    /// the icon's bow.
    #[test]
    fn a_ship_icon_covers_its_camera_direction() {
        let icon = ShipIcon::from_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18"><path fill="white" d="M0 0H18V18H0Z"/></svg>"#,
        ).expect("a square SVG");
        let Some(mut target) = target_with_ship_icons(HashMap::from([("Cruiser".to_string(), icon)])) else {
            return;
        };
        let pos = MinimapPos { x: 100.5, y: 100.5 };
        target.begin_frame();
        target.draw(&camera_direction(pos));
        target.draw(&DrawCommand::Ship {
            entity_id: wows_replays::types::EntityId::from(7u32),
            pos,
            yaw: 0.0,
            species: Some("Cruiser".into()),
            color: None,
            visibility: ShipVisibility::Visible,
            opacity: 1.0,
            is_self: false,
            player_name: None,
            ship_name: None,
            is_detected_teammate: false,
            is_disconnected: false,
            name_color: None,
        });
        target.end_frame();

        let frame = target.frame();
        let (x, y) = (100, 100 + HUD_HEIGHT);
        let half_icon = crate::ICON_SIZE / 2;
        assert_eq!(pixel(&frame, x + half_icon - 2, y), [255, 255, 255], "the icon is on top inside its outline");
        let past_bow = pixel(&frame, x + half_icon + 2, y);
        assert!(past_bow[0] > past_bow[2], "the red wedge shows past the bow: {past_bow:?}");
    }

    /// A frame drawn at scale two is twice the size and carries the same
    /// picture, with a shape's edge on the doubled pixel, while the canvas it
    /// lays out stays the size commands are in.
    #[test]
    fn a_frame_at_twice_the_scale_is_the_same_picture_twice_the_size() {
        let (Some(mut plain), Some(mut doubled)) = (target(), target()) else { return };
        let square = DrawCommand::Annotation {
            shape: AnnotationShape::Polygon {
                points: vec![
                    MinimapPos { x: 100.0, y: 100.0 },
                    MinimapPos { x: 200.0, y: 100.0 },
                    MinimapPos { x: 200.0, y: 200.0 },
                    MinimapPos { x: 100.0, y: 200.0 },
                ],
                filled: true,
            },
            color: [255, 0, 0, 255],
            width: 1.0,
        };
        let scale = RenderScale::new(2.0).expect("a drawable scale");
        doubled.set_render_scale(scale);
        for target in [&mut plain, &mut doubled] {
            target.begin_frame();
            target.draw(&square);
            target.end_frame();
        }

        let (width, height) = plain.canvas_size();
        assert_eq!(doubled.canvas_size(), (width, height), "the layout is the same canvas");
        assert_eq!(doubled.frame_size(), (width * 2, height * 2));

        let (plain, doubled) = (plain.frame(), doubled.frame());
        let (doubled_width, doubled_height) = doubled.dimensions();
        assert_eq!((doubled_width, doubled_height), (width * 2, height * 2), "the frame is the frame size");
        let red = [255, 0, 0];
        let map = [30, 40, 60];
        let top = HUD_HEIGHT;
        assert_eq!(pixel(&plain, 100, 100 + top), red);
        assert_eq!(pixel(&plain, 99, 100 + top), map);
        assert_eq!(pixel(&doubled, 200, 200 + 2 * top), red, "the left edge lands on the doubled pixel");
        assert_eq!(pixel(&doubled, 199, 200 + 2 * top), map);
        assert_eq!(pixel(&doubled, 399, 399 + 2 * top), red, "the far corner lands on the doubled pixel");
        assert_eq!(pixel(&doubled, 400, 399 + 2 * top), map);
        assert_eq!(pixel(&doubled, 400, 4), pixel(&plain, 200, 2), "the HUD strip is doubled with the map");
    }
    #[test]
    fn submarine_status_draws_battery_bolt_and_depth() {
        let Some(mut target) = target() else { return };
        target.begin_frame();
        target.draw(&DrawCommand::SubmarineStatus {
            entity_id: EntityId::from(7u32),
            pos: MinimapPos { x: 100.0, y: 100.0 },
            battery: BatteryFraction::from_charge(50.0, 100.0),
            depth: Meters::new(30.0),
            has_hp_bar: true,
        });
        target.end_frame();

        let frame = target.frame();
        let top = HUD_HEIGHT;
        assert_eq!(pixel(&frame, 95, 115 + top), [80, 210, 255], "the battery fill is below the HP bar");
        let bolt = pixel(&frame, 85, 114 + top);
        assert!(bolt[0] > bolt[2], "the electric bolt is yellow: {bolt:?}");
        let depth_drawn = (113..145).any(|x| (105 + top..120 + top).any(|y| pixel(&frame, x, y) != [30, 40, 60]));
        assert!(depth_drawn, "the meter depth is drawn beside the submarine");
    }

    #[test]
    fn a_command_belongs_to_the_ships_it_is_drawn_for() {
        let ship = EntityId::from(7u32);
        let other = EntityId::from(8u32);
        let at = MinimapPos { x: 10.0, y: 10.0 };
        // The low 32 bits of a squadron's id are its carrier's entity id.
        let plane = wows_replays::types::PlaneId::from(7u64 | (3 << 32));

        let icons = DrawCommand::ConsumableIcons {
            entity_id: ship,
            pos: at,
            icon_keys: Vec::new(),
            is_friendly: true,
            has_hp_bar: true,
        };
        let patrol = DrawCommand::PatrolRadius { plane_id: plane, pos: at, radius_px: 5, color: [0; 3], alpha: 0.1 };
        let delivery =
            DrawCommand::SupportDelivery { caster_id: other, target_id: ship, from: at, to: at, color: [0; 3] };
        let torpedo = DrawCommand::Torpedo { pos: at, color: [0; 3] };

        assert_eq!(command_entities(&icons), [Some(ship), None]);
        assert_eq!(
            command_entities(&patrol),
            [Some(ship), None],
            "a patrol belongs to the carrier its plane flew from"
        );
        assert_eq!(command_entities(&delivery), [Some(other), Some(ship)], "a support belongs to sender and receiver");
        assert_eq!(command_entities(&torpedo), [None, None]);
    }

    /// With a roster row hovered, the hovered ship's own map commands are drawn as they always
    /// are and everything else on the map is drawn faintly.
    #[test]
    fn a_hovered_row_dims_everything_on_the_map_but_its_ship() {
        let Some(mut target) = target() else { return };
        let ship = EntityId::from(7u32);
        let torpedo = DrawCommand::Torpedo { pos: MinimapPos { x: 50.0, y: 50.0 }, color: [255, 0, 0] };
        let radius = DrawCommand::ConsumableRadius {
            entity_id: ship,
            pos: MinimapPos { x: 300.0, y: 300.0 },
            radius_px: 20,
            color: [0, 255, 0],
            alpha: 1.0,
        };
        let mut frame = |focus: RosterFocus, commands: &[&DrawCommand]| {
            target.set_roster_focus(focus);
            target.begin_frame();
            for command in commands {
                target.draw(command);
            }
            target.end_frame();
            target.frame()
        };
        let hovered = RosterFocus { hovered: Some(ship), expanded: None, pinned: None, map: MapFocus::new(ship, None) };

        let empty = frame(RosterFocus::default(), &[]);
        let plain = frame(RosterFocus::default(), &[&torpedo, &radius]);
        let focused = frame(hovered, &[&torpedo, &radius]);

        let (ship_x, ship_y) = (300, 300 + HUD_HEIGHT);
        assert_eq!(pixel(&focused, ship_x, ship_y), pixel(&plain, ship_x, ship_y), "the hovered ship is untouched");
        let (x, y) = (50, 50 + HUD_HEIGHT);
        let under = pixel(&empty, x, y);
        let drawn = pixel(&plain, x, y);
        assert_ne!(under, drawn, "the torpedo is drawn at all");
        for ((dimmed, under), drawn) in pixel(&focused, x, y).into_iter().zip(under).zip(drawn) {
            let expected = f32::from(under) + (f32::from(drawn) - f32::from(under)) * UNFOCUSED_OPACITY;
            assert!((f32::from(dimmed) - expected).abs() <= 2.0, "{dimmed} is not a quarter of the way to {drawn}");
        }
    }
}

#[cfg(test)]
mod region_tests {
    use super::*;
    use crate::draw_command::ConsumableAvailability;
    use crate::draw_command::RosterConsumable;

    fn consumable(key: &str) -> RosterConsumable {
        RosterConsumable {
            icon_key: key.into(),
            display_name: key.into(),
            description: SharedText::default(),
            total_charges: ChargeCount::Finite(3),
            charges_used: 0,
            work_time_secs: 10.0,
            reload_time_secs: 60.0,
            active_remaining_secs: None,
            availability: ConsumableAvailability::Ready,
            activated_at: None,
        }
    }

    fn row(entity: u32, consumables: Vec<RosterConsumable>) -> RosterRow {
        RosterRow {
            entity_id: EntityId::from(entity),
            team_id: 0,
            player_name: format!("player{entity}").into(),
            clan_tag: None,
            clan_color: None,
            ship_name: "Smaland".into(),
            ship_param_id: None,
            class_icon_key: None,
            species: None,
            hp: Some(crate::draw_command::HitPoints {
                current: 15400.0,
                max: 15400.0,
                healable: 0.0,
                healable_per_charge: 0.0,
            }),
            heal_availability: ConsumableAvailability::Ready,
            is_dead: false,
            is_self: false,
            is_spotted: false,
            is_disconnected: false,
            kills: 0,
            damage_dealt: 0.0,
            seconds_since_damage: None,
            consumables,
            badges: Vec::new(),
            health: None,
            place: None,
            sunk_at: None,
            badge_fades: Vec::new(),
            ending_badges: Vec::new(),
        }
    }

    fn draw(fonts: &GameFonts, rows: &[RosterRow], height: i32) -> Vec<DrawnRegion> {
        draw_focused(fonts, rows, height, RosterFocus::default())
    }

    fn draw_focused(fonts: &GameFonts, rows: &[RosterRow], height: i32, focus: RosterFocus) -> Vec<DrawnRegion> {
        let mut canvas = Surface::new(280, height as u32, RenderScale::ONE).expect("a canvas");
        let mut regions = Vec::new();
        let assets = RosterAssets {
            fonts,
            ship_icons: &HashMap::new(),
            consumable_icons: &HashMap::new(),
            death_cause_icons: &HashMap::new(),
            text_resolver: &DefaultTextResolver,
            clock: None,
        };
        draw_team_roster(&mut canvas, RosterSide::Friendly, 0, 0, 280, height, rows, &assets, focus, &mut regions);

        regions
    }

    fn row_regions(regions: &[DrawnRegion]) -> Vec<(EntityId, [f32; 4])> {
        regions
            .iter()
            .filter_map(|region| match region.kind {
                RegionKind::RosterRow { entity_id } => Some((entity_id, region.rect)),
                RegionKind::RosterConsumable { .. }
                | RegionKind::RosterSupport { .. }
                | RegionKind::MapSupport { .. }
                | RegionKind::RosterPin { .. } => None,
            })
            .collect()
    }

    /// Drawing a roster records where each consumable icon landed, in the
    /// row's own order, so a hover can be put over one without repeating the
    /// layout.
    #[test]
    fn a_roster_records_where_its_consumable_icons_landed() {
        let Some(fonts) = crate::assets::test_fonts() else { return };

        let regions = draw(&fonts, &[row(7, vec![consumable("heal"), consumable("smoke")])], 400);

        let icons: Vec<&DrawnRegion> =
            regions.iter().filter(|region| matches!(region.kind, RegionKind::RosterConsumable { .. })).collect();
        assert_eq!(icons.len(), 2, "one per consumable the row carries");
        for (index, region) in icons.iter().enumerate() {
            assert_eq!(
                region.kind,
                RegionKind::RosterConsumable { entity_id: EntityId::from(7u32), index },
                "each keys back to its own row and place in it"
            );
            let [_, _, width, height] = region.rect;
            assert!(width > 0.0 && height > 0.0, "a region a pointer can land in");
        }
        assert!(icons[1].rect[0] > icons[0].rect[0], "the second sits to the right of the first");
        assert!(!icons[0].contains((icons[1].rect[0], icons[1].rect[1])), "and they do not overlap");
        let [(_, row)] = row_regions(&regions)[..] else { panic!("one row region") };
        let whole = DrawnRegion { rect: row, kind: RegionKind::RosterRow { entity_id: EntityId::from(7u32) } };
        assert!(icons.iter().all(|icon| whole.contains((icon.rect[0], icon.rect[1]))), "inside their row");
    }

    /// The hovered and the pinned row keep room for a pin control at the right of their first
    /// line, and say where; other rows keep none.
    #[test]
    fn hovered_and_pinned_rows_record_their_pin_room() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let (hovered, pinned) = (EntityId::from(7u32), EntityId::from(8u32));
        let rows = [row(7, Vec::new()), row(8, Vec::new()), row(9, Vec::new())];
        let focus =
            RosterFocus { hovered: Some(hovered), expanded: None, pinned: Some(pinned), map: MapFocus::default() };

        let regions = draw_focused(&fonts, &rows, 400, focus);

        let pins: Vec<&DrawnRegion> =
            regions.iter().filter(|region| matches!(region.kind, RegionKind::RosterPin { .. })).collect();
        let pinned_rows: Vec<RegionKind> = pins.iter().map(|pin| pin.kind).collect();
        assert_eq!(
            pinned_rows,
            [RegionKind::RosterPin { entity_id: hovered }, RegionKind::RosterPin { entity_id: pinned }]
        );
        let rows = row_regions(&regions);
        for (pin, (_, row)) in pins.iter().zip(&rows) {
            let [x, y, width, height] = pin.rect;
            let [row_x, row_y, row_width, _] = *row;
            assert!(width > 0.0 && height > 0.0);
            assert!(y >= row_y && x + width <= row_x + row_width, "inside its row");
            assert!(x > row_x + row_width / 2.0, "at the right of the first line");
        }
    }

    /// Each support badge on a row's second line is recorded, inside its
    /// row and after it, so a hover finds the badge before the row.
    #[test]
    fn a_roster_records_where_its_support_badges_landed() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let support = |remaining: f32| {
            RosterBadge::Support(crate::draw_command::SupportBuff {
                caster_id: EntityId::from(9u32),
                icon_key: "PCY082_SupportMG".into(),
                name: "Main Battery Boost".into(),
                description: SharedText::default(),
                caster_ship: "New Jersey".into(),
                caster_player: "caster".into(),
                color: [80, 200, 80],
                remaining: Some(crate::draw_command::Seconds::new(remaining)),
            })
        };
        let mut supported = row(7, vec![consumable("heal")]);
        supported.badges = vec![support(20.0), support(40.0)];

        let regions = draw(&fonts, &[supported], 400);

        let badges: Vec<(usize, &DrawnRegion)> = regions
            .iter()
            .enumerate()
            .filter(|(_, region)| matches!(region.kind, RegionKind::RosterSupport { .. }))
            .collect();
        assert_eq!(badges.len(), 2, "one per badge drawn");
        let (row_index, row) = regions
            .iter()
            .enumerate()
            .find(|(_, region)| matches!(region.kind, RegionKind::RosterRow { .. }))
            .expect("the row itself");
        for (index, badge) in &badges {
            assert_eq!(badge.kind, RegionKind::RosterSupport { entity_id: EntityId::from(7u32) });
            assert!(*index > row_index, "recorded after its row");
            let [x, y, width, height] = badge.rect;
            assert!(width > 0.0 && height > 0.0);
            assert!(row.contains((x, y)) && row.contains((x + width - 0.01, y + height - 0.01)), "inside its row");
        }
        assert!(badges[1].1.rect[0] > badges[0].1.rect[0] + badges[0].1.rect[2] - 0.01, "side by side");
    }

    /// A row with no consumables records only itself, so an empty strip is
    /// not a hover that says nothing.
    #[test]
    fn a_row_with_no_consumables_records_only_itself() {
        let Some(fonts) = crate::assets::test_fonts() else { return };

        let regions = draw(&fonts, &[row(7, Vec::new())], 400);

        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].kind, RegionKind::RosterRow { entity_id: EntityId::from(7u32) });
    }

    /// A full random-battle team, twelve alive ships under the header, gets a
    /// row a pointer can find for every ship, all inside the panel.
    #[test]
    fn twelve_alive_ships_all_get_a_row_inside_the_panel() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let rows: Vec<RosterRow> = (1..=12).map(|entity| row(entity, vec![consumable("heal")])).collect();

        let regions = row_regions(&draw(&fonts, &rows, 768));

        let ids: Vec<EntityId> = regions.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, rows.iter().map(|row| row.entity_id).collect::<Vec<_>>(), "every ship, in order");
        for (_, [_, top, _, height]) in &regions {
            assert!(*top >= roster::HEADER_HEIGHT, "below the header");
            assert!(top + height <= 768.0, "inside the panel");
        }
    }

    /// More ships than full rows fit still all get a row: the rows get
    /// denser instead.
    #[test]
    fn a_team_too_big_for_full_rows_still_gets_a_row_each() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let mut rows: Vec<RosterRow> = (1..=24).map(|entity| row(entity, Vec::new())).collect();
        for dead in &mut rows[20..] {
            dead.is_dead = true;
        }

        let regions = row_regions(&draw(&fonts, &rows, 768));

        assert_eq!(regions.len(), 24);
        assert!(regions.iter().all(|(_, [_, top, _, height])| top + height <= 768.0 + 1e-3));
    }

    /// A name too wide for its room is cut with an ellipsis to fit it, in the
    /// font it is drawn in.
    #[test]
    fn a_long_name_is_cut_with_an_ellipsis_to_its_room() {
        let Some(fonts) = crate::assets::test_fonts() else { return };
        let name = "An_Extraordinarily_Long_Player_Name_2026";

        let cut = FittedText::new(&fonts, name, roster::PLAYER_NAME_SIZE, 90.0);

        assert!(cut.width <= 90.0, "{} is {} wide", cut.text, cut.width);
        assert!(cut.text.ends_with('\u{2026}') || cut.text.ends_with("..."), "{}", cut.text);
        assert!(cut.text.len() > "An_".len(), "cut no shorter than it has to be: {}", cut.text);
        let whole = FittedText::new(&fonts, "Short", roster::PLAYER_NAME_SIZE, 90.0);
        assert_eq!(whole.text, "Short");
    }
}
