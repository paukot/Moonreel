// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes a picture narrower, so that the page does not decode more of it than it shows.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageReader, Limits};

/// Of JPEG: a poster shows no difference to its original from here on.
const QUALITY: u8 = 85;
/// Far above any poster or banner, and what a small file can still claim to be.
const LARGEST_SIDE: u32 = 8192;
const LARGEST_DECODED: u64 = 128 * 1024 * 1024;

/// The picture `width` pixels wide, as a JPEG. None where the original is as good: it is no
/// wider, it has see-through parts, or it is of a kind that cannot be read here. Blocks.
pub(crate) fn shrunk(bytes: &[u8], width: u32) -> Option<Vec<u8>> {
    let read = || ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    // The size stands at the front: a picture that is narrow enough is not decoded.
    let (from, height) = read().ok()?.into_dimensions().ok()?;
    if from <= width {
        return None;
    }
    let mut reader = read().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(LARGEST_DECODED);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    if is_see_through(&picture) {
        return None;
    }
    let tall = u64::from(height) * u64::from(width) / u64::from(from);
    let height = u32::try_from(tall).ok()?.max(1);
    let smaller = picture.into_rgb8().into();
    let smaller = DynamicImage::resize_exact(&smaller, width, height, FilterType::CatmullRom);
    let mut made = Vec::new();
    smaller
        .write_with_encoder(JpegEncoder::new_with_quality(&mut made, QUALITY))
        .ok()?;
    Some(made)
}

fn is_see_through(picture: &DynamicImage) -> bool {
    picture.color().has_alpha() && picture.to_rgba8().pixels().any(|pixel| pixel.0[3] < 255)
}

#[cfg(test)]
#[path = "shrink_test.rs"]
mod shrink_test;
