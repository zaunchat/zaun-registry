//! Valid pictures pass and report their header facts; the role limits are the spec's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use zaun_registry::ErrorCode;
use zaun_registry::media::{ImageFormat, MediaRole, inspect_image};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(support::fixtures_dir().join("valid/media").join(name)).unwrap()
}

#[test]
fn valid_pictures_pass() {
    let cases = [
        ("icon.png", MediaRole::Icon, ImageFormat::Png, 64, 64),
        ("icon.webp", MediaRole::Icon, ImageFormat::Webp, 64, 64),
        (
            "screenshot.png",
            MediaRole::Picture,
            ImageFormat::Png,
            128,
            72,
        ),
        (
            "screenshot.webp",
            MediaRole::Picture,
            ImageFormat::Webp,
            320,
            180,
        ),
    ];
    for (name, role, format, w, h) in cases {
        let info = inspect_image(name, &read(name), role).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            (info.format, info.width, info.height, info.metadata),
            (format, w, h, false),
            "{name}"
        );
    }
}

#[test]
fn exif_is_accepted_but_reported_for_stripping() {
    let info = inspect_image("icon.png", &read("exif-location.png"), MediaRole::Icon).unwrap();
    assert!(info.metadata);
}

#[test]
fn role_limits_are_the_spec_limits() {
    let icon = MediaRole::Icon.limits();
    assert_eq!(
        (icon.max_bytes, icon.min_edge, icon.max_edge, icon.square),
        (256 << 10, 64, 1024, true)
    );
    let pic = MediaRole::Picture.limits();
    assert_eq!(
        (pic.max_bytes, pic.max_edge, pic.square),
        (1 << 20, 2560, false)
    );
}

#[test]
fn a_real_size_icon_over_the_cap_is_refused() {
    let big = support::png::gray(512, 512, &[]);
    assert!(big.len() > 256 << 10);
    let e = inspect_image("icon.png", &big, MediaRole::Icon).unwrap_err();
    assert_eq!(e.code, ErrorCode::Limit);
    assert_eq!(e.file.as_deref(), Some("icon.png"));
}

#[test]
fn garbage_never_panics() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let icon = read("icon.png");
    let webp = read("screenshot.webp");
    for round in 0..2000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let (name, src) = if round % 2 == 0 {
            ("a.png", &icon)
        } else {
            ("a.webp", &webp)
        };
        let mut bytes = src.clone();
        let at = usize::try_from(seed % u64::try_from(bytes.len()).unwrap()).unwrap();
        bytes[at] = u8::try_from(seed >> 56).unwrap();
        bytes.truncate(bytes.len() - usize::try_from((seed >> 8) % 4).unwrap());
        let _ = inspect_image(name, &bytes, MediaRole::Picture);
    }
}

#[test]
fn markup_bytes_in_pixels_are_not_markup() {
    // Compressed pixels match short markers by chance; only text is scanned.
    let png = support::png::pattern(64, 64, b"<svg<script<html");
    let info = inspect_image("icon.png", &png, MediaRole::Icon).unwrap();
    assert_eq!((info.width, info.height), (64, 64));
}
