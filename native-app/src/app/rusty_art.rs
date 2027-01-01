//! Daruma Rusty's crab-daruma mascot, painted with egui vector shapes.
//!
//! The same design as `brand/daruma-rusty-icon.svg`: an oxidised copper-orange
//! carapace, verdigris claws and legs, a cream daruma face with heavy iron brows
//! and the first eye painted in ember rust on the doll's left (the viewer's
//! right). The viewer's-left socket stays blank ivory.

use crate::theme::with_alpha;
use eframe::egui::{self, Color32, CornerRadius, Stroke, StrokeKind};

type Pt = (f32, f32);

fn cubic(a: Pt, b: Pt, c: Pt, d: Pt, n: usize) -> Vec<Pt> {
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let x = mt * mt * mt * a.0 + 3.0 * mt * mt * t * b.0 + 3.0 * mt * t * t * c.0 + t * t * t * d.0;
        let y = mt * mt * mt * a.1 + 3.0 * mt * mt * t * b.1 + 3.0 * mt * t * t * c.1 + t * t * t * d.1;
        out.push((x, y));
    }
    out
}

fn curves(segments: &[(Pt, Pt, Pt, Pt, usize)]) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::new();
    for (i, &(a, b, c, d, n)) in segments.iter().enumerate() {
        let v = cubic(a, b, c, d, n);
        if i == 0 {
            out.extend(v);
        } else {
            out.extend(v.into_iter().skip(1));
        }
    }
    out
}

fn oval_rot(cx: f32, cy: f32, rx: f32, ry: f32, deg: f32, n: usize) -> Vec<Pt> {
    let (s, c) = deg.to_radians().sin_cos();
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let x = rx * a.cos();
            let y = ry * a.sin();
            (cx + x * c - y * s, cy + x * s + y * c)
        })
        .collect()
}

/// Paint the crab-daruma mascot. `size` is roughly the full height in points;
/// it keeps its rust-and-cream colours in every theme, and takes an optional
/// accent glow while the transport runs.
pub(super) fn paint_rusty(p: &egui::Painter, center: egui::Pos2, size: f32, glow: Option<Color32>) {
    let k = size / 1000.0;
    if k <= 0.0 {
        return;
    }

    let ink = Color32::from_rgb(0x28, 0x14, 0x0e);
    let rust = Color32::from_rgb(0xd7, 0x5c, 0x28);
    let rust_light = Color32::from_rgb(0xff, 0xc4, 0x83);
    let rust_claw = Color32::from_rgb(0xe5, 0x70, 0x32);
    let rust_core = Color32::from_rgb(0x24, 0x0d, 0x07);
    let patina = Color32::from_rgb(0x5c, 0xa3, 0x91);
    let patina_light = Color32::from_rgb(0xb4, 0xe4, 0xd2);
    let patina_dark = Color32::from_rgb(0x2f, 0x6f, 0x66);
    let cream = Color32::from_rgb(0xfa, 0xea, 0xd1);
    let blank_eye = Color32::from_rgb(0xf4, 0xea, 0xd7);
    let ember = Color32::from_rgb(0xf2, 0x69, 0x26);

    let at = |x: f32, y: f32| egui::pos2(center.x + (x - 512.0) * k, center.y + (y - 502.0) * k);
    let to_pts = |pts: &[Pt]| -> Vec<egui::Pos2> { pts.iter().map(|&(x, y)| at(x, y)).collect() };
    let mirror = |pts: &[Pt], side: f32| -> Vec<Pt> {
        pts.iter().map(|&(x, y)| (512.0 + side * (x - 512.0), y)).collect()
    };

    let dot = |x: f32, y: f32, r: f32, c: Color32| {
        p.circle_filled(at(x, y), (r * k).max(0.3), c);
    };
    let ring = |x: f32, y: f32, r: f32, w: f32, c: Color32| {
        p.circle_stroke(at(x, y), (r * k).max(0.3), Stroke::new((w * k).max(0.45), c));
    };
    let stroke = |pts: &[Pt], w: f32, c: Color32| {
        if pts.len() >= 2 {
            p.add(egui::Shape::line(to_pts(pts), Stroke::new((w * k).max(0.55), c)));
        }
    };
    let stroke_round = |pts: &[Pt], w: f32, c: Color32| {
        stroke(pts, w, c);
        if let (Some(&a), Some(&b)) = (pts.first(), pts.last()) {
            dot(a.0, a.1, w * 0.5, c);
            dot(b.0, b.1, w * 0.5, c);
        }
    };
    let poly = |pts: &[Pt], fill: Color32, stroke_w: f32, stroke_c: Color32| {
        if pts.len() >= 3 {
            let st = if stroke_w > 0.0 {
                Stroke::new((stroke_w * k).max(0.5), stroke_c)
            } else {
                Stroke::NONE
            };
            p.add(egui::Shape::convex_polygon(to_pts(pts), fill, st));
        }
    };
    let oval = |pts: &[Pt], fill: Color32, stroke_w: f32, stroke_c: Color32| {
        poly(pts, fill, stroke_w, stroke_c);
    };
    let soft_oval = |cx: f32, cy: f32, rx: f32, ry: f32, deg: f32, fill: Color32| {
        let pts = oval_rot(cx, cy, rx, ry, deg, 28);
        poly(&pts, fill, 0.0, ink);
    };
    let stroke_chain = |pts: &[Pt], outer: f32, inner: f32, color: Color32| {
        for &(x, y) in pts {
            dot(x, y, outer * 0.5, ink);
        }
        for &(x, y) in pts {
            dot(x, y, inner * 0.5, color);
        }
    };
    let limb = |pts: &[Pt], color: Color32, outer: f32, inner: f32, knobs: &[Pt], tip: bool| {
        let stroked: &[Pt] = if tip { &pts[..pts.len() - 1] } else { pts };
        stroke(stroked, outer, ink);
        stroke(stroked, inner, color);
        for &(x, y) in knobs {
            dot(x, y, outer * 0.62, ink);
            dot(x, y, inner * 0.86, color);
            dot(
                x - outer * 0.12,
                y - outer * 0.16,
                inner * 0.24,
                Color32::from_rgba_unmultiplied(255, 224, 176, 150),
            );
        }
        if tip {
            let (ax, ay) = pts[pts.len() - 2];
            let (bx, by) = pts[pts.len() - 1];
            let dx = bx - ax;
            let dy = by - ay;
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let ux = dx / len;
            let uy = dy / len;
            let px = -uy;
            let py = ux;
            let half = outer * 0.56;
            let bx0 = ax - ux * outer * 0.30;
            let by0 = ay - uy * outer * 0.30;
            let tri = [
                (bx0 + px * half, by0 + py * half),
                (bx0 - px * half, by0 - py * half),
                (bx, by),
            ];
            poly(&tri, ink, 0.0, ink);
            let ih = inner * 0.50;
            let q1 = (bx0 + px * ih + ux * outer * 0.24, by0 + py * ih + uy * outer * 0.24);
            let q2 = (bx0 - px * ih + ux * outer * 0.24, by0 - py * ih + uy * outer * 0.24);
            let tip_inner = (ax + ux * len * 0.84, ay + uy * len * 0.84);
            poly(&[q1, q2, tip_inner], color, 0.0, color);
        }
    };

    if let Some(g) = glow {
        p.circle_filled(at(512.0, 502.0), 490.0 * k, with_alpha(g, 18));
        p.circle_stroke(
            at(512.0, 502.0),
            480.0 * k,
            Stroke::new((2.2 * k).max(0.8), with_alpha(g, 68)),
        );
    }

    // Four jointed legs per side, behind the carapace.
    let legs: [[Pt; 4]; 4] = [
        [(334.0, 530.0), (228.0, 502.0), (136.0, 552.0), (62.0, 660.0)],
        [(328.0, 594.0), (204.0, 602.0), (108.0, 680.0), (54.0, 804.0)],
        [(342.0, 664.0), (218.0, 704.0), (136.0, 802.0), (104.0, 922.0)],
        [(390.0, 728.0), (298.0, 790.0), (228.0, 882.0), (256.0, 990.0)],
    ];
    for side in [-1.0f32, 1.0] {
        for leg in &legs {
            let pts = mirror(leg, side);
            limb(&pts, patina, 32.0, 17.0, &pts[1..3], true);
        }
    }

    // Raised pincers: patina arm, rust upper finger and palm, patina lower thumb.
    for side in [-1.0f32, 1.0] {
        let arm = mirror(&[(326.0, 520.0), (256.0, 438.0), (202.0, 348.0)], side);
        limb(&arm, patina, 54.0, 32.0, &arm[1..2], false);

        let upper = curves(&[
            ((154.0, 238.0), (104.0, 196.0), (86.0, 130.0), (122.0, 84.0), 12),
            ((122.0, 84.0), (154.0, 40.0), (226.0, 30.0), (282.0, 62.0), 12),
            ((282.0, 62.0), (298.0, 72.0), (304.0, 84.0), (298.0, 96.0), 5),
        ]);
        stroke_chain(&mirror(&upper, side), 76.0, 52.0, rust_claw);
        let upper_hi = curves(&[
            ((140.0, 220.0), (100.0, 174.0), (96.0, 120.0), (132.0, 78.0), 10),
            ((132.0, 78.0), (164.0, 46.0), (222.0, 42.0), (266.0, 60.0), 10),
        ]);
        stroke(&mirror(&upper_hi, side), 8.0, with_alpha(rust_light, 150));

        let lower = curves(&[
            ((184.0, 288.0), (226.0, 286.0), (266.0, 264.0), (292.0, 232.0), 10),
            ((292.0, 232.0), (304.0, 214.0), (300.0, 192.0), (282.0, 186.0), 6),
        ]);
        stroke_chain(&mirror(&lower, side), 62.0, 40.0, patina);
        let lower_hi = curves(&[((200.0, 272.0), (230.0, 264.0), (260.0, 242.0), (282.0, 214.0), 8)]);
        stroke(&mirror(&lower_hi, side), 7.0, with_alpha(patina_light, 150));

        let palm = mirror(&oval_rot(154.0, 266.0, 88.0, 72.0, -28.0, 40), side);
        oval(&palm, rust_claw, 14.0, ink);
        let palm_hi = curves(&[((94.0, 246.0), (112.0, 214.0), (144.0, 192.0), (184.0, 184.0), 10)]);
        stroke(&mirror(&palm_hi, side), 9.0, with_alpha(rust_light, 160));

        for &(sx, sy, r, c) in &[
            (112.0, 282.0, 14.0, Color32::from_rgba_unmultiplied(122, 43, 21, 125)),
            (184.0, 312.0, 9.0, Color32::from_rgba_unmultiplied(75, 141, 125, 180)),
            (92.0, 242.0, 9.0, Color32::from_rgba_unmultiplied(122, 43, 21, 115)),
            (160.0, 166.0, 10.0, Color32::from_rgba_unmultiplied(75, 141, 125, 170)),
            (220.0, 244.0, 7.0, Color32::from_rgba_unmultiplied(255, 224, 176, 160)),
            (252.0, 62.0, 8.0, Color32::from_rgba_unmultiplied(122, 43, 21, 115)),
        ] {
            let x = 512.0 + side * (sx - 512.0);
            dot(x, sy, r, c);
        }
    }

    // Eye stalks peeking over the shell.
    for side in [-1.0f32, 1.0] {
        let stalk = mirror(&[(458.0, 312.0), (428.0, 248.0)], side);
        limb(&stalk, patina, 24.0, 12.0, &[], false);
        let ex = 512.0 + side * (424.0 - 512.0);
        dot(ex, 238.0, 25.0, ink);
        dot(ex, 238.0, 16.0, patina);
        dot(ex - 5.0 * side, 232.0, 6.0, Color32::from_rgba_unmultiplied(255, 244, 221, 205));
    }

    // Carapace.
    let body = curves(&[
        ((512.0, 292.0), (676.0, 292.0), (782.0, 396.0), (782.0, 542.0), 14),
        ((782.0, 542.0), (782.0, 670.0), (670.0, 760.0), (512.0, 760.0), 14),
        ((512.0, 760.0), (354.0, 760.0), (242.0, 670.0), (242.0, 542.0), 14),
        ((242.0, 542.0), (242.0, 396.0), (348.0, 292.0), (512.0, 292.0), 14),
    ]);
    poly(&body, rust, 14.0, ink);
    soft_oval(390.0, 378.0, 110.0, 76.0, -16.0, Color32::from_rgba_unmultiplied(255, 224, 176, 76));
    soft_oval(512.0, 706.0, 190.0, 52.0, 0.0, Color32::from_rgba_unmultiplied(40, 14, 8, 70));
    soft_oval(300.0, 560.0, 36.0, 46.0, 0.0, Color32::from_rgba_unmultiplied(90, 157, 140, 95));
    soft_oval(722.0, 528.0, 28.0, 38.0, 0.0, Color32::from_rgba_unmultiplied(90, 157, 140, 90));
    for &(x, y, r, c) in &[
        (262.0, 630.0, 16.0, Color32::from_rgba_unmultiplied(75, 141, 125, 150)),
        (756.0, 596.0, 14.0, Color32::from_rgba_unmultiplied(75, 141, 125, 140)),
        (322.0, 350.0, 13.0, Color32::from_rgba_unmultiplied(75, 141, 125, 150)),
        (704.0, 342.0, 10.0, Color32::from_rgba_unmultiplied(75, 141, 125, 140)),
    ] {
        dot(x, y, r, c);
    }
    for side in [-1.0f32, 1.0] {
        let seam_l = mirror(&curves(&[((512.0, 292.0), (428.0, 300.0), (360.0, 328.0), (314.0, 378.0), 10)]), side);
        stroke(&seam_l, 7.0, Color32::from_rgba_unmultiplied(40, 20, 14, 95));
        let seam_c = mirror(&curves(&[((512.0, 292.0), (500.0, 312.0), (488.0, 326.0), (470.0, 338.0), 6)]), side);
        stroke(&seam_c, 7.0, Color32::from_rgba_unmultiplied(40, 20, 14, 80));
    }
    for &(x, y, r) in &[(442.0, 322.0, 9.0), (512.0, 304.0, 10.0), (582.0, 322.0, 9.0)] {
        dot(x, y, r, ink);
        dot(x, y, r * 0.56, patina);
    }

    // Cream face plate.
    let outer = egui::Rect::from_min_max(at(286.0, 330.0), at(738.0, 710.0));
    p.rect_filled(outer, CornerRadius::same((136.0 * k).round().clamp(2.0, 255.0) as u8), ink);
    let inner = egui::Rect::from_min_max(at(300.0, 344.0), at(724.0, 696.0));
    p.rect_filled(inner, CornerRadius::same((122.0 * k).round().clamp(2.0, 255.0) as u8), cream);
    p.rect_stroke(
        inner,
        CornerRadius::same((114.0 * k).round().clamp(2.0, 255.0) as u8),
        Stroke::new((4.0 * k).max(0.5), Color32::from_rgba_unmultiplied(0xa8, 0x75, 0x48, 115)),
        StrokeKind::Inside,
    );
    soft_oval(512.0, 402.0, 174.0, 44.0, 0.0, Color32::from_rgba_unmultiplied(255, 253, 244, 52));

    let draw_eye = |cx: f32, cy: f32, r: f32, painted: bool| {
        if painted {
            dot(cx, cy, r * 0.86, Color32::from_rgba_unmultiplied(255, 122, 42, 60));
        }
        dot(cx, cy, r + 13.0, ink);
        dot(cx, cy, r, cream);
        ring(cx, cy, r + 5.0, 7.0, patina);
        ring(cx, cy, r, 4.0, Color32::from_rgba_unmultiplied(255, 244, 221, 105));
        if painted {
            dot(cx, cy, r * 0.64, ember);
            dot(cx, cy, r * 0.48, Color32::from_rgba_unmultiplied(255, 177, 88, 90));
            ring(cx, cy, r * 0.64, (r * 0.065).max(4.0), Color32::from_rgba_unmultiplied(42, 19, 13, 185));
            dot(cx, cy, r * 0.31, rust_core);
            ring(cx, cy, r * 0.18, 3.0, Color32::from_rgba_unmultiplied(255, 154, 74, 90));
            let g = oval_rot(cx - r * 0.24, cy - r * 0.28, r * 0.17, r * 0.12, -28.0, 20);
            p.add(egui::Shape::convex_polygon(
                to_pts(&g),
                Color32::from_rgba_unmultiplied(255, 248, 232, 240),
                Stroke::NONE,
            ));
            dot(cx + r * 0.22, cy + r * 0.25, r * 0.07, Color32::from_rgba_unmultiplied(255, 213, 166, 170));
        } else {
            dot(cx, cy, r * 0.64, blank_eye);
            ring(cx, cy, r * 0.56, (r * 0.09).max(5.0), patina_dark);
            dot(cx, cy, r * 0.34, cream);
            ring(cx, cy, r * 0.34, 3.0, Color32::from_rgba_unmultiplied(0x3e, 0x68, 0x5d, 140));
            let g = oval_rot(cx - r * 0.15, cy - r * 0.18, r * 0.14, r * 0.09, -28.0, 20);
            p.add(egui::Shape::convex_polygon(
                to_pts(&g),
                Color32::from_rgba_unmultiplied(255, 255, 255, 205),
                Stroke::NONE,
            ));
        }
    };
    draw_eye(394.0, 480.0, 86.0, false);
    draw_eye(630.0, 480.0, 86.0, true);

    // Heavy iron brows.
    for side in [-1.0f32, 1.0] {
        let brow = mirror(&curves(&[((272.0, 362.0), (326.0, 326.0), (398.0, 334.0), (458.0, 398.0), 12)]), side);
        stroke_round(&brow, 26.0, ink);
        let hi = mirror(&curves(&[((290.0, 350.0), (338.0, 322.0), (396.0, 330.0), (446.0, 380.0), 10)]), side);
        stroke_round(&hi, 7.0, Color32::from_rgba_unmultiplied(0xa9, 0x4a, 0x26, 140));
    }

    // Curled moustache and crab mouth plates.
    for side in [-1.0f32, 1.0] {
        let m = curves(&[
            ((500.0, 620.0), (474.0, 638.0), (438.0, 636.0), (408.0, 612.0), 8),
            ((408.0, 612.0), (384.0, 592.0), (348.0, 592.0), (330.0, 612.0), 8),
            ((330.0, 612.0), (320.0, 626.0), (332.0, 640.0), (348.0, 638.0), 6),
            ((348.0, 638.0), (358.0, 636.0), (362.0, 626.0), (354.0, 620.0), 4),
        ]);
        stroke_round(&mirror(&m, side), 20.0, ink);
        let hi = mirror(&curves(&[((498.0, 612.0), (472.0, 626.0), (438.0, 622.0), (410.0, 600.0), 8)]), side);
        stroke_round(&hi, 5.0, Color32::from_rgba_unmultiplied(255, 217, 166, 110));
    }
    let mouth = [
        (446.0, 662.0),
        (512.0, 678.0),
        (578.0, 662.0),
        (568.0, 692.0),
        (512.0, 708.0),
        (456.0, 692.0),
    ];
    poly(&mouth, patina, 11.0, ink);
    for &(x, y2) in &[(480.0, 698.0), (512.0, 704.0), (544.0, 698.0)] {
        stroke(&[(x, 676.0), (x, y2)], 6.0, Color32::from_rgba_unmultiplied(249, 234, 209, 205));
    }
    for &(x, y, r) in &[(330.0, 668.0, 12.0), (694.0, 668.0, 12.0)] {
        dot(x, y, r, ink);
        dot(x, y, r * 0.52, patina);
    }
}
