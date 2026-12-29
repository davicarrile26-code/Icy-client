use std::f32::consts::PI;

use mako_render::{Color, Ui, Weight, rgb};

const WHITE: u32 = 0xeef4fa;
const BLUE: u32 = 0x0878f9;
const LIGHT_BLUE: u32 = 0x5aa2ff;
pub const MARK_ASPECT: f32 = 1.0;
const MARK_HEIGHT: f32 = 1.0;
const GAP: f32 = 0.5;
const TRACKING: f32 = 0.16;

#[derive(Clone, Copy)]
pub struct Colors {
    pub body: Color,
    pub shade: Color,
    pub word: Color,
}

impl Colors {
    pub fn flat(color: Color) -> Self {
        Self {
            body: color,
            shade: color,
            word: color,
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            body: rgb(WHITE),
            shade: rgb(BLUE),
            word: rgb(LIGHT_BLUE),
        }
    }
}

pub fn mark_lockup_height(size: f32) -> f32 {
    (size * MARK_HEIGHT).max(size * mako_render::ui::LINE_HEIGHT)
}

pub fn lockup_size(ui: &mut Ui, size: f32, name: bool) -> (f32, f32) {
    let mark_h = size * MARK_HEIGHT;
    let mut width = mark_h * MARK_ASPECT;
    if name {
        width += size * GAP + wordmark_width(ui, size);
    }
    (width, mark_h.max(ui.line_height(size)))
}

pub fn lockup(ui: &mut Ui, (x, y): (f32, f32), size: f32, name: bool, colors: Colors) -> f32 {
    let mark_h = size * MARK_HEIGHT;
    let line = ui.line_height(size);
    let middle = y + mark_h.max(line) / 2.0;
    let mark_w = mark(ui, (x, middle - mark_h / 2.0), mark_h, colors);
    if !name {
        return mark_w;
    }
    let text_x = x + mark_w + size * GAP;
    let at = Some((text_x, middle - line / 2.0));
    mark_w + size * GAP + wordmark(ui, at, size, colors, "CLIENT")
}

pub fn lockup_store(ui: &mut Ui, (x, y): (f32, f32), size: f32, colors: Colors) -> f32 {
    let mark_h = size * MARK_HEIGHT;
    let line = ui.line_height(size);
    let middle = y + mark_h.max(line) / 2.0;
    let mark_w = mark(ui, (x, middle - mark_h / 2.0), mark_h, colors);
    let text_x = x + mark_w + size * GAP;
    let at = Some((text_x, middle - line / 2.0));
    mark_w + size * GAP + wordmark(ui, at, size, colors, "STORE")
}

fn wordmark_width(ui: &mut Ui, size: f32) -> f32 {
    wordmark(ui, None, size, Colors::default(), "CLIENT")
}

fn wordmark(ui: &mut Ui, at: Option<(f32, f32)>, size: f32, colors: Colors, second: &str) -> f32 {
    let tracking = size * TRACKING;
    let space = ui.text_width(" ", size, Weight::Brand);
    let mut buf = [0u8; 4];
    let mut width = 0.0;
    for (index, (word, color)) in [("ICY", colors.body), (second, colors.word)]
        .into_iter()
        .enumerate()
    {
        if index > 0 {
            width += space + tracking;
        }
        for (i, c) in word.chars().enumerate() {
            if i > 0 {
                width += tracking;
            }
            let glyph = c.encode_utf8(&mut buf);
            if let Some((x, y)) = at {
                ui.text(x + width, y, glyph, size, Weight::Brand, color);
            }
            width += ui.text_width(glyph, size, Weight::Brand);
        }
    }
    width
}

/// Draws the Icy Client snowflake mark used by the launcher icon.
pub fn mark(ui: &mut Ui, (x, y): (f32, f32), height: f32, colors: Colors) -> f32 {
    if height <= 0.0 {
        return 0.0;
    }

    let scale = ui.scale().max(1.0);
    let step = 1.0 / scale;
    let x = (x * scale).round() / scale;
    let y = (y * scale).round() / scale;

    // The blue rounded tile and white six-armed snowflake match the Icy app mark.
    ui.rect(x, y, height, height, colors.shade, height * 0.2);

    let center = (x + height * 0.5, y + height * 0.5);
    let radius = height * 0.39;
    let line = (height * 0.085).max(step);
    let branch_start = height * 0.235;
    let branch_end = height * 0.365;
    let branch_angle = 0.72;

    for arm in 0..6 {
        let angle = arm as f32 * PI / 3.0;
        let direction = (angle.cos(), angle.sin());
        let endpoint = (
            center.0 + direction.0 * radius,
            center.1 + direction.1 * radius,
        );
        ui.line(center, endpoint, line, colors.body);

        let base = (
            center.0 + direction.0 * branch_start,
            center.1 + direction.1 * branch_start,
        );
        for side in [-1.0_f32, 1.0] {
            let branch = angle + PI + side * branch_angle;
            let tip = (
                center.0 + branch_end * branch.cos(),
                center.1 + branch_end * branch.sin(),
            );
            ui.line(base, tip, line, colors.body);
        }
    }

    height * MARK_ASPECT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockup_width_matches_what_is_drawn() {
        let mut ui = Ui::new();
        ui.begin(1280, 720, 2.0);
        let (width, height) = lockup_size(&mut ui, 7.0, true);
        let drawn = lockup(&mut ui, (10.0, 10.0), 7.0, true, Colors::default());
        assert!((width - drawn).abs() < 0.01);
        assert!(height >= 7.0 * MARK_HEIGHT);
        let (mark_only, _) = lockup_size(&mut ui, 7.0, false);
        assert!(mark_only < width);
    }

    #[test]
    fn icy_mark_uses_a_square_aspect_ratio() {
        assert_eq!(MARK_ASPECT, 1.0);
        assert_eq!(MARK_HEIGHT, 1.0);
    }
}
