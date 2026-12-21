//! Visual treatment of the Gyro Aim pause page.

use super::{
    draw_text, text_width, ViseCanvasApi, ViseDrawApi, VISE_TEXT_ALIGN_LEFT, VISE_TEXT_ALIGN_RIGHT,
};

use crate::pause::{Page, Row};

use std::sync::Mutex;

type Color = [f32; 4];

const DESIGN_WIDTH: f32 = 1600.0;
const DESIGN_HEIGHT: f32 = 900.0;
const LIST_TOP: f32 = 261.0;
const ROW_HEIGHT: f32 = 50.0;
const FOOTER_RULE_Y: f32 = 836.0;

const WHITE: Color = [0.99, 0.97, 1.0, 1.0];
const MUTED: Color = [0.76, 0.69, 0.83, 1.0];
const PINK: Color = [1.0, 0.30, 0.86, 1.0];
const INK: Color = [0.11, 0.035, 0.14, 1.0];
const RULE: Color = [0.74, 0.49, 0.88, 0.19];

struct Canvas<'a> {
    api: &'a ViseDrawApi,
    x: f32,
    y: f32,
    scale: f32,
}

impl Canvas<'_> {
    unsafe fn rect(&self, [x, y, w, h]: [f32; 4], radius: f32, [r, g, b, a]: Color) {
        let s = self.scale;
        (self.api.draw_rect)(
            self.api.ctx,
            self.x + x * s,
            self.y + y * s,
            w * s,
            h * s,
            r,
            g,
            b,
            a,
            radius * s,
        );
    }

    unsafe fn line(&self, [x1, y1]: [f32; 2], [x2, y2]: [f32; 2], width: f32, [r, g, b, a]: Color) {
        let s = self.scale;
        (self.api.draw_line)(
            self.api.ctx,
            self.x + x1 * s,
            self.y + y1 * s,
            self.x + x2 * s,
            self.y + y2 * s,
            r,
            g,
            b,
            a,
            (width * s).max(1.0),
        );
    }

    unsafe fn path(&self, points: &[[f32; 2]], width: f32, color: Color) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, color);
        }
    }

    unsafe fn text(
        &self,
        [x, y]: [f32; 2],
        label: &str,
        size: f32,
        [r, g, b, a]: Color,
        align: i32,
    ) {
        draw_text(
            self.api,
            self.x + x * self.scale,
            self.y + y * self.scale,
            label,
            size * self.scale,
            r,
            g,
            b,
            a,
            align,
        );
    }

    unsafe fn width(&self, label: &str, size: f32) -> f32 {
        text_width(self.api, label, (size * self.scale).round().max(12.0)) / self.scale
    }

    unsafe fn fitted_text(
        &self,
        pos: [f32; 2],
        label: &str,
        size: f32,
        max_w: f32,
        color: Color,
        align: i32,
    ) {
        let width = self.width(label, size);
        self.text(pos, label, size * (max_w / width).min(1.0), color, align);
    }
}

pub(super) unsafe fn draw(d: &ViseDrawApi, canvas: Option<&ViseCanvasApi>, page: &Page) {
    let (vw, vh) = (d.viewport_width, d.viewport_height);
    let scale = page_scale(vw, vh);
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let c = Canvas {
        api: d,
        x: (vw - DESIGN_WIDTH * scale) * 0.5,
        y: (vh - DESIGN_HEIGHT * scale) * 0.5,
        scale,
    };

    // Keep a trace of the paused scene under the violet tint.
    let bands = 40;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let x = (vw * i as f32 / bands as f32).round();
        let right = (vw * (i + 1) as f32 / bands as f32).round();
        if right > x {
            (d.draw_rect)(
                d.ctx,
                x,
                0.0,
                right - x,
                vh,
                0.045 + 0.075 * t,
                0.03,
                0.075 + 0.1 * t,
                0.91,
                0.0,
            );
        }
    }

    let strings = crate::locale::strings();
    c.rect([80.0, 49.0, 6.0, 68.0], 3.0, PINK);
    c.text([106.0, 47.0], "Vice", 66.0, WHITE, VISE_TEXT_ALIGN_LEFT);
    let wordmark_x = 106.0 + c.width("Vice ", 66.0);
    c.text(
        [wordmark_x, 47.0],
        "GyroAim",
        66.0,
        PINK,
        VISE_TEXT_ALIGN_LEFT,
    );
    c.text(
        [80.0, 163.0],
        strings.title,
        36.0,
        WHITE,
        VISE_TEXT_ALIGN_LEFT,
    );
    c.fitted_text(
        [80.0, 212.0],
        strings.subtitle,
        21.0,
        1010.0,
        MUTED,
        VISE_TEXT_ALIGN_LEFT,
    );

    let left = 80.0;
    let top = LIST_TOP;
    let width = 1020.0;
    let row_height = ROW_HEIGHT;
    c.rect(
        [left, top, width, Row::COUNT as f32 * row_height],
        0.0,
        [0.047, 0.028, 0.075, 0.65],
    );
    for idx in 0..Row::COUNT {
        let row = Row::from_index(idx);
        let y = top + idx as f32 * row_height;
        let selected = page.selected == idx;
        if selected {
            c.rect([left, y, width, 49.0], 4.0, [0.90, 0.26, 0.77, 1.0]);
        } else {
            c.rect([left, y + 49.0, width, 1.0], 0.0, RULE);
        }

        let color = if selected { INK } else { WHITE };
        let value = page.value_label(row);
        let slider = page.slider_fraction(row);
        let value_x = if slider.is_some() { 1032.0 } else { 1044.0 };
        let label_width = if slider.is_some() { 370.0 } else { 655.0 };
        c.fitted_text(
            [104.0, y + 13.0],
            row.label(),
            22.0,
            label_width,
            color,
            VISE_TEXT_ALIGN_LEFT,
        );
        c.fitted_text(
            [value_x, y + 13.0],
            &value,
            22.0,
            260.0,
            color,
            VISE_TEXT_ALIGN_RIGHT,
        );
        if let Some(fraction) = slider {
            let thumb_x = 496.0 + 446.0 * fraction.clamp(0.0, 1.0);
            c.rect(
                [496.0, y + 20.0, 446.0, 10.0],
                0.0,
                if selected {
                    [0.19, 0.06, 0.19, 0.36]
                } else {
                    [0.75, 0.61, 0.81, 0.22]
                },
            );
            if thumb_x > 496.0 {
                c.rect(
                    [496.0, y + 20.0, thumb_x - 496.0, 10.0],
                    0.0,
                    if selected { INK } else { PINK },
                );
            }
            c.rect([thumb_x - 4.0, y + 14.0, 8.0, 22.0], 1.5, WHITE);
        } else if selected && matches!(row, Row::Enabled | Row::InvertX | Row::InvertY) {
            let arrow_x = value_x - c.width(&value, 22.0) - 24.0;
            c.path(
                &[
                    [arrow_x, y + 17.0],
                    [arrow_x - 8.0, y + 25.0],
                    [arrow_x, y + 33.0],
                ],
                2.5,
                INK,
            );
            c.path(
                &[[1066.0, y + 17.0], [1074.0, y + 25.0], [1066.0, y + 33.0]],
                2.5,
                INK,
            );
        }
    }

    draw_help(&c, canvas, Row::from_index(page.selected));
    c.rect(
        [80.0, FOOTER_RULE_Y, 1440.0, 1.0],
        0.0,
        [0.91, 0.24, 0.81, 0.54],
    );
    c.fitted_text(
        [80.0, 850.0],
        strings.footer,
        17.0,
        1440.0,
        MUTED,
        VISE_TEXT_ALIGN_LEFT,
    );
}

unsafe fn draw_help(c: &Canvas<'_>, canvas: Option<&ViseCanvasApi>, row: Row) {
    c.rect(
        [1150.0, 261.0, 370.0, 498.0],
        10.0,
        [0.79, 0.28, 0.91, 0.56],
    );
    c.rect(
        [1152.0, 263.0, 366.0, 494.0],
        8.0,
        [0.081, 0.039, 0.144, 1.0],
    );

    if !draw_controller(c, canvas) {
        draw_controller_outline(c);
    }
    c.rect([1301.0, 287.0, 68.0, 36.0], 4.0, [0.72, 0.14, 0.83, 1.0]);
    let l2_x = 1335.0 - c.width("L2", 26.0) * 0.5;
    c.text([l2_x, 291.0], "L2", 26.0, WHITE, VISE_TEXT_ALIGN_LEFT);

    c.text(
        [1180.0, 530.0],
        "DualSense",
        24.0,
        PINK,
        VISE_TEXT_ALIGN_LEFT,
    );
    c.fitted_text(
        [1180.0, 580.0],
        row.label(),
        20.0,
        310.0,
        MUTED,
        VISE_TEXT_ALIGN_LEFT,
    );
    c.rect([1180.0, 621.0, 310.0, 1.0], 0.0, RULE);
    draw_wrapped(c, 642.0, row.hint(), WHITE);
}

const CARD_WIDTH: u32 = 704;
const CARD_HEIGHT: u32 = 469;
const CARD_PIXELS: &[u8; (CARD_WIDTH * CARD_HEIGHT * 4) as usize] =
    include_bytes!("../../assets/dualsense-card.rgba");

static CARD_CANVAS: Mutex<u32> = Mutex::new(0);

unsafe fn draw_controller(c: &Canvas<'_>, canvas: Option<&ViseCanvasApi>) -> bool {
    let Some(api) = canvas else { return false };
    let (Some(create), Some(update), Some(draw), Some(destroy)) = (
        api.create_canvas,
        api.update_canvas,
        api.draw_canvas,
        api.destroy_canvas,
    ) else {
        return false;
    };
    let ctx = api.base.ctx;
    let mut id = CARD_CANVAS.lock().unwrap_or_else(|e| e.into_inner());
    if *id == 0 {
        let created = create(ctx, CARD_WIDTH, CARD_HEIGHT);
        if created == 0 {
            return false;
        }
        if update(
            ctx,
            created,
            CARD_PIXELS.as_ptr(),
            CARD_PIXELS.len(),
            CARD_WIDTH * 4,
        ) == 0
        {
            destroy(ctx, created);
            return false;
        }
        *id = created;
    }

    let scale = c.scale;
    let w = 342.0;
    let h = w * CARD_HEIGHT as f32 / CARD_WIDTH as f32;
    draw(
        ctx,
        *id,
        c.x + 1164.0 * scale,
        c.y + 292.0 * scale,
        w * scale,
        h * scale,
        1.0,
        1.0,
        1.0,
        1.0,
    ) != 0
}

unsafe fn draw_controller_outline(c: &Canvas<'_>) {
    c.path(
        &[
            [1192.0, 392.0],
            [1214.0, 372.0],
            [1242.0, 358.0],
            [1280.0, 350.0],
        ],
        3.5,
        PINK,
    );
    c.path(
        &[[1197.0, 377.0], [1192.0, 392.0], [1208.0, 391.0]],
        3.5,
        PINK,
    );
    c.path(
        &[
            [1390.0, 350.0],
            [1428.0, 358.0],
            [1456.0, 372.0],
            [1478.0, 392.0],
        ],
        3.5,
        PINK,
    );
    c.path(
        &[[1462.0, 391.0], [1478.0, 392.0], [1473.0, 377.0]],
        3.5,
        PINK,
    );

    // Controller silhouette and controls, drawn with the host's HUD primitives.
    c.path(
        &[
            [1303.0, 378.0],
            [1267.0, 378.0],
            [1249.0, 388.0],
            [1236.0, 415.0],
            [1225.0, 457.0],
            [1227.0, 481.0],
            [1237.0, 493.0],
            [1250.0, 491.0],
            [1279.0, 457.0],
            [1293.0, 451.0],
            [1377.0, 451.0],
            [1391.0, 457.0],
            [1420.0, 491.0],
            [1433.0, 493.0],
            [1443.0, 481.0],
            [1445.0, 457.0],
            [1434.0, 415.0],
            [1421.0, 388.0],
            [1403.0, 378.0],
            [1367.0, 378.0],
        ],
        3.0,
        MUTED,
    );
    c.rect([1302.0, 374.0, 66.0, 41.0], 8.0, [0.58, 0.40, 0.96, 1.0]);
    c.rect([1305.0, 377.0, 60.0, 34.0], 6.0, [0.22, 0.15, 0.35, 1.0]);
    c.line([1264.0, 412.0], [1286.0, 412.0], 4.0, WHITE);
    c.line([1275.0, 401.0], [1275.0, 423.0], 4.0, WHITE);
    for (x, y) in [
        (1388.0, 409.0),
        (1399.0, 398.0),
        (1410.0, 409.0),
        (1399.0, 420.0),
    ] {
        c.rect([x, y, 7.0, 7.0], 3.5, WHITE);
    }
    for x in [1292.0, 1355.0] {
        c.rect([x, 424.0, 23.0, 23.0], 11.5, MUTED);
        c.rect([x + 2.0, 426.0, 19.0, 19.0], 9.5, [0.19, 0.12, 0.29, 1.0]);
    }
}

unsafe fn draw_wrapped(c: &Canvas<'_>, y: f32, label: &str, color: Color) {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in label.split_whitespace() {
        if line.is_empty() {
            line.push_str(word);
            continue;
        }
        let next = format!("{line} {word}");
        if c.width(&next, 18.0) <= 310.0 {
            line = next;
        } else {
            lines.push(std::mem::take(&mut line));
            line.push_str(word);
        }
    }
    lines.push(line);
    // CJK text can have no word breaks, so fit long unbroken lines to the card.
    let step = 22.0_f32.min(66.0 / lines.len() as f32);
    for (i, line) in lines.iter().enumerate() {
        c.fitted_text(
            [1180.0, y + i as f32 * step],
            line,
            step - 4.0,
            310.0,
            color,
            VISE_TEXT_ALIGN_LEFT,
        );
    }
}

fn page_scale(width: f32, height: f32) -> f32 {
    (width / DESIGN_WIDTH).min(height / DESIGN_HEIGHT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_fit_in_small_standard_and_ultrawide_viewports() {
        let hd = page_scale(1920.0, 1080.0);
        let qhd = page_scale(2560.0, 1440.0);
        let uhd = page_scale(3840.0, 2160.0);
        assert!(hd < qhd && qhd < uhd);

        for (width, height) in [
            (800.0, 600.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (3440.0, 1440.0),
        ] {
            let scale = page_scale(width, height);
            assert!(DESIGN_WIDTH * scale <= width + 0.01);
            assert!(DESIGN_HEIGHT * scale <= height + 0.01);
            assert!((LIST_TOP + Row::COUNT as f32 * ROW_HEIGHT) * scale < FOOTER_RULE_Y * scale);
        }
    }
}
