//! The clip's map art and icons as egui textures.

use std::collections::HashMap;

use egui::ColorImage;
use egui::TextureHandle;
use egui::TextureOptions;
use wows_minimap_renderer::track_file::RgbaIcon;
use wows_minimap_renderer::track_file::TrackIcons;
use wt_collab_egui::draw_commands::DrawCommandTextures;

use crate::error::LoadError;
use crate::map_png::MapPixels;
use crate::map_png::decode_map_png;

pub struct Textures {
    map: TextureHandle,
    ships: HashMap<String, TextureHandle>,
    planes: HashMap<String, TextureHandle>,
    buildings: HashMap<String, TextureHandle>,
    consumables: HashMap<String, TextureHandle>,
    death_causes: HashMap<String, TextureHandle>,
    powerups: HashMap<String, TextureHandle>,
}

impl Textures {
    pub fn upload(ctx: &egui::Context, map_png: &[u8], icons: TrackIcons) -> Result<Self, LoadError> {
        let map = ctx.load_texture("map", decode_png(map_png)?, TextureOptions::LINEAR);

        let upload = |set: Vec<(String, RgbaIcon)>, prefix: &str| -> HashMap<String, TextureHandle> {
            set.into_iter()
                .map(|(key, icon)| {
                    let image =
                        ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
                    let handle = ctx.load_texture(format!("{prefix}_{key}"), image, TextureOptions::LINEAR);
                    (key, handle)
                })
                .collect()
        };

        Ok(Self {
            map,
            ships: upload(icons.ships, "ship"),
            planes: upload(icons.planes, "plane"),
            buildings: upload(icons.buildings, "building"),
            consumables: upload(icons.consumables, "consumable"),
            death_causes: upload(icons.death_causes, "death"),
            powerups: upload(icons.powerups, "powerup"),
        })
    }

    pub fn map(&self) -> egui::TextureId {
        self.map.id()
    }

    /// The icons as the shared drawing code takes them. The desktop-only
    /// outlines, ribbons and silhouette belong to layers the demo does not
    /// draw.
    pub fn for_drawing(&self) -> DrawCommandTextures<'_> {
        DrawCommandTextures {
            ship_icons: &self.ships,
            ship_icon_outlines: None,
            plane_icons: &self.planes,
            building_icons: Some(&self.buildings),
            consumable_icons: Some(&self.consumables),
            ribbon_icons: None,
            subribbon_icons: None,
            death_cause_icons: Some(&self.death_causes),
            powerup_icons: Some(&self.powerups),
            silhouette_texture: None,
        }
    }
}

fn decode_png(bytes: &[u8]) -> Result<ColorImage, LoadError> {
    let decoded = decode_map_png(bytes)?;
    match decoded.pixels {
        MapPixels::Rgba(pixels) => Ok(ColorImage::from_rgba_unmultiplied(decoded.size, &pixels)),
        MapPixels::Rgb(pixels) => Ok(ColorImage::from_rgb(decoded.size, &pixels)),
    }
}
