//! Draws the marriage card image: the partner's whole avatar as a square.
//! The text lives in the Discord embed, so the image needs no fonts.

use image::{imageops::FilterType, Rgba, RgbaImage};

pub const SIZE: u32 = 512;

const MINT: [f32; 3] = [196.0, 238.0, 226.0];
const PINK: [f32; 3] = [252.0, 196.0, 222.0];

fn gradient() -> RgbaImage {
    let mut img = RgbaImage::new(SIZE, SIZE);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let t = (x as f32 / SIZE as f32 + y as f32 / SIZE as f32) / 2.0;
        let mix = |i: usize| (MINT[i] + (PINK[i] - MINT[i]) * t) as u8;
        *px = Rgba([mix(0), mix(1), mix(2), 255]);
    }
    img
}

/// Render the card to PNG bytes. `avatar` is an encoded image (png, jpeg, webp or gif) that is
/// scaled to fill the square. Without a usable avatar the card is a plain gradient.
pub fn render(avatar: Option<&[u8]>) -> anyhow::Result<Vec<u8>> {
    let img = avatar
        .and_then(|bytes| image::load_from_memory(bytes).ok())
        .map(|decoded| {
            decoded
                .resize_to_fill(SIZE, SIZE, FilterType::Lanczos3)
                .to_rgba8()
        })
        .unwrap_or_else(gradient);

    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_square_png_without_avatar() {
        let png = render(None).expect("render");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).expect("decode");
        assert_eq!((decoded.width(), decoded.height()), (SIZE, SIZE));
    }

    #[test]
    fn whole_avatar_is_scaled_to_a_square() {
        // A 2:1 test image; the output must still be square and keep its colour.
        let src = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        src.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let png = render(Some(bytes.get_ref())).expect("render");
        let decoded = image::load_from_memory(&png).expect("decode").to_rgba8();
        assert_eq!(decoded.dimensions(), (SIZE, SIZE));
        assert_eq!(decoded.get_pixel(SIZE / 2, SIZE / 2), &Rgba([10, 20, 30, 255]));
    }
}
