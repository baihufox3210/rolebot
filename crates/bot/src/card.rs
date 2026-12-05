//! Draws the marriage card as a PNG: a gradient panel, the partner's avatar, her name,
//! the relationship and an affection bar. Pure drawing, no Discord types.

use ab_glyph::{FontVec, PxScale};
use image::{imageops::FilterType, Rgba, RgbaImage};
use imageproc::drawing::{
    draw_filled_circle_mut, draw_filled_rect_mut, draw_hollow_rect_mut, draw_text_mut,
};
use imageproc::rect::Rect;

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 400;

const MINT: [f32; 3] = [196.0, 238.0, 226.0];
const PINK: [f32; 3] = [252.0, 196.0, 222.0];
const ROSE: Rgba<u8> = Rgba([244, 143, 177, 255]);
const DARK: Rgba<u8> = Rgba([74, 44, 58, 255]);
const TITLE: Rgba<u8> = Rgba([200, 60, 110, 255]);
const TRACK: Rgba<u8> = Rgba([230, 220, 226, 255]);
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 240]);

/// Everything the card shows. Owned so it can move into a blocking task.
pub struct Card {
    pub title: String,
    pub name: String,
    /// e.g. "聊得還行（Lv.3）"
    pub relation: String,
    pub affection: i64,
    /// 0.0..=1.0 progress toward the next relationship level.
    pub progress: f32,
    /// Encoded avatar image (png, jpeg, webp or gif). `None` draws a plain circle.
    pub avatar: Option<Vec<u8>>,
}

/// Load a TTF/TTC font from disk. `None` if it is missing or unreadable.
pub fn load_font(path: &str) -> Option<FontVec> {
    let bytes = std::fs::read(path).ok()?;
    FontVec::try_from_vec_and_index(bytes, 0).ok()
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_owned()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

fn gradient(img: &mut RgbaImage) {
    for (x, y, px) in img.enumerate_pixels_mut() {
        let t = (x as f32 / WIDTH as f32 + y as f32 / HEIGHT as f32) / 2.0;
        let mix = |i: usize| (MINT[i] + (PINK[i] - MINT[i]) * t) as u8;
        *px = Rgba([mix(0), mix(1), mix(2), 255]);
    }
}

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

/// Render the card to PNG bytes.
pub fn render(card: &Card, font: &FontVec) -> anyhow::Result<Vec<u8>> {
    let mut img = RgbaImage::new(WIDTH, HEIGHT);
    gradient(&mut img);

    // White panel with a pink frame.
    draw_filled_rect_mut(
        &mut img,
        Rect::at(24, 24).of_size(WIDTH - 48, HEIGHT - 48),
        WHITE,
    );
    draw_hollow_rect_mut(
        &mut img,
        Rect::at(24, 24).of_size(WIDTH - 48, HEIGHT - 48),
        ROSE,
    );

    // Avatar in a pink ring.
    let (cx, cy, r) = (190, 200, 115);
    draw_filled_circle_mut(&mut img, (cx, cy), r + 6, ROSE);
    draw_filled_circle_mut(&mut img, (cx, cy), r, Rgba([252, 196, 222, 255]));
    if let Some(bytes) = &card.avatar {
        paste_round_avatar(&mut img, bytes, cx, cy, r);
    }

    let tx = 340;
    draw_text_mut(&mut img, TITLE, tx, 60, PxScale::from(48.0), font, &card.title);
    draw_text_mut(
        &mut img,
        DARK,
        tx,
        130,
        PxScale::from(60.0),
        font,
        &truncate(&card.name, 12),
    );
    draw_text_mut(&mut img, DARK, tx, 225, PxScale::from(32.0), font, &card.relation);

    // Affection bar.
    let (bx, by, bw, bh) = (tx, 290, 380u32, 22u32);
    draw_filled_rect_mut(&mut img, Rect::at(bx, by).of_size(bw, bh), TRACK);
    let fill = (bw as f32 * card.progress.clamp(0.0, 1.0)) as u32;
    if fill > 0 {
        draw_filled_rect_mut(&mut img, Rect::at(bx, by).of_size(fill, bh), ROSE);
    }
    draw_text_mut(
        &mut img,
        DARK,
        tx,
        330,
        PxScale::from(28.0),
        font,
        &format!("好感度 {}", card.affection),
    );

    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_keeps_short_names_and_marks_long_ones() {
        assert_eq!(truncate("小明", 12), "小明");
        assert_eq!(truncate("一二三四五", 3), "一二…");
    }

    #[test]
    fn renders_a_png_of_the_expected_size() {
        // Needs a CJK font on disk; skipped quietly when none is configured.
        let Some(font) = std::env::var("CARD_FONT").ok().and_then(|p| load_font(&p)) else {
            eprintln!("CARD_FONT not set; skipping render test");
            return;
        };
        let card = Card {
            title: "今日老婆".into(),
            name: "測試成員".into(),
            relation: "聊得還行（Lv.3）".into(),
            affection: 13,
            progress: 0.3,
            avatar: None,
        };
        let png = render(&card, &font).expect("render");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoded = image::load_from_memory(&png).expect("decode");
        assert_eq!((decoded.width(), decoded.height()), (WIDTH, HEIGHT));
    }
}
