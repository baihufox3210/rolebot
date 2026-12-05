//! Draws the marriage card image: the partner's avatar in the middle of a gradient square.
//! The text lives in the Discord embed, so the image needs no fonts.

use image::{imageops::FilterType, Rgba, RgbaImage};
use imageproc::drawing::draw_filled_circle_mut;

pub const SIZE: u32 = 512;
const RADIUS: i32 = 208;
const RING: i32 = 10;

const MINT: [f32; 3] = [196.0, 238.0, 226.0];
const PINK: [f32; 3] = [252.0, 196.0, 222.0];
const ROSE: Rgba<u8> = Rgba([244, 143, 177, 255]);
const PALE: Rgba<u8> = Rgba([252, 196, 222, 255]);

fn gradient(img: &mut RgbaImage) {
    for (x, y, px) in img.enumerate_pixels_mut() {
        let t = (x as f32 / SIZE as f32 + y as f32 / SIZE as f32) / 2.0;
        let mix = |i: usize| (MINT[i] + (PINK[i] - MINT[i]) * t) as u8;
        *px = Rgba([mix(0), mix(1), mix(2), 255]);
    }
}

/// Copy `bytes` (any common image format) into a circle centred on (cx, cy).
fn paste_round_avatar(img: &mut RgbaImage, bytes: &[u8], cx: i32, cy: i32, r: i32) {
    let Ok(decoded) = image::load_from_memory(bytes) else {
        return;
    };
    let size = (r * 2) as u32;
    let avatar = decoded
        .resize_to_fill(size, size, FilterType::Lanczos3)
        .to_rgba8();
    for (x, y, px) in avatar.enumerate_pixels() {
        let (dx, dy) = (x as i32 - r, y as i32 - r);
        if dx * dx + dy * dy <= r * r {
            img.put_pixel((cx - r + x as i32) as u32, (cy - r + y as i32) as u32, *px);
        }
    }
}

/// Render the card to PNG bytes. `avatar` is an encoded image; `None` draws a plain circle.
pub fn render(avatar: Option<&[u8]>) -> anyhow::Result<Vec<u8>> {
    let mut img = RgbaImage::new(SIZE, SIZE);
    gradient(&mut img);

    let c = (SIZE / 2) as i32;
    draw_filled_circle_mut(&mut img, (c, c), RADIUS + RING, ROSE);
    draw_filled_circle_mut(&mut img, (c, c), RADIUS, PALE);
    if let Some(bytes) = avatar {
        paste_round_avatar(&mut img, bytes, c, c, RADIUS);
    }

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
}
