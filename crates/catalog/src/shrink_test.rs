// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

use super::shrunk;

fn written(picture: &DynamicImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn poster(width: u32, height: u32) -> DynamicImage {
    RgbImage::from_pixel(width, height, Rgb([200, 40, 40])).into()
}

#[test]
fn a_picture_gets_the_width_that_was_asked_for_and_keeps_its_shape() {
    for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
        let bytes = written(&poster(460, 650), format);

        let made = shrunk(&bytes, 160).unwrap();

        assert!(made.starts_with(&[0xFF, 0xD8, 0xFF]), "{format:?}");
        let made = image::load_from_memory(&made).unwrap().into_rgb8();
        assert_eq!(made.dimensions(), (160, 226), "{format:?}");
        let Rgb([red, green, blue]) = *made.get_pixel(80, 100);
        assert!(red > 190 && green < 60 && blue < 60, "{format:?}");
    }
}

#[test]
fn an_original_that_is_as_good_is_left_alone() {
    let narrow = written(&poster(230, 325), ImageFormat::Png);
    assert_eq!(shrunk(&narrow, 240), None);
    assert_eq!(shrunk(&narrow, 230), None);

    let logo: DynamicImage = RgbaImage::from_pixel(460, 650, Rgba([9, 9, 9, 100])).into();
    assert_eq!(shrunk(&written(&logo, ImageFormat::Png), 160), None);
    // An alpha channel that hides nothing is no reason.
    let solid: DynamicImage = RgbaImage::from_pixel(460, 650, Rgba([9, 9, 9, 255])).into();
    assert!(shrunk(&written(&solid, ImageFormat::Png), 160).is_some());

    // Damaged, or of a kind that is not read here.
    assert_eq!(shrunk(b"\x89PNG\r\n\x1a\nmade-up picture", 160), None);
    assert_eq!(shrunk(b"\0\0\0\x20ftypavifrest", 160), None);
}
