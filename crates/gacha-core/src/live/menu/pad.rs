//! A controller's buttons in the footer of the drawn menu, in the shapes the window draws them in (src/ui/padGlyphs.ts, whose 24 by 24
//! grid these numbers are on) and the colours of the look's key caps. The menu shows them once a button of the controller worked it, and
//! the keys again after a key or a move of the mouse. 3DMigoto hears a controller through XInput only: a PlayStation controller that
//! nothing (Steam Input, DS4Windows) passes on as one never reaches the menu, so it never sees these either.
use super::*;

/// The buttons of a controller's binding ("XB_A", "XB_LEFT_SHOULDER XB_A"), or None for a key.
fn buttons(label: &str) -> Option<Vec<&str>> {
    let v: Vec<&str> = label.split_whitespace().filter(|b| !b.starts_with("no_")).collect();
    (!v.is_empty() && v.iter().all(|b| b.starts_with("XB_"))).then(|| v.iter().map(|b| &b[3..]).collect())
}
const BUMPERS: &[(&str, &str, &str)] = &[("LEFT_SHOULDER", "LB", "L1"), ("RIGHT_SHOULDER", "RB", "R1"), ("LEFT_TRIGGER", "LT", "L2"), ("RIGHT_TRIGGER", "RT", "R2")];
fn is_bumper(b: &str) -> bool { BUMPERS.iter().any(|(n, _, _)| *n == b) }
/// What stands between two buttons held together.
const PLUS: f32 = 0.5;
fn one_w(h: f32, b: &str) -> f32 { if is_bumper(b) { (h * 32.0 / 24.0).round() } else { h } }

/// How wide a controller's buttons are `h` high.
pub(super) fn width(h: f32, label: &str) -> Option<f32> {
    buttons(label).map(|v| v.iter().map(|b| one_w(h, b)).sum::<f32>() + (v.len() - 1) as f32 * (h * PLUS).round())
}

/// The colours of a button and of what is on it.
fn colours(l: Look) -> (Rgb, Rgb) {
    match l {
        Look::Plain => (plain::KEY, plain::TEXT),
        Look::Zzz => (zzz::TEXT, zzz::INK),
        Look::Genshin => (gi::CREAM, gi::INK),
        Look::StarRail => (hsr::PILL, hsr::INK),
        Look::Wuwa => (ww::TEXT, ww::INK),
        Look::Hi3 => (hi3::HEAD, WHITE),
        Look::Endfield => (ef::PAPER, ef::INK),
    }
}

/// Draws them at (x, y) and returns their width.
pub(super) fn draw(c: &mut Canvas, l: &Layout, x: f32, y: f32, h: f32, label: &str) -> Option<f32> {
    let all = buttons(label)?;
    let mut at = x;
    for (i, b) in all.iter().enumerate() {
        if i > 0 {
            let w = (h * PLUS).round();
            c.label(at, y, w, h, "+", l.look.cap_font((h * 0.62).round() as u32), l.look.words(), Align::Center, None);
            at += w;
        }
        button(c, l, at, y, h, b);
        at += one_w(h, b);
    }
    Some(at - x)
}

fn button(c: &mut Canvas, l: &Layout, x: f32, y: f32, h: f32, b: &str) {
    let k = h / 24.0;
    let (face, ink) = colours(l.look);
    let line = (1.9 * k).max(1.2);
    let p = |px: f32, py: f32| (x + px * k, y + py * k);
    let outline = l.look == Look::Hi3;
    let shape = |c: &mut Canvas, sx: f32, sy: f32, w: f32, sh: f32, s: Shape| {
        let (px, py) = p(sx, sy);
        c.shape(px, py, w * k, sh * k, s, Paint::Solid(face), 1.0);
        if outline { c.ring(px, py, w * k, sh * k, s, 1.0, hi3::CYAN, 0.8); }
    };
    let strokes = |c: &mut Canvas, lines: &[&[(f32, f32)]]| for s in lines { let pts: Vec<(f32, f32)> = s.iter().map(|&(a, b)| p(a, b)).collect(); c.stroke(&pts, line, ink, 1.0); };
    let word = |c: &mut Canvas, w: f32, dy: f32, size: f32, s: &str| c.label(x, y + dy * k, w * k, 24.0 * k, s, l.look.cap_font((size * k).round() as u32), ink, Align::Center, None);

    if let Some((_, xbox, ps)) = BUMPERS.iter().find(|(n, _, _)| *n == b) {
        // a bumper is a low bar, a trigger a high one, each with a round back
        let (left, trigger) = (b.starts_with("LEFT"), b.ends_with("TRIGGER"));
        let (top, tall, r) = if trigger { (1.6, 20.8, 10.0 * k) } else { (4.6, 14.8, 6.5 * k) };
        let e = 2.5 * k;
        shape(c, 2.0, top, 28.0, tall, Shape::Corners(if left { [r, e, e, e] } else { [e, r, e, e] }));
        return word(c, 32.0, if trigger { 0.6 } else { 0.0 }, 12.5, if l.ps { ps } else { xbox });
    }
    if let Some(way) = b.strip_prefix("DPAD_") {
        // the whole cross, the way that is meant in the other colour
        let r = Shape::Round(2.0 * k);
        shape(c, 8.0, 1.6, 8.0, 20.8, r);
        shape(c, 1.6, 8.0, 20.8, 8.0, r);
        if outline { let (px, py) = p(8.6, 8.0); c.rect(px, py, 6.8 * k, 8.0 * k, face, 1.0); }
        let (arm, tip): ((f32, f32), [(f32, f32); 3]) = match way {
            "UP" => ((9.4, 3.0), [(10.2, 6.6), (12.0, 4.6), (13.8, 6.6)]),
            "DOWN" => ((9.4, 14.6), [(10.2, 17.4), (12.0, 19.4), (13.8, 17.4)]),
            "LEFT" => ((3.0, 9.4), [(6.6, 10.2), (4.6, 12.0), (6.6, 13.8)]),
            _ => ((14.6, 9.4), [(17.4, 10.2), (19.4, 12.0), (17.4, 13.8)]),
        };
        let (w, t) = if matches!(way, "UP" | "DOWN") { (5.2, 6.4) } else { (6.4, 5.2) };
        let (ax, ay) = p(arm.0, arm.1);
        c.shape(ax, ay, w * k, t * k, Shape::Round(1.2 * k), Paint::Solid(ink), 1.0);
        let pts: Vec<(f32, f32)> = tip.iter().map(|&(a, b)| p(a, b)).collect();
        return c.stroke(&pts, line * 0.8, face, 1.0);
    }
    if let Some(side) = b.strip_suffix("_THUMB") {
        // a stick from above, with an arrow onto it
        shape(c, 4.6, 7.8, 14.8, 14.8, Shape::Pill);
        let (a, z, m) = (p(8.6, 1.4), p(15.4, 1.4), p(12.0, 5.2));
        c.stroke(&[a, m, z], line, face, 1.0);
        return word(c, 24.0, 3.2, 10.5, if side == "LEFT" { "L" } else { "R" });
    }
    shape(c, 1.4, 1.4, 21.2, 21.2, Shape::Pill);
    match (b, l.ps) {
        ("A", true) => strokes(c, &[&[(7.8, 7.8), (16.2, 16.2)], &[(16.2, 7.8), (7.8, 16.2)]]),
        ("B", true) => { let (px, py) = p(6.6, 6.6); c.ring(px, py, 10.8 * k, 10.8 * k, Shape::Pill, line, ink, 1.0); }
        ("X", true) => strokes(c, &[&[(7.8, 7.8), (16.2, 7.8), (16.2, 16.2), (7.8, 16.2), (7.8, 7.8)]]),
        ("Y", true) => strokes(c, &[&[(12.0, 6.4), (17.0, 15.0), (7.0, 15.0), (12.0, 6.4)]]),
        ("A" | "B" | "X" | "Y", false) => word(c, 24.0, 0.0, 15.0, b),
        ("START", _) => strokes(c, &[&[(7.6, 8.2), (16.4, 8.2)], &[(7.6, 12.0), (16.4, 12.0)], &[(7.6, 15.8), (16.4, 15.8)]]),
        ("BACK", true) => strokes(c, &[&[(8.4, 17.0), (8.4, 11.6)], &[(12.0, 14.0), (12.0, 6.6)], &[(15.6, 17.0), (15.6, 11.6)]]),
        ("BACK", false) => strokes(c, &[&[(9.2, 13.4), (6.8, 13.4), (6.8, 7.2), (14.0, 7.2), (14.0, 9.6)], &[(9.8, 10.4), (17.2, 10.4), (17.2, 16.6), (9.8, 16.6), (9.8, 10.4)]]),
        _ => { let (px, py) = p(8.6, 8.6); c.shape(px, py, 6.8 * k, 6.8 * k, Shape::Pill, Paint::Solid(ink), 1.0); }
    }
}
