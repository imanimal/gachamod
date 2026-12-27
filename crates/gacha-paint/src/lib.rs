//! What the first screen that gachamod shows before its page is there (src-tauri/src/firstscreen.rs) draws with, in software and whole numbers:
//! pictures with holes that turn and breathe, the light that runs with its ring, and a painting that lives (living.rs). A crate of its own so
//! that dev builds optimise it (Cargo.toml): without that a frame takes twenty times as long. Windows' own drawing isn't in here, nor
//! unpacking a PNG. Owner: SHELL area.

use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

mod living;
pub use living::{Living, SavedCloth, SavedStream};

/// A picture with holes that lies over the parts and goes with them. `turn`: seconds for one turn round `mid` (its own middle without
/// one), below 0 the other way; only the circle in its box shows then. `breath`: seconds from see-through to whole and back, all in the
/// first `share` of them. `at`: where in them it begins. `on`: the cloth it goes along with. `drift`: it goes so far off its
/// place and back in so many seconds. `stands`: it's a part of the scene, under the words, and stays when they go.
#[derive(Deserialize)]
pub struct SavedLayer { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub png: String, #[serde(default)] pub turn: f32, #[serde(default)] pub mid: Option<(f32, f32)>, #[serde(default)] pub breath: f32, pub share: Option<f32>, #[serde(default)] pub at: f32, pub on: Option<usize>, #[serde(default)] pub drift: Option<(f32, f32, f32)>, #[serde(default)] pub stands: bool }
/// What a light that goes round with the ring shows where it is, a picture with holes: it fades behind it over `tail` of a turn.
#[derive(Deserialize)]
pub struct SavedLit { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub png: String, pub tail: f32 }

/// How much of a turn a running light takes to come up (first.ts FRONT), and how large the pieces are that its way is drawn in.
const FRONT: f32 = 0.02;
const PIECE: i32 = 64;
/// What turns in its place or breathes looks different this often (ms). A running light does with every frame.
pub const CALM: u128 = 33;

/// Left, top, right, bottom.
pub type Area = (i32, i32, i32, i32);

/// A picture without holes: blue, green, red and an unused byte per pixel, the top line first. That's how a window has them; told of
/// another order Windows goes over the pixels one by one, which costs ten times as much as all the rest of a frame.
#[derive(Clone)]
pub struct Pic { pub w: i32, pub h: i32, pub px: Vec<u8> }
/// How a picture in a file (PNG, base64) is unpacked.
pub type Unpack = fn(&str) -> Option<Pic>;
/// A picture with holes, its colours only as strong as it is solid (`Pic::soft`), at (x, y) of the scene until it turns.
#[derive(Clone)]
pub struct Layer { pub x: i32, pub y: i32, pub pic: Arc<Pic>, pub mid: (f32, f32), pub turn: f32, pub breath: f32, pub share: f32, pub at: f32, pub on: Option<usize>, pub drift: Option<(f32, f32, f32)>, pub stands: bool, full: Arc<Vec<bool>> }
/// Where a turning picture has nothing within reach it is stepped over so many pixels at a time: a wide arc is mostly holes.
const CELL: usize = 16;
/// Which cells of a picture have something in them or beside them, line by line.
fn full(pic: &Pic) -> Vec<bool> {
    let (w, cols, rows) = (pic.w as usize, pic.w as usize / CELL + 1, pic.h as usize / CELL + 1);
    let mut some = vec![false; cols * rows];
    for (i, c) in pic.px.chunks_exact(4).enumerate() { if c[3] > 0 { some[i / w / CELL * cols + i % w / CELL] = true; } }
    (0..cols * rows).map(|i| { let (x, y) = (i % cols, i / cols); (y.saturating_sub(1)..(y + 2).min(rows)).any(|v| (x.saturating_sub(1)..(x + 2).min(cols)).any(|u| some[v * cols + u])) }).collect()
}
/// What the ring's light shows, in pieces, so only those near the light are drawn. `strength`: how much shows so many 4096ths of a turn
/// behind the light.
pub struct Lit { pub pieces: Vec<Piece>, strength: Vec<u16>, tail: f32 }
/// Its box in the scene, its pixels, where each of them lies on the round, from the top the way a clock goes in 65536ths of it, and from
/// where to where that is.
pub struct Piece { pub area: Area, pub px: Vec<u32>, round: Vec<u16>, from: f32, to: f32 }

pub fn smooth(p: f32) -> f32 { let p = p.clamp(0.0, 1.0); p * p * (3.0 - 2.0 * p) }
/// A length in another scale.
pub fn times(v: i32, k: f32) -> i32 { (v as f32 * k).round() as i32 }

/// Red and blue of a pixel (or green and what is solid, one byte on), each with room above it to be multiplied: both go in one step.
const TWO: u32 = 0xff_00ff;
pub fn read(px: &[u8]) -> u32 { u32::from_le_bytes([px[0], px[1], px[2], px[3]]) }
/// A pixel of a picture with holes over another, `k` (0 to 256) of the way.
#[inline(always)]
pub fn cover(px: &mut [u8], c: u32, k: u32) {
    let (d, left) = (read(px), 256 - ((((c >> 24) + (c >> 31)) * k + 255) >> 8));
    let (rb, g) = ((c & TWO) * k + (d & TWO) * left + 0x80_0080, (c >> 8 & 0xff) * k + (d >> 8 & 0xff) * left + 0x80);
    px.copy_from_slice(&(rb >> 8 & TWO | g & 0xff00).to_le_bytes());
}

impl Pic {
    /// From red, green, blue and how solid it is.
    pub fn of(w: i32, h: i32, rgba: &[u8]) -> Pic {
        let mut px = rgba.to_vec();
        for c in px.chunks_exact_mut(4) { c.swap(0, 2); }
        Pic { w, h, px }
    }

    /// A picture with holes, `w` by `h` by now.
    pub fn soft(self, w: i32, h: i32) -> Option<Pic> {
        let mut p = self;
        for c in p.px.chunks_exact_mut(4) { for i in 0..3 { c[i] = ((c[i] as u32 * c[3] as u32 + 127) / 255) as u8; } }
        p.fitted(w, h)
    }

    /// Such a picture in another size.
    pub fn fitted(self, w: i32, h: i32) -> Option<Pic> {
        let p = self;
        if (w, h) == (p.w, p.h) { return Some(p); }
        if w < 1 || h < 1 || p.w < 2 || p.h < 2 || w as i64 * h as i64 > 60_000_000 { return None; }
        let at = |v: i32, n: i32, of: i32| (((v as f32 + 0.5) * of as f32 / n as f32 - 0.5).clamp(0.0, of as f32 - 1.01) * 65536.0) as i32;
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| p.between(at(x, w, p.w), at(y, h, p.h)).to_le_bytes()).collect();
        Some(Pic { w, h, px })
    }

    /// The colour between four pixels, `u` from the left and `v` from the top in 65536ths. Both have to be inside.
    #[inline(always)]
    fn between(&self, u: i32, v: i32) -> u32 {
        let (fu, fv) = ((u >> 8 & 255) as u32, (v >> 8 & 255) as u32);
        let (i, line) = (((v >> 16) as usize * self.w as usize + (u >> 16) as usize) * 4, self.w as usize * 4);
        let (a, b) = (&self.px[i..i + 8], &self.px[i + line..i + line + 8]);
        // how much each of the four counts, 256 in all
        let both = (fu * fv) >> 8;
        let all = [(read(a), 256 + both - fu - fv), (read(&a[4..]), fu - both), (read(b), fv - both), (read(&b[4..]), both)];
        let sum = |shift: u32| all.iter().map(|(c, k)| (c >> shift & TWO) * k).sum::<u32>() + 0x80_0080;
        sum(0) >> 8 & TWO | sum(8) & !TWO
    }
}

/// A picture with holes over the pixels of an area of the scene.
pub fn over(out: &mut [u8], pic: &Pic, (x, y): (i32, i32), (x0, y0, x1, y1): Area) {
    let (l, r) = (x.max(x0), (x + pic.w).min(x1));
    for line in y.max(y0)..(y + pic.h).min(y1) {
        if l >= r { break; }
        let (from, to, n) = (((line - y) * pic.w + l - x) as usize * 4, ((line - y0) * (x1 - x0) + l - x0) as usize * 4, (r - l) as usize * 4);
        for (px, c) in out[to..to + n].chunks_exact_mut(4).zip(pic.px[from..from + n].chunks_exact(4)) { if c[3] > 0 { cover(px, read(c), 256); } }
    }
}

impl Layer {
    /// One that doesn't move.
    pub fn of(x: i32, y: i32, pic: Pic) -> Layer {
        Layer { x, y, mid: (x as f32 + pic.w as f32 / 2.0, y as f32 + pic.h as f32 / 2.0), full: Arc::new(full(&pic)), pic: Arc::new(pic), turn: 0.0, breath: 0.0, share: 1.0, at: 0.0, on: None, drift: None, stands: false }
    }

    /// `k`: how much bigger the scene is by now than the page made it.
    pub fn read(l: SavedLayer, k: f32, unpack: Unpack) -> Option<Layer> {
        let (x, y) = (times(l.x, k), times(l.y, k));
        let pic = unpack(&l.png)?.soft(times(l.w, k).max(4), times(l.h, k).max(4))?;
        let still = Layer::of(x, y, pic);
        Some(Layer { mid: l.mid.map_or(still.mid, |m| (m.0 * k, m.1 * k)), turn: l.turn, breath: l.breath, share: l.share.unwrap_or(1.0).clamp(0.01, 1.0), at: l.at, on: l.on,
            drift: l.drift.filter(|d| d.2 > 0.0).map(|d| (d.0 * k, d.1 * k, d.2)), stands: l.stands, ..still })
    }

    /// It has its place, and doesn't go round another one.
    pub fn stays(&self) -> bool { self.turn == 0.0 || self.mid == (self.x as f32 + self.pic.w as f32 / 2.0, self.y as f32 + self.pic.h as f32 / 2.0) }

    /// It looks different from one moment to the next.
    pub fn moves(&self) -> bool { self.turn != 0.0 || self.breath != 0.0 || self.drift.is_some() }

    /// When it last looked different. What stands in the scene goes on in the opening, so it is always where it should be right now.
    pub fn calm(&self, age: Duration) -> Duration { if self.stays() && !self.stands { Duration::from_millis((age.as_millis() / CALM * CALM) as u64) } else { age } }

    /// How far it has turned, and where that puts its middle.
    fn turned(&self, age: Duration) -> (f32, f32, f32) {
        let a = if self.turn == 0.0 { 0.0 } else { (age.as_secs_f32() / self.turn).fract() * std::f32::consts::TAU };
        let (x, y) = (self.x as f32 + self.pic.w as f32 / 2.0 - self.mid.0, self.y as f32 + self.pic.h as f32 / 2.0 - self.mid.1);
        let far = self.drift.map_or(0.0, |d| 0.5 - 0.5 * (age.as_secs_f32() / d.2 * std::f32::consts::TAU).cos());
        let (dx, dy) = self.drift.map_or((0.0, 0.0), |d| (d.0 * far, d.1 * far));
        (a, self.mid.0 + x * a.cos() - y * a.sin() + dx, self.mid.1 + x * a.sin() + y * a.cos() + dy)
    }

    /// The part of the scene it lies on.
    pub fn area(&self, age: Duration) -> Area {
        let (_, x, y) = self.turned(age);
        let (x, y) = (x - self.pic.w as f32 / 2.0, y - self.pic.h as f32 / 2.0);
        (x.floor() as i32, y.floor() as i32, x.ceil() as i32 + self.pic.w, y.ceil() as i32 + self.pic.h)
    }

    /// Over the pixels of an area of the scene. `strong`: how much of it shows, `off`: how far off its place it is.
    pub fn draw(&self, out: &mut [u8], age: Duration, strong: f32, off: (f32, f32), (x0, y0, x1, y1): Area) {
        let breath = if self.breath == 0.0 { 1.0 } else {
            let p = (age.as_secs_f32() / self.breath + self.at).fract() / self.share;
            if p < 1.0 { 0.5 - 0.5 * (p * std::f32::consts::TAU).cos() } else { 0.0 }
        };
        let k = (256.0 * breath * strong).round() as u32;
        if k == 0 { return; }
        let wide = (x1 - x0) as usize;
        if self.turn == 0.0 && self.drift.is_none() && off == (0.0, 0.0) {
            let (x, y) = (self.x, self.y);
            let (l, r) = (x.max(x0), (x + self.pic.w).min(x1));
            for line in y.max(y0)..(y + self.pic.h).min(y1) {
                if l >= r { break; }
                let (from, to) = (((line - y) as usize * self.pic.w as usize + (l - x) as usize) * 4, ((line - y0) as usize * wide + (l - x0) as usize) * 4);
                let n = (r - l) as usize * 4;
                for (px, c) in out[to..to + n].chunks_exact_mut(4).zip(self.pic.px[from..from + n].chunks_exact(4)) { if c[3] > 0 { cover(px, read(c), k); } }
            }
            return;
        }
        let (a, cx, cy) = self.turned(age);
        let ((sin, cos), cx, cy) = (a.sin_cos(), cx + off.0, cy + off.1);
        let (one, reach) = (|v: f32| (v * 65536.0) as i32, self.pic.w.min(self.pic.h) as f32 / 2.0 - 1.0);
        for y in ((cy - reach) as i32).max(y0)..((cy + reach) as i32 + 1).min(y1) {
            let dy = y as f32 + 0.5 - cy;
            let half = (reach * reach - dy * dy).max(0.0).sqrt();
            let first = (cx - half).ceil() as i32;
            let (l, r) = (first.max(x0), ((cx + half).floor() as i32).min(x1));
            if l >= r { continue; }
            let (dx, du, dv) = (first as f32 + 0.5 - cx, one(cos), one(-sin));
            // counted from the line's own start, so a pixel is the same in whichever area it's drawn
            let mut u = one(cos * dx + sin * dy + self.pic.w as f32 / 2.0 - 0.5) + (l - first) * du;
            let mut v = one(cos * dy - sin * dx + self.pic.h as f32 / 2.0 - 0.5) + (l - first) * dv;
            let to = ((y - y0) as usize * wide + (l - x0) as usize) * 4;
            let cols = self.pic.w as usize / CELL + 1;
            for some in out[to..to + (r - l) as usize * 4].chunks_mut(CELL * 4) {
                let n = some.len() as i32 / 4;
                if self.full[((v + dv * (n / 2)) >> 16) as usize / CELL * cols + ((u + du * (n / 2)) >> 16) as usize / CELL] {
                    let (mut u, mut v) = (u, v);
                    for px in some.chunks_exact_mut(4) {
                        let c = self.pic.between(u, v);
                        if c >> 24 > 0 { cover(px, c, k); }
                        (u, v) = (u + du, v + dv);
                    }
                }
                (u, v) = (u + du * n, v + dv * n);
            }
        }
    }
}

impl Lit {
    /// (cx, cy): the ring's middle.
    pub fn read(l: SavedLit, cx: f32, cy: f32, k: f32, unpack: Unpack) -> Option<Lit> {
        let (x, y) = (times(l.x, k), times(l.y, k));
        let pic = unpack(&l.png)?.soft(times(l.w, k).max(1), times(l.h, k).max(1))?;
        // what is fainter than this nobody sees
        let at = |px: i32, py: i32| Some(read(&pic.px[(py as usize * pic.w as usize + px as usize) * 4..])).filter(|c| c >> 24 > 2);
        let mut pieces = Vec::new();
        for (left, top) in (0..pic.h).step_by(PIECE as usize).flat_map(|t| (0..pic.w).step_by(PIECE as usize).map(move |l| (l, t))) {
            let mut a: Area = (i32::MAX, i32::MAX, 0, 0);
            for py in top..(top + PIECE).min(pic.h) { for px in left..(left + PIECE).min(pic.w) {
                if at(px, py).is_some() { a = (a.0.min(px), a.1.min(py), a.2.max(px + 1), a.3.max(py + 1)); }
            } }
            if a.2 == 0 { continue; }
            let mut p = Piece { area: (x + a.0, y + a.1, x + a.2, y + a.3), px: Vec::new(), round: Vec::new(), from: 0.0, to: 0.0 };
            let (mut first, mut ends) = (None, (0i16, 0i16));
            for py in a.1..a.3 { for px in a.0..a.2 {
                let c = at(px, py).unwrap_or(0);
                let round = (((x + px) as f32 + 0.5 - cx).atan2(cy - (y + py) as f32 - 0.5) / std::f32::consts::TAU).rem_euclid(1.0);
                let round = (round * 65536.0) as u32 as u16;
                if c > 0 { let off = round.wrapping_sub(*first.get_or_insert(round)) as i16; ends = (ends.0.min(off), ends.1.max(off)); }
                p.px.push(c);
                p.round.push(round);
            } }
            let first = first.unwrap_or(0) as f32;
            (p.from, p.to) = ((first + ends.0 as f32) / 65536.0, (first + ends.1 as f32 + 1.0) / 65536.0);
            pieces.push(p);
        }
        let tail = l.tail.clamp(0.01, 0.95);
        let strength = (0..4096).map(|i| {
            let (behind, ahead) = ((i as f32 + 0.5) / 4096.0 / tail, 1.0 - (1.0 - (i as f32 + 0.5) / 4096.0) / FRONT);
            (256.0 * if behind < 1.0 { (1.0 - behind) * (1.0 - behind) } else if ahead > 0.0 { ahead * ahead * (3.0 - 2.0 * ahead) } else { 0.0 }).round() as u16
        }).collect();
        Some(Lit { pieces, strength, tail })
    }

    /// The pieces that look different at `now` than they did at `was`, both in turns.
    pub fn changed(&self, was: f32, now: f32) -> impl Iterator<Item = Area> + '_ {
        self.pieces.iter().filter(move |p| (now + FRONT - p.from).rem_euclid(1.0) - (p.to - p.from) <= FRONT + self.tail + now - was).map(|p| p.area)
    }

    /// What shows of it `turned` turns on, over the pixels of an area of the scene. `strong`: how much of all of it (256 all).
    pub fn draw(&self, out: &mut [u8], turned: f32, strong: u32, (x0, y0, x1, y1): Area) {
        let now = (turned.fract() * 65536.0) as u32 as u16;
        for p in &self.pieces {
            let (l, r) = (p.area.0.max(x0), p.area.2.min(x1));
            if l >= r { continue; }
            for y in p.area.1.max(y0)..p.area.3.min(y1) {
                let (from, to, n) = (((y - p.area.1) * (p.area.2 - p.area.0) + l - p.area.0) as usize, ((y - y0) as usize * (x1 - x0) as usize + (l - x0) as usize) * 4, (r - l) as usize);
                for ((px, c), at) in out[to..to + n * 4].chunks_exact_mut(4).zip(&p.px[from..from + n]).zip(&p.round[from..from + n]) {
                    let k = self.strength[(now.wrapping_sub(*at) >> 4) as usize] as u32 * strong >> 8;
                    if k > 0 && *c > 0 { cover(px, *c, k); }
                }
            }
        }
    }
}
