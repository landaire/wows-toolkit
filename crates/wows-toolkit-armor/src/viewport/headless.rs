//! Test-only offscreen rendering with pixel readback.
//!
//! The application renders on its host's device and never reads a frame back. Tests
//! that assert on pixels stand up a device of their own here and copy the
//! resolved frame to the CPU.

use crate::viewport::renderer::GpuPipeline;
use crate::viewport::renderer::SceneAttachments;
use crate::viewport::renderer::SceneColorTarget;
use crate::viewport::renderer::Viewport3D;
use crate::viewport::types::TargetSize;

#[derive(Debug, thiserror::Error)]
pub enum HeadlessDeviceError {
    #[error("no suitable wgpu adapter")]
    Adapter(#[source] wgpu::RequestAdapterError),
    #[error("failed to create the wgpu device")]
    Device(#[source] wgpu::RequestDeviceError),
}

/// The target a window shows: sRGB, encoded by the hardware.
pub const SRGB_TARGET: SceneColorTarget = SceneColorTarget::Srgb(wgpu::TextureFormat::Rgba8UnormSrgb);

/// A standalone device for tests, with the viewport pipeline on it.
pub struct HeadlessDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub pipeline: GpuPipeline,
}

impl HeadlessDevice {
    /// The first adapter wgpu offers, with no surface, and the pipeline
    /// rendering into `color`. `WGPU_BACKEND` limits the backends tried.
    pub fn new(color: SceneColorTarget) -> Result<Self, HeadlessDeviceError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(HeadlessDeviceError::Adapter)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("armor_viewport_test_device"),
            ..Default::default()
        }))
        .map_err(HeadlessDeviceError::Device)?;
        let pipeline = GpuPipeline::new(&device, &queue, color);

        Ok(Self { device, queue, pipeline })
    }

    /// Renders `viewport` and returns the frame as tightly packed RGBA8 in
    /// the pipeline's color format, row by row. Both target kinds store
    /// sRGB-encoded values.
    pub fn render_rgba(&self, viewport: &Viewport3D, size: TargetSize) -> Vec<u8> {
        let attachments = SceneAttachments::new(&self.device, &self.pipeline, size);
        let resolve = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("viewport_3d_test_resolve"),
            size: size.extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.pipeline.color().format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        viewport.render(
            &self.device,
            &self.queue,
            &self.pipeline,
            &attachments,
            &resolve.create_view(&Default::default()),
        );

        // Rows of a buffer copy are aligned to 256 bytes; the padding is
        // stripped after mapping.
        let row_bytes = size.width() * 4;
        let padded_row_bytes =
            row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport_3d_test_readback"),
            size: u64::from(padded_row_bytes * size.height()),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("viewport_3d_test_copy") });
        encoder.copy_texture_to_buffer(
            resolve.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row_bytes),
                    rows_per_image: Some(size.height()),
                },
            },
            size.extent(),
        );
        self.queue.submit(std::iter::once(encoder.finish()));

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the test device finishes its work");
        let mapped = slice.get_mapped_range().expect("the readback buffer is mapped");
        let mut rgba = Vec::with_capacity((row_bytes * size.height()) as usize);
        for row in mapped.chunks_exact(padded_row_bytes as usize) {
            rgba.extend_from_slice(&row[..row_bytes as usize]);
        }

        rgba
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::camera::ArcballCamera;
    use crate::viewport::renderer::AlbedoUv;
    use crate::viewport::renderer::HighlightDepth;
    use crate::viewport::renderer::LAYER_ARMOR;
    use crate::viewport::renderer::LAYER_DEFAULT;
    use crate::viewport::renderer::LAYER_HIGHLIGHT;
    use crate::viewport::renderer::LAYER_OVERLAY;
    use crate::viewport::renderer::MaterialBinding;
    use crate::viewport::renderer::MipChain;
    use crate::viewport::renderer::TextureEncoding;
    use crate::viewport::renderer::TextureImage;
    use crate::viewport::section::SectionPlane;
    use crate::viewport::tangents::vertex_tangents;
    use crate::viewport::types::Vec3;
    use crate::viewport::types::Vertex;
    use crate::viewport::types::ViewRect;

    /// A unit cube centered at the origin with one flat color on every vertex.
    /// Normals are placeholders (the cube renders unlit); winding is irrelevant
    /// since the pipeline is double-sided.
    fn unit_cube(color: [f32; 4]) -> (Vec<Vertex>, Vec<u32>) {
        let corners = [
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [0.5, 0.5, -0.5],
            [-0.5, 0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, 0.5, 0.5],
        ];
        let vertices: Vec<Vertex> = corners
            .iter()
            .map(|&position| Vertex { position, normal: [0.0, 0.0, 1.0], color, uv: [0.0, 0.0], tangent: [0.0; 4] })
            .collect();
        #[rustfmt::skip]
        let indices: Vec<u32> = vec![
            0, 1, 2, 0, 2, 3, // back
            4, 6, 5, 4, 7, 6, // front
            0, 4, 5, 0, 5, 1, // bottom
            3, 2, 6, 3, 6, 7, // top
            0, 3, 7, 0, 7, 4, // left
            1, 5, 6, 1, 6, 2, // right
        ];

        (vertices, indices)
    }

    /// Renders a green cube into `color` and returns its center pixel and a
    /// corner pixel of the clear color.
    fn cube_pixels(color: SceneColorTarget) -> [[u8; 4]; 2] {
        let headless = HeadlessDevice::new(color).expect("a wgpu adapter is available");
        let mut viewport = Viewport3D::new();
        let (vertices, indices) = unit_cube([0.0, 0.8, 0.0, 1.0]);
        viewport.add_mesh(&headless.device, &vertices, &indices, LAYER_DEFAULT);
        viewport.camera = ArcballCamera::from_bounds(Vec3::new(-0.5, -0.5, -0.5), Vec3::new(0.5, 0.5, 0.5));
        let size = TargetSize::new(256, 256).expect("a nonzero size");

        let rgba = headless.render_rgba(&viewport, size);
        assert_eq!(rgba.len(), (size.width() * size.height() * 4) as usize);

        let center = ((size.height() / 2 * size.width() + size.width() / 2) * 4) as usize;
        let pixel = |at: usize| [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]];
        [pixel(center), pixel(0)]
    }

    /// A green cube renders, and the center pixel is the mesh color (not the
    /// clear color) with an sRGB-encoded value.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture headless_device_renders_cube_center_pixel
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn headless_device_renders_cube_center_pixel() {
        let [[r, g, b, a], _] = cube_pixels(SRGB_TARGET);
        eprintln!("center pixel RGBA = ({r}, {g}, {b}, {a})");

        // The clear color is a dark blue-grey; the cube face is saturated green.
        assert!(g > r + 60 && g > b + 60, "the center ({r}, {g}, {b}) is not the green cube");
        assert_eq!(a, 255, "the cube is opaque");
        // Linear 0.8 encodes to about 231; a target storing linear values would
        // hold 204.
        assert!(g >= 210, "green {g} is below the sRGB-encoded value; sRGB encoding looks wrong");
    }

    /// A target the device cannot view as sRGB gets the encoding from the
    /// shader, and stores what the hardware-encoded target does.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture shader_encoded_target_matches_srgb
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn shader_encoded_target_matches_srgb() {
        let srgb = cube_pixels(SRGB_TARGET);
        let encoded = cube_pixels(SceneColorTarget::ShaderEncoded(wgpu::TextureFormat::Rgba8Unorm));

        for (which, (srgb, encoded)) in ["center", "corner"].iter().zip(srgb.iter().zip(&encoded)) {
            assert!(
                srgb.iter().zip(encoded).all(|(s, e)| s.abs_diff(*e) <= 1),
                "the {which} pixel is {encoded:?} shader-encoded and {srgb:?} sRGB"
            );
        }
    }

    /// The center pixel of an opaque green cube on `cube_layer` under a white
    /// highlight cube `scale` times its size on `layer`, drawn in `depth`.
    fn highlighted_cube_center(
        headless: &HeadlessDevice,
        cube_layer: i32,
        scale: f32,
        layer: i32,
        depth: HighlightDepth,
    ) -> [u8; 4] {
        let mut viewport = Viewport3D::new();
        let (vertices, indices) = unit_cube([0.0, 0.8, 0.0, 1.0]);
        viewport.add_mesh(&headless.device, &vertices, &indices, cube_layer);
        let (mut highlight, indices) = unit_cube([1.0, 1.0, 1.0, 0.35]);
        for vertex in &mut highlight {
            vertex.position = vertex.position.map(|axis| axis * scale);
        }
        viewport.add_non_pickable_mesh(&headless.device, &highlight, &indices, layer);
        viewport.set_highlight_depth(depth);
        viewport.camera = ArcballCamera::from_bounds(Vec3::new(-0.5, -0.5, -0.5), Vec3::new(0.5, 0.5, 0.5));
        let size = TargetSize::new(64, 64).expect("a nonzero size");

        let rgba = headless.render_rgba(&viewport, size);
        let center = ((size.height() / 2 * size.width() + size.width() / 2) * 4) as usize;

        [rgba[center], rgba[center + 1], rgba[center + 2], rgba[center + 3]]
    }

    /// A hover highlight inside the cube shows through it only in x-ray, one
    /// on the cube's own surface shows depth-tested too, and a row highlight
    /// on the overlay layer shows through whatever the hover depth.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture a_tested_highlight_shows_where_its_surface_is_visible
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn a_tested_highlight_shows_where_its_surface_is_visible() {
        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");
        let inside_xray = highlighted_cube_center(&headless, LAYER_DEFAULT, 0.5, LAYER_HIGHLIGHT, HighlightDepth::XRay);
        let inside_tested =
            highlighted_cube_center(&headless, LAYER_DEFAULT, 0.5, LAYER_HIGHLIGHT, HighlightDepth::Tested);
        let surface_tested =
            highlighted_cube_center(&headless, LAYER_DEFAULT, 1.0, LAYER_HIGHLIGHT, HighlightDepth::Tested);
        let armor_tested =
            highlighted_cube_center(&headless, LAYER_ARMOR, 1.0, LAYER_HIGHLIGHT, HighlightDepth::Tested);
        let row_tested = highlighted_cube_center(&headless, LAYER_DEFAULT, 0.5, LAYER_OVERLAY, HighlightDepth::Tested);
        eprintln!(
            "inside x-ray {inside_xray:?} inside tested {inside_tested:?} surface tested {surface_tested:?} armor tested {armor_tested:?} row {row_tested:?}"
        );

        // The white highlight lifts red off the green cube's zero.
        let highlighted = |[r, ..]: [u8; 4]| r > 100;
        assert!(highlighted(inside_xray), "x-ray shows the highlight through the cube: {inside_xray:?}");
        assert!(!highlighted(inside_tested), "the cube hides a tested highlight: {inside_tested:?}");
        assert!(highlighted(surface_tested), "a tested highlight shows on its own surface: {surface_tested:?}");
        assert!(highlighted(armor_tested), "a tested highlight shows on the plate drawn nearer: {armor_tested:?}");
        assert!(highlighted(row_tested), "a row highlight ignores the hover depth: {row_tested:?}");
    }

    /// A square `size` wide facing +Z at depth `z` in one color, split into
    /// `cells` by `cells` quads whose corners lie alternately `ripple` in
    /// front of and behind `z`.
    fn rippled_square(size: f32, z: f32, cells: u32, ripple: f32, color: [f32; 4]) -> (Vec<Vertex>, Vec<u32>) {
        let step = size / cells as f32;
        let width = cells + 1;
        let mut vertices = Vec::new();
        for row in 0..width {
            for column in 0..width {
                let offset = if (row + column) % 2 == 0 { ripple } else { -ripple };
                let position = [column as f32 * step - size * 0.5, row as f32 * step - size * 0.5, z + offset];
                vertices.push(Vertex { position, normal: [0.0, 0.0, 1.0], color, uv: [0.0, 0.0], tangent: [0.0; 4] });
            }
        }
        let mut indices = Vec::new();
        for row in 0..cells {
            for column in 0..cells {
                let corner = row * width + column;
                indices.extend_from_slice(&[
                    corner,
                    corner + 1,
                    corner + width + 1,
                    corner,
                    corner + width + 1,
                    corner + width,
                ]);
            }
        }

        (vertices, indices)
    }

    /// Looks straight down -Z at a square `size` wide centered on the origin,
    /// which then fills the view's height.
    fn facing_camera(size: f32) -> ArcballCamera {
        let half = size * 0.5;
        let mut camera = ArcballCamera::from_bounds(Vec3::new(-half, -half, 0.0), Vec3::new(half, half, 0.0));
        camera.azimuth = 0.0;
        camera.elevation = 0.0;

        camera
    }

    /// The pixels of the middle half of a `side` by `side` frame.
    fn middle_pixels(rgba: &[u8], side: u32) -> Vec<[u8; 4]> {
        let pixels = rgba.as_chunks::<4>().0;
        let middle = side / 4..side * 3 / 4;

        middle.clone().flat_map(|y| middle.clone().map(move |x| pixels[(y * side + x) as usize])).collect()
    }

    /// Renders a blue opaque ship model square `size` wide with a red armor
    /// square over it at `armor_z`, rippling `ripple` either side, and
    /// returns the middle of the frame.
    fn armor_over_model(headless: &HeadlessDevice, size: f32, armor_z: f32, ripple: f32) -> Vec<[u8; 4]> {
        const SIDE: u32 = 128;

        let mut viewport = Viewport3D::new();
        viewport.lighting.enabled = false;
        let (model, indices) = rippled_square(size, 0.0, 1, 0.0, [0.0, 0.0, 0.8, 1.0]);
        let model = viewport.add_non_pickable_mesh(&headless.device, &model, &indices, LAYER_DEFAULT);
        viewport.set_lit(model, true);
        let (armor, indices) = rippled_square(size, armor_z, 16, ripple, [0.8, 0.0, 0.0, 1.0]);
        viewport.add_mesh(&headless.device, &armor, &indices, LAYER_ARMOR);
        viewport.camera = facing_camera(size);

        let rgba = headless.render_rgba(&viewport, TargetSize::new(SIDE, SIDE).expect("a nonzero size"));

        middle_pixels(&rgba, SIDE)
    }

    /// Armor modelled a little in front of and behind the ship model's own
    /// surface tints it evenly, with no patches of either breaking through;
    /// armor well inside the model is hidden by it.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture armor_on_the_model_tints_it_evenly
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn armor_on_the_model_tints_it_evenly() {
        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");

        let on_surface = armor_over_model(&headless, 2.0, 0.0, 0.01);
        let first = on_surface[0];
        eprintln!("armor on the model {first:?}");
        let uneven = on_surface.iter().find(|pixel| pixel.iter().zip(&first).any(|(a, b)| a.abs_diff(*b) > 2));
        assert!(uneven.is_none(), "{uneven:?} breaks up the tint {first:?}");
        let [r, _, b, _] = first;
        assert!(r > 100 && b > 100, "both the armor and the model show: {first:?}");

        let inside = armor_over_model(&headless, 2.0, -0.2, 0.0);
        let [r, _, b, _] = inside[0];
        assert!(r < 20 && b > 200, "the model hides armor inside it: {:?}", inside[0]);
    }

    /// Armor on the model still tints it in a scene a thousand units across,
    /// where depth is coarse. The GL backend is the one that loses it there:
    /// run with `WGPU_BACKEND=gl` as well.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture armor_tints_the_model_in_a_large_scene
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn armor_tints_the_model_in_a_large_scene() {
        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");

        let middle = armor_over_model(&headless, 1000.0, 0.0, 0.0);
        let untinted = middle.iter().find(|[r, ..]| *r < 100);

        assert!(untinted.is_none(), "the armor is missing from {untinted:?}");
    }

    /// Of two translucent plates one behind the other, only the nearer is
    /// drawn, and picking at that pixel names it.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture picking_names_the_plate_drawn
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn picking_names_the_plate_drawn() {
        const SIDE: u32 = 64;

        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");
        let mut viewport = Viewport3D::new();
        // Added first so it is also drawn first in each pass.
        let (inner, indices) = rippled_square(2.0, -0.1, 1, 0.0, [0.0, 0.8, 0.0, 0.5]);
        viewport.add_mesh(&headless.device, &inner, &indices, LAYER_ARMOR);
        let (outer, indices) = rippled_square(2.0, 0.1, 1, 0.0, [0.8, 0.0, 0.0, 0.5]);
        let outer = viewport.add_mesh(&headless.device, &outer, &indices, LAYER_ARMOR);
        viewport.camera = facing_camera(2.0);

        let rgba = headless.render_rgba(&viewport, TargetSize::new(SIDE, SIDE).expect("a nonzero size"));
        let view = ViewRect::new(0.0, 0.0, SIDE as f32, SIDE as f32);
        let hit = viewport.pick(view.center(), view).expect("a plate is under the middle");

        assert_eq!(hit.mesh_id, outer, "picking names the nearer plate");
        let [r, g, _, _] = middle_pixels(&rgba, SIDE)[0];
        // Half red over the clear color: about 179 red and the clear's 69 green.
        assert!(r > 150 && g < 90, "only the nearer plate is drawn: ({r}, {g})");
    }

    /// The section cuts armor, the lit model and an overlay told to follow
    /// it, leaves any other overlay whole, and picking passes through what it
    /// cut.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture the_section_cuts_the_ship_alone
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn the_section_cuts_the_ship_alone() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Drawn {
            Armor,
            Model,
            FollowingOverlay,
            FreeOverlay,
        }

        const SIDE: u32 = 64;

        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");
        // Whether the square shows left of the middle, to port, and right of it, to starboard.
        let sides = |drawn: Drawn, section: Option<SectionPlane>| {
            let mut viewport = Viewport3D::new();
            viewport.lighting.enabled = false;
            let (square, indices) = rippled_square(2.0, 0.0, 1, 0.0, [0.8, 0.0, 0.0, 1.0]);
            let layer = match drawn {
                Drawn::Armor => LAYER_ARMOR,
                Drawn::Model => LAYER_DEFAULT,
                Drawn::FollowingOverlay | Drawn::FreeOverlay => LAYER_OVERLAY,
            };
            let id = viewport.add_mesh(&headless.device, &square, &indices, layer);
            viewport.set_lit(id, drawn == Drawn::Model);
            if drawn == Drawn::FollowingOverlay {
                viewport.follow_section(id);
            }
            viewport.set_section(section);
            viewport.camera = facing_camera(2.0);

            let rgba = headless.render_rgba(&viewport, TargetSize::new(SIDE, SIDE).expect("a nonzero size"));
            let row = &rgba.as_chunks::<4>().0[(SIDE / 2 * SIDE) as usize..];
            let view = ViewRect::new(0.0, 0.0, SIDE as f32, SIDE as f32);
            let picks = |x: u32| {
                let at = crate::viewport::types::Vec2::new(x as f32 + 0.5, SIDE as f32 * 0.55);
                viewport.pick(at, view).is_some()
            };
            let [port, starboard] = [SIDE / 4, SIDE * 3 / 4];

            [(row[port as usize][0] > 150, picks(port)), (row[starboard as usize][0] > 150, picks(starboard))]
        };
        let centerline = Some(SectionPlane::starboard_of(0.0));

        for drawn in [Drawn::Armor, Drawn::Model, Drawn::FollowingOverlay, Drawn::FreeOverlay] {
            assert_eq!(sides(drawn, None), [(true, true); 2], "{drawn:?} is whole without a section");
            let starboard_drawn = drawn == Drawn::FreeOverlay;
            assert_eq!(sides(drawn, centerline), [(true, true), (starboard_drawn, false)], "{drawn:?} is cut");
        }
    }

    /// Translucent plates drawn over one another at the same depth blend as
    /// one, as a single plate does.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture coplanar_plates_blend_once
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn coplanar_plates_blend_once() {
        const SIDE: u32 = 64;

        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");
        let middle = |copies: usize| {
            let mut viewport = Viewport3D::new();
            let (plate, indices) = rippled_square(2.0, 0.0, 4, 0.0, [0.8, 0.0, 0.0, 0.5]);
            for _ in 0..copies {
                viewport.add_mesh(&headless.device, &plate, &indices, LAYER_ARMOR);
            }
            viewport.camera = facing_camera(2.0);
            let rgba = headless.render_rgba(&viewport, TargetSize::new(SIDE, SIDE).expect("a nonzero size"));

            middle_pixels(&rgba, SIDE)[0]
        };

        let (one, three) = (middle(1), middle(3));

        assert!(one.iter().zip(&three).all(|(a, b)| a.abs_diff(*b) <= 1), "one plate {one:?}, three {three:?}");
    }

    /// A plate nearer the eye than its pull, just past the near plane, is
    /// still drawn.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture a_plate_by_the_near_plane_is_drawn
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn a_plate_by_the_near_plane_is_drawn() {
        const SIDE: u32 = 64;

        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");
        let mut viewport = Viewport3D::new();
        viewport.camera = facing_camera(2.0);
        let eye = viewport.camera.eye_position().z;
        assert!(viewport.camera.near < 0.03, "the plate lies past the near plane");
        let (plate, indices) = rippled_square(0.5, eye - 0.03, 1, 0.0, [0.8, 0.0, 0.0, 1.0]);
        viewport.add_mesh(&headless.device, &plate, &indices, LAYER_ARMOR);

        let rgba = headless.render_rgba(&viewport, TargetSize::new(SIDE, SIDE).expect("a nonzero size"));

        let [r, g, b, _] = middle_pixels(&rgba, SIDE)[0];
        assert!(r > 200 && g < 20 && b < 20, "the plate fills the view: ({r}, {g}, {b})");
    }

    /// Renders a lit, textured quad facing the camera with the given normal
    /// and metal-gloss texels, and returns its center pixel.
    fn lit_quad_center(headless: &HeadlessDevice, normal: Option<[u8; 4]>, metal_gloss: Option<[u8; 4]>) -> [u8; 4] {
        let positions = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
        let normals = [[0.0, 0.0, 1.0]; 4];
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let indices = vec![0, 1, 2, 0, 2, 3];
        let tangents = vertex_tangents(&positions, &normals, &uvs, &indices);
        let vertices: Vec<Vertex> = (0..4)
            .map(|i| Vertex {
                position: positions[i],
                normal: normals[i],
                color: [1.0; 4],
                uv: uvs[i],
                tangent: tangents[i],
            })
            .collect();

        let no_mips = MipChain::default();
        let texel = |pixels: &[u8; 4], encoding| {
            let image = TextureImage { pixels, width: 1, height: 1, mips: &no_mips };
            headless.pipeline.upload_texture(&headless.device, &headless.queue, image, encoding)
        };
        let albedo = texel(&[128, 128, 128, 255], TextureEncoding::Srgb);
        let normal = normal.map(|pixels| texel(&pixels, TextureEncoding::Linear));
        let metal_gloss = metal_gloss.map(|pixels| texel(&pixels, TextureEncoding::Linear));
        let binding = MaterialBinding {
            albedo: &albedo,
            normal: normal.as_ref(),
            metal_gloss: metal_gloss.as_ref(),
            alpha_cutoff: 0.0,
            albedo_uv: AlbedoUv::IDENTITY,
        };
        let bind_group = headless.pipeline.create_material_bind_group(&headless.device, binding);

        let mut viewport = Viewport3D::new();
        let mesh =
            viewport.add_textured_non_pickable_mesh(&headless.device, &vertices, &indices, LAYER_DEFAULT, bind_group);
        viewport.set_lit(mesh, true);
        viewport.camera = ArcballCamera::from_bounds(Vec3::new(-0.5, -0.5, -0.1), Vec3::new(0.5, 0.5, 0.1));
        let size = TargetSize::new(64, 64).expect("a nonzero size");

        let rgba = headless.render_rgba(&viewport, size);
        let center = ((size.height() / 2 * size.width() + size.width() / 2) * 4) as usize;
        [rgba[center], rgba[center + 1], rgba[center + 2], rgba[center + 3]]
    }

    /// A material without surface maps shades as one with a flat normal map
    /// and no metal-gloss map; a tilted normal changes the shading, and under
    /// a highlight so do gloss and metalness.
    ///
    /// Needs a real GPU adapter. Run with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-armor -- --ignored --nocapture surface_maps_change_only_what_they_name
    /// ```
    #[test]
    #[ignore = "needs a real GPU adapter; see the doc comment for the run command"]
    fn surface_maps_change_only_what_they_name() {
        let headless = HeadlessDevice::new(SRGB_TARGET).expect("a wgpu adapter is available");

        let plain = lit_quad_center(&headless, None, None);
        let flat = lit_quad_center(&headless, Some([128, 128, 0, 255]), None);
        let tilted = lit_quad_center(&headless, Some([230, 128, 0, 255]), None);
        // Tilted toward the default key light's highlight, so gloss and metal show.
        let toward_highlight = Some([255, 204, 0, 255]);
        let matte = lit_quad_center(&headless, toward_highlight, Some([0, 0, 0, 255]));
        let glossy = lit_quad_center(&headless, toward_highlight, Some([255, 0, 0, 255]));
        let glossy_metal = lit_quad_center(&headless, toward_highlight, Some([255, 255, 0, 255]));
        eprintln!("plain {plain:?} flat {flat:?} tilted {tilted:?}");
        eprintln!("matte {matte:?} glossy {glossy:?} glossy metal {glossy_metal:?}");

        assert!(plain.iter().zip(&flat).all(|(p, f)| p.abs_diff(*f) <= 1), "{plain:?} != {flat:?}");
        let differs = |a: [u8; 4], b: [u8; 4]| a.iter().zip(&b).take(3).any(|(a, b)| a.abs_diff(*b) > 4);
        assert!(differs(plain, tilted), "{plain:?} ~ {tilted:?}");
        assert!(differs(matte, glossy), "gloss narrows the highlight: {matte:?} ~ {glossy:?}");
        assert!(differs(glossy, glossy_metal), "metal tints it by the gray albedo: {glossy:?} ~ {glossy_metal:?}");
    }
}
