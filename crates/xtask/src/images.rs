// SPDX-License-Identifier: Apache-2.0
use crate::{
    icon::{self, Shape},
    write, Result,
};
use std::path::Path;

pub fn png(size: u32, shape: Shape) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size, size);
    let mut pixels = icon::draw(size, shape);
    if shape != Shape::Rounded {
        // iOS rejects icons with an alpha channel.
        encoder.set_color(png::ColorType::Rgb);
        pixels = pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    } else {
        encoder.set_color(png::ColorType::Rgba);
    }
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer.write_image_data(&pixels).expect("pixels");
    writer.finish().expect("end");
    out
}

/// A Mac icon file: PNG images behind four-letter names.
pub fn icns() -> Vec<u8> {
    let kinds = [
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic13", 256),
        (b"ic09", 512),
        (b"ic14", 512),
        (b"ic10", 1024),
    ];
    let mut body = Vec::new();
    for (kind, size) in kinds {
        let image = png(size, Shape::Rounded);
        body.extend_from_slice(kind);
        body.extend((image.len() as u32 + 8).to_be_bytes());
        body.extend(image);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    out
}

/// A Windows icon file that holds PNG images.
pub fn ico() -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = [16, 32, 48, 64, 128, 256].map(|s| (s, png(s, Shape::Rounded))).into();
    let mut out = vec![0, 0, 1, 0, images.len() as u8, 0];
    let mut at = 6 + 16 * images.len();
    for (size, image) in &images {
        out.extend([(size % 256) as u8, (size % 256) as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += image.len();
    }
    images.iter().for_each(|(_, image)| out.extend(image));
    out
}

pub fn write_all(dir: &Path) -> Result {
    for size in [16, 32, 48, 64, 128, 256, 512, 1024] {
        write(&dir.join(format!("icon-{size}.png")), &png(size, Shape::Rounded))?;
    }
    write(&dir.join("icon-full-1024.png"), &png(1024, Shape::Full))?;
    write(&dir.join("birdiebeat.ico"), &ico())?;
    write(&dir.join("birdiebeat.icns"), &icns())
}
