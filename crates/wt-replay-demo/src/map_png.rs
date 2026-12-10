//! PNG decoding for the clip's minimap art, shared between the browser viewer
//! and host-side validation tests.

use crate::error::LoadError;

/// Decoded minimap art ready to upload as a texture.
pub struct DecodedMap {
    pub size: [usize; 2],
    pub pixels: MapPixels,
}

pub enum MapPixels {
    Rgb(Vec<u8>),
    Rgba(Vec<u8>),
}

/// Decodes `bytes` as RGB or RGBA PNG within the viewer's size bounds.
pub fn decode_map_png(bytes: &[u8]) -> Result<DecodedMap, LoadError> {
    // Far above any minimap art the game ships, and small enough to allocate.
    const MAX_PNG_BYTES: usize = 16 << 20;
    const MAX_SIDE: u32 = 4096;

    if bytes.len() > MAX_PNG_BYTES {
        return Err(LoadError::MapTooLarge);
    }

    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info()?;
    let header = reader.info();
    if header.width > MAX_SIDE || header.height > MAX_SIDE {
        return Err(LoadError::MapTooLarge);
    }

    let mut buffer = vec![0u8; reader.output_buffer_size().ok_or(LoadError::MapTooLarge)?];
    let info = reader.next_frame(&mut buffer)?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(LoadError::MapBitDepth { bit_depth: info.bit_depth });
    }
    buffer.truncate(info.buffer_size());
    let size = [info.width as usize, info.height as usize];

    let pixels = match info.color_type {
        png::ColorType::Rgba => MapPixels::Rgba(buffer),
        png::ColorType::Rgb => MapPixels::Rgb(buffer),
        color_type => return Err(LoadError::MapColorType { color_type }),
    };

    Ok(DecodedMap { size, pixels })
}
