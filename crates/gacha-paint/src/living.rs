//! A first screen whose painting lives while it stands (First.cloths and streams, src/splash/types.ts): its parts sway like cloth in water,
//! their paint crawls and light goes over them, and small marks run along ways on them. It's drawn in whole numbers, in bands that a few
//! threads share, onto a picture of the whole scene that then takes the still one's place. `ease` says how far it is from rest (0) to moving
//! (1): at rest it looks like the still picture. src/splash/living.ts draws the same on the page. Owner: SHELL area.

use crate::{cover, read, smooth, times, Area, Layer, Pic, Unpack, TWO};
use serde::Deserialize;
use std::arch::x86_64::*;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A part of the painting that sways like cloth in water, for a picture that lives (src/splash/types.ts `Cloth`). `solid`: the ground; what is the same in the still picture is left out. `net`: how each of its `cols` by `rows` knots goes, `step` apart.
#[derive(Deserialize)]
pub struct SavedCloth { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub png: String, #[serde(default)] pub solid: bool, #[serde(default)] pub step: f32, #[serde(default)] pub periods: (f32, f32), #[serde(default)] pub crawl: f32, #[serde(default)] pub shine: f32, pub light: Option<String>, #[serde(default)] pub cols: usize, #[serde(default)] pub rows: usize, pub net: Option<String> }
/// Small marks on their way over a cloth (src/splash/types.ts `Stream`): `kinds` pictures side by side.
#[derive(Deserialize)]
pub struct SavedStream { pub way: Vec<(f32, f32, f32)>, pub n: u32, pub seconds: f32, pub a: f32, pub on: usize, #[serde(default)] pub turned: bool, pub kinds: i32, pub w: i32, pub h: i32, pub png: String }

/// Pixels that are looked at together, across and down: where none of them gets paint, all are passed over.
const BIT: i32 = 8;
const TALL: i32 = 4;
/// Lines that a thread takes at a time, whole bits of them.
const BAND: usize = 24;
/// One pixel, and one turn.
const ONE: i32 = 65536;

/// How a cloth lies at a knot at one moment, in 65536ths: how far off its place (x, y), how far its paint crawls (x, y), how much light is on
/// it, and where in its crawl it is, which goes round.
type Knot = [i32; 6];
const AT: usize = 5;
/// From one knot to the next.
fn toward(a: &Knot, b: &Knot, f: i32) -> Knot { std::array::from_fn(|i| if i == AT { a[i] + ((((b[i] - a[i]) as i16) as i64 * f as i64) >> 16) as i32 } else { a[i] + (((b[i] - a[i]) as i64 * f as i64) >> 16) as i32 }) }

/// How far a point is from the middle of its crawl, half a turn at the most. There the paint is where it lies; half a turn away it's as far off as it
/// crawls in half a turn, and there is nothing of it left. A second one is half a turn on, so there is always one or the other.
#[inline(always)]
fn half(at: i32) -> i32 { (at & 0xffff) - ONE / 2 }
/// How far off the paint is there.
#[inline(always)]
fn place(k: &Knot, q: i32) -> (i32, i32) { (k[0] + (k[2] >> 8) * (q >> 8), k[1] + (k[3] >> 8) * (q >> 8)) }

/// What is between four knots at one moment: how it lies at the left top one, and how that changes with each line down, each pixel to the right,
/// and what a line down changes in that.
struct Mesh { k: Knot, down: Knot, right: Knot, both: Knot }

/// The knots of a cloth as the page counts them (src/splash/draw.ts `netOf`): `cols` by `rows` of them, the first at the cloth's corner.
struct Net { cols: usize, rows: usize, knots: Vec<[i16; 13]>, periods: (f32, f32), crawl: f32, shine: f32, k: f32, xs: Vec<i32>, ys: Vec<i32>, crawls: bool }
/// A part of the painting at (x, y) of the scene. `light`: the colour of the light on it. `full`: which bits of it have paint in or next to them.
/// `bare`: the meshes of its net that no paint ever comes to.
struct Cloth { x: i32, y: i32, pic: Pic, solid: bool, light: u32, net: Option<Net>, full: Vec<bool>, bare: Vec<bool> }
/// A bit of a cloth that gets paint: in which column of the net, from where, how wide, and from which of the two crawls.
struct Bit { mesh: usize, x: i32, n: i32, one: bool, two: bool }
/// Marks on their way: `way` in even steps, with how far off it they may be.
struct Stream { way: Vec<(f32, f32, f32)>, n: u32, seconds: f32, a: f32, on: usize, turned: bool, kinds: i32, w: i32, pic: Pic }
/// One of them: its middle, which way it lies, how much of it shows, and where in the picture it is.
struct Mark { x: f32, y: f32, sin: f32, cos: f32, k: u32, from: i32, stream: usize }

/// All of it, over the picture that is there when it's at rest. `words`: what stands on top. `layers`: what turns and breathes there.
pub struct Living { still: Arc<Pic>, cloths: Vec<Cloth>, streams: Vec<Stream>, words: Vec<Cloth>, layers: Vec<Layer> }

/// The same number between 0 and 1 for the same two, here and on the page.
fn dice(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    ((h ^ h >> 15) >> 8) as f32 / 16_777_216.0
}
/// So much of one colour and the rest of the other, 256 in all.
#[inline(always)]
fn both(a: u32, ka: u32, b: u32, kb: u32) -> u32 {
    ((a & TWO) * ka + (b & TWO) * kb + 0x80_0080) >> 8 & TWO | ((a >> 8 & TWO) * ka + (b >> 8 & TWO) * kb + 0x80_0080) & !TWO
}

/// A pixel in the making: blue, green, red and how solid it is, each with room to be multiplied by up to 256, all in one step. (SSE2, which
/// every x86-64 processor has. Half the cost of doing it in plain numbers.)
#[derive(Clone, Copy)]
struct Px(__m128i);
// SAFETY, for all of these: they only count, but for `two`, which reads the eight bytes it has a slice of
impl Px {
    #[inline(always)]
    fn of(c: u32) -> Px { unsafe { Px(_mm_unpacklo_epi8(_mm_cvtsi32_si128(c as i32), _mm_setzero_si128())) } }
    /// Two pixels side by side.
    #[inline(always)]
    fn two(px: &[u8], i: usize) -> __m128i { let p = &px[i..i + 8]; unsafe { _mm_unpacklo_epi8(_mm_loadl_epi64(p.as_ptr().cast()), _mm_setzero_si128()) } }
    /// The colour between two that lie side by side.
    #[inline(always)]
    fn joined(two: __m128i, f: i32) -> Px {
        unsafe {
            let all = _mm_mullo_epi16(two, _mm_unpacklo_epi64(_mm_set1_epi16(256 - f as i16), _mm_set1_epi16(f as i16)));
            Px(_mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(all, _mm_unpackhi_epi64(all, all)), _mm_set1_epi16(128))))
        }
    }
    /// The colour of a picture at a point between four pixels, in 65536ths. It has to be inside.
    #[inline(always)]
    fn between(p: &Pic, u: i32, v: i32) -> Px {
        let (i, line, f) = (((v >> 16) as usize * p.w as usize + (u >> 16) as usize) * 4, p.w as usize * 4, (v >> 8 & 255) as i16);
        let (top, low) = (Px::two(&p.px, i), Px::two(&p.px, i + line));
        Px::joined(unsafe { _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(top, _mm_set1_epi16(256 - f)), _mm_mullo_epi16(low, _mm_set1_epi16(f)))) }, u >> 8 & 255)
    }
    /// Four pixels at once, each between two of a row that lie next to those of the one before, the first at `u`. Then so much `light` of a tone.
    #[inline(always)]
    fn four(row: &[u8], u: i32, du: i32, tone: Px, light: i32, out: &mut [u8]) {
        let i = (u >> 16) as usize * 4;
        let from = &row[i..i + 20];
        let f = |n: i32| ((u + n * du) >> 8 & 255) as i16;
        // SAFETY: sixteen bytes at the start and four on, of the twenty that are there, and the sixteen of `out`
        unsafe {
            let (a, b, zero) = (_mm_loadu_si128(from.as_ptr().cast()), _mm_loadu_si128(from[4..].as_ptr().cast()), _mm_setzero_si128());
            let (rest, more, half) = (_mm_set1_epi16(256 - light as i16), _mm_mullo_epi16(_mm_unpacklo_epi64(tone.0, tone.0), _mm_set1_epi16(light as i16)), _mm_set1_epi16(128));
            let pair = |a: __m128i, b: __m128i, f0: i16, f1: i16| {
                let f = _mm_unpacklo_epi64(_mm_set1_epi16(f0), _mm_set1_epi16(f1));
                let c = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(_mm_mullo_epi16(a, _mm_sub_epi16(_mm_set1_epi16(256), f)), _mm_mullo_epi16(b, f)), half));
                if light == 0 { return c; }
                _mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(_mm_mullo_epi16(c, rest), more), half))
            };
            let (l, r) = (pair(_mm_unpacklo_epi8(a, zero), _mm_unpacklo_epi8(b, zero), f(0), f(1)), pair(_mm_unpackhi_epi8(a, zero), _mm_unpackhi_epi8(b, zero), f(2), f(3)));
            _mm_storeu_si128(out[..16].as_mut_ptr().cast(), _mm_packus_epi16(l, r));
        }
    }
    /// `k` of this and `l` of another, 256 in all at the most.
    #[inline(always)]
    fn mix(self, k: i32, o: Px, l: i32) -> Px { unsafe { Px(_mm_srli_epi16::<8>(_mm_add_epi16(_mm_add_epi16(_mm_mullo_epi16(self.0, _mm_set1_epi16(k as i16)), _mm_mullo_epi16(o.0, _mm_set1_epi16(l as i16))), _mm_set1_epi16(128)))) } }
    #[inline(always)]
    fn less(self, k: i32) -> Px { unsafe { Px(_mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(self.0, _mm_set1_epi16(k as i16)), _mm_set1_epi16(128)))) } }
    /// How solid it is.
    #[inline(always)]
    fn solid(self) -> i32 { unsafe { _mm_extract_epi16::<3>(self.0) } }
    #[inline(always)]
    fn put(self, px: &mut [u8]) { unsafe { px.copy_from_slice(&_mm_cvtsi128_si32(_mm_packus_epi16(self.0, self.0)).to_le_bytes()); } }
    /// Over a pixel of the scene.
    #[inline(always)]
    fn over(self, px: &mut [u8]) {
        let a = self.solid();
        let under = Px::of(read(px)).less(256 - a - (a >> 7));
        unsafe { Px(_mm_add_epi16(self.0, under.0)) }.put(px);
    }
}

impl Net {
    fn read(c: &SavedCloth, w: i32, h: i32, k: f32) -> Option<Net> {
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD.decode(c.net.as_ref()?).ok()?;
        let (cols, rows) = (c.cols, c.rows);
        if cols < 2 || rows < 2 || cols > 4096 || rows > 4096 || raw.len() != cols * rows * 26 || !(c.step >= 1.0) { return None; }
        let knots: Vec<[i16; 13]> = raw.chunks_exact(26).map(|b| std::array::from_fn(|i| i16::from_le_bytes([b[2 * i], b[2 * i + 1]]))).collect();
        let line = |n: usize, most: i32| -> Vec<i32> { (0..n).map(|i| ((i as f32 * c.step * k).round() as i32).min(most)).collect() };
        let some = |v: f32| if v.abs() < 0.1 { 0.1 } else { v };
        Some(Net { cols, rows, crawls: knots.iter().any(|k| k[8] != 0 || k[9] != 0), knots, periods: (some(c.periods.0), some(c.periods.1)), crawl: some(c.crawl), shine: some(c.shine), k, xs: line(cols, w), ys: line(rows, h) })
    }

    /// The row of knots right under a line.
    fn row(&self, y: i32) -> usize { self.ys.partition_point(|e| *e <= y).clamp(1, self.rows - 1) }

    /// How every knot lies `t` seconds after the window came up.
    fn at(&self, t: f32, ease: f32) -> Vec<Knot> {
        let of = |period: f32| ((t / period).fract() * TAU).sin_cos();
        let ((s1, c1), (s2, c2)) = (of(self.periods.0), of(self.periods.1));
        let (one, crawl, shine) = (ease * self.k * ONE as f32 / 16.0, (t / self.crawl).fract() * ONE as f32, (t / self.shine).fract());
        self.knots.iter().map(|n| {
            let n: [f32; 13] = std::array::from_fn(|i| n[i] as f32);
            let bright = (0.5 - 0.5 * ((n[12] / ONE as f32 + shine) * TAU).cos()).powi(3);
            [
                ((n[0] * c1 + n[2] * s1 + n[4] * c2 + n[6] * s2) * one) as i32, ((n[1] * c1 + n[3] * s1 + n[5] * c2 + n[7] * s2) * one) as i32,
                (n[8] * one) as i32, (n[9] * one) as i32, (n[11] * bright * ease * 256.0) as i32, n[10] as i32 + crawl as i32,
            ]
        }).collect()
    }

    /// What is between them.
    fn meshes(&self, knots: &[Knot]) -> Vec<Mesh> {
        let less = |a: &Knot, b: &Knot, n: i32| -> Knot { std::array::from_fn(|i| if i == AT { (a[i] - b[i]) as i16 as i32 / n.max(1) } else { (a[i] - b[i]) / n.max(1) }) };
        (0..(self.rows - 1) * self.cols).map(|i| {
            let (r, c) = (i / self.cols, (i % self.cols).min(self.cols - 2));
            let (at, h, w) = (r * self.cols + c, self.ys[r + 1] - self.ys[r], self.xs[c + 1] - self.xs[c]);
            let (a, b, d, e) = (&knots[at], &knots[at + 1], &knots[at + self.cols], &knots[at + self.cols + 1]);
            let (right, low) = (less(b, a, w), less(e, d, w));
            Mesh { k: *a, down: less(d, a, h), both: std::array::from_fn(|i| (low[i] - right[i]) / h.max(1)), right }
        }).collect()
    }

    /// How far off its place it is at a point of the cloth, in pixels.
    fn off(&self, knots: &[Knot], x: f32, y: f32) -> (f32, f32) {
        let place = |v: f32, all: &[i32]| { let i = all.partition_point(|e| *e as f32 <= v).clamp(1, all.len() - 1); (i - 1, ((v - all[i - 1] as f32) / (all[i] - all[i - 1]).max(1) as f32).clamp(0.0, 1.0)) };
        let ((i, fx), (j, fy)) = (place(x, &self.xs), place(y, &self.ys));
        let (fx, fy, k) = ((fx * ONE as f32) as i32, (fy * ONE as f32) as i32, j * self.cols + i);
        let at = toward(&toward(&knots[k], &knots[k + 1], fx), &toward(&knots[k + self.cols], &knots[k + self.cols + 1], fx), fy);
        (at[0] as f32 / ONE as f32, at[1] as f32 / ONE as f32)
    }
}

impl Cloth {
    /// `still`: the still picture, which the ground has only the rest of.
    fn read(c: SavedCloth, k: f32, still: &Pic, unpack: Unpack) -> Option<Cloth> {
        let (x, y, w, h) = (times(c.x, k), times(c.y, k), times(c.w, k).max(2 * BIT), times(c.h, k).max(2 * BIT));
        let mut pic = unpack(&c.png)?.soft(w, h)?;
        if c.solid {
            if (x, y, w, h) != (0, 0, still.w, still.h) { return None; }
            for (px, s) in pic.px.chunks_exact_mut(4).zip(still.px.chunks_exact(4)) { let mut c = [s[0], s[1], s[2], 255]; cover(&mut c, read(px), 256); px.copy_from_slice(&c); px[3] = 255; }
        }
        let full = if c.solid { Vec::new() } else { Cloth::full(&pic) };
        let light = c.light.as_deref().and_then(|l| u32::from_str_radix(l.strip_prefix('#')?, 16).ok()).unwrap_or(0xff_ffff) | 0xff00_0000;
        let mut cloth = Cloth { x, y, net: Net::read(&c, w, h, k), pic, solid: c.solid, light, full, bare: Vec::new() };
        if let Some(net) = cloth.net.as_ref().filter(|_| !cloth.solid) {
            cloth.bare = (0..net.cols * net.rows).map(|i| {
                let (c, r) = (i % net.cols, i / net.cols);
                if c + 1 == net.cols || r + 1 == net.rows { return true; }
                // as far as any of its four knots ever goes
                let far = [i, i + 1, i + net.cols, i + net.cols + 1].iter().map(|k| { let n = net.knots[*k].map(|v| (v as f32).abs()); n[0].hypot(n[2]) + n[1].hypot(n[3]) + n[4].hypot(n[6]) + n[5].hypot(n[7]) + (n[8] + n[9]) / 2.0 }).fold(0.0, f32::max) * net.k / 16.0;
                let far = far.ceil() as i32 + 2;
                let (across, down) = ((net.xs[c] - far).max(0) / BIT..=(net.xs[c + 1] + far).min(w - 1) / BIT, (net.ys[r] - far).max(0) / TALL..=(net.ys[r + 1] + far).min(h - 1) / TALL);
                !down.into_iter().any(|y| across.clone().any(|x| cloth.full[(y * (w / BIT + 1) + x) as usize]))
            }).collect();
        }
        Some(cloth)
    }

    /// Words that stand on the painting.
    fn words((x, y, pic): (i32, i32, Pic)) -> Cloth { Cloth { x, y, full: Cloth::full(&pic), pic, solid: false, light: 0, net: None, bare: Vec::new() } }

    /// Which bits of a picture have paint, or are so near to some that it can come into a bit whose middle is in them.
    fn full(pic: &Pic) -> Vec<bool> {
        let cols = (pic.w / BIT + 1) as usize;
        let mut full = vec![false; cols * (pic.h / TALL + 1) as usize];
        for (i, px) in pic.px.chunks_exact(4).enumerate() {
            if px[3] == 0 { continue; }
            let (x, y) = (i as i32 % pic.w, i as i32 / pic.w);
            for row in (y - TALL).max(0) / TALL..=(y + TALL).min(pic.h - 1) / TALL { for col in (x - BIT / 2 - 1).max(0) / BIT..=(x + BIT / 2 + 1).min(pic.w - 1) / BIT { full[row as usize * cols + col as usize] = true; } }
        }
        full
    }

    /// Is there paint near a point of its picture (in 65536ths of a pixel)?
    #[inline(always)]
    fn some(&self, u: i32, v: i32) -> bool { self.full[((v >> 18) * (self.pic.w / BIT + 1) + (u >> 19)) as usize] }

    /// How it goes at a line in one column of its net: from where to where that is in the window, and the knot there and from pixel to pixel.
    #[inline(always)]
    fn mesh(&self, net: &Net, meshes: &[Mesh], row: usize, c: usize, y: i32, wide: i32) -> (i32, i32, Knot, Knot) {
        let (a, m, y) = (net.xs[c - 1], &meshes[(row - 1) * net.cols + c - 1], y - net.ys[row - 1]);
        let from = a.max(-self.x);
        let step: Knot = std::array::from_fn(|i| m.right[i] + m.both[i] * y);
        (from, net.xs[c].min(wide - self.x), std::array::from_fn(|i| m.k[i] + m.down[i] * y + step[i] * (from - a)), step)
    }

    /// Its pixels over those of the scene's lines `y0` to `y1`, `wide` to a line.
    fn draw(&self, out: &mut [u8], meshes: &[Mesh], (wide, y0, y1): (i32, i32, i32), bits: &mut Vec<Bit>) {
        let (top, end) = (self.y.max(y0) - self.y, (self.y + self.pic.h).min(y1) - self.y);
        let line = |y: i32| ((y + self.y - y0) * wide) as usize * 4..((y + self.y - y0 + 1) * wide) as usize * 4;
        let Some(net) = &self.net else { for y in top..end { self.still(&mut out[line(y)], y, wide); } return };
        if self.solid {
            for y in top..end { let row = net.row(y); for c in 1..net.cols {
                let (from, to, k, step) = self.mesh(net, meshes, row, c, y, wide);
                if from < to { self.ground(&mut out[line(y)][(from + self.x) as usize * 4..(to + self.x) as usize * 4], from, y, k, step); }
            } }
            return;
        }
        for first in (top..end).step_by(TALL as usize) {
            let after = (first + TALL).min(end);
            // where paint comes to, looked up once for these few lines
            bits.clear();
            let y = (first + after) / 2;
            let row = net.row(y);
            for c in 1..net.cols {
                if self.bare[(row - 1) * net.cols + c - 1] { continue; }
                let (from, to, k, step) = self.mesh(net, meshes, row, c, y, wide);
                for x in (from..to).step_by(BIT as usize) {
                    let n = (to - x).min(BIT);
                    let mid: Knot = std::array::from_fn(|i| k[i] + step[i] * (x + n / 2 - from));
                    let some = |q: i32| { let (u, v) = place(&mid, q); self.some(self.inside(x + n / 2, u, self.pic.w), self.inside(y, v, self.pic.h)) };
                    let (one, two) = if net.crawls { (some(half(mid[AT])), some(half(mid[AT] + ONE / 2))) } else { (some(0), false) };
                    if one || two { bits.push(Bit { mesh: c, x, n, one, two }); }
                }
            }
            for y in first..after {
                let (line, row) = (&mut out[line(y)], net.row(y));
                let (mut c, mut from, mut k, mut step) = (0, 0, [0; 6], [0; 6]);
                for b in bits.iter() {
                    if b.mesh != c { c = b.mesh; (from, _, k, step) = self.mesh(net, meshes, row, c, y, wide); }
                    let at = (b.x + self.x) as usize * 4;
                    self.bit(&mut line[at..at + b.n as usize * 4], b, y, std::array::from_fn(|i| k[i] + step[i] * (b.x - from)), &step, net.crawls);
                }
            }
        }
    }

    /// A line of it as it lies.
    fn still(&self, line: &mut [u8], y: i32, wide: i32) {
        if self.solid { line.copy_from_slice(&self.pic.px[(y * wide) as usize * 4..][..line.len()]); return; }
        let (from, to) = (0.max(-self.x), self.pic.w.min(wide - self.x));
        for x in (from..to).step_by(BIT as usize) {
            let n = (to - x).min(BIT);
            if !self.some((x + n / 2) << 16, y << 16) { continue; }
            let (at, i) = ((x + self.x) as usize * 4, (y * self.pic.w + x) as usize * 4);
            for (px, c) in line[at..at + n as usize * 4].chunks_exact_mut(4).zip(self.pic.px[i..i + n as usize * 4].chunks_exact(4)) { if c[3] > 0 { Px::of(read(c)).over(px); } }
        }
    }

    /// A place in the picture, `off` before `at`, held inside: `most` pixels wide or high.
    #[inline(always)]
    fn inside(&self, at: i32, off: i32, most: i32) -> i32 { ((at << 16) - off).clamp(0, ((most - 1) << 16) - 1) }

    /// The place in the picture that `n` pixels from x on are taken from, and how far on the next one is.
    #[inline(always)]
    fn run(&self, x: i32, y: i32, off: (i32, i32), end: (i32, i32), n: i32) -> (i32, i32, i32, i32) {
        let (u, v) = (self.inside(x, off.0, self.pic.w), self.inside(y, off.1, self.pic.h));
        let (ue, ve) = (self.inside(x + n, end.0, self.pic.w), self.inside(y, end.1, self.pic.h));
        // (most of them are a whole bit, and dividing by a number that's known is quick)
        if n == BIT { (u, v, (ue - u) / BIT, (ve - v) / BIT) } else { (u, v, (ue - u) / n, (ve - v) / n) }
    }

    /// A piece of the ground.
    fn ground(&self, line: &mut [u8], x: i32, y: i32, k: Knot, step: Knot) {
        let n = line.len() as i32 / 4;
        let end: Knot = std::array::from_fn(|i| k[i] + step[i] * n);
        let i = (y * self.pic.w + x) as usize * 4;
        if (k[0] | k[1] | k[4] | end[0] | end[1] | end[4]) == 0 { line.copy_from_slice(&self.pic.px[i..i + line.len()]); return; }
        let (mut u, mut v, du, dv) = self.run(x, y, (k[0], k[1]), (end[0], end[1]), n);
        let (mut light, more, flat) = (k[4], step[4], v & 0xffff == 0 && dv == 0);
        let (row, tone) = (&self.pic.px[((v >> 16) * self.pic.w) as usize * 4..][..self.pic.w as usize * 4], Px::of(self.light));
        let mut line = line;
        // most of it only goes sideways, and there four that lie side by side come from five that do
        while flat && line.len() >= 16 {
            let (four, rest) = line.split_at_mut(16);
            if (u + 3 * du) >> 16 == (u >> 16) + 3 { Px::four(row, u, du, tone, light >> 8, four); }
            else { for (i, px) in four.chunks_exact_mut(4).enumerate() { let u = u + i as i32 * du; Px::joined(Px::two(row, (u >> 16) as usize * 4), u >> 8 & 255).mix(256 - (light >> 8), tone, light >> 8).put(px); } }
            (u, light, line) = (u + 4 * du, light + 4 * more, rest);
        }
        for px in line.chunks_exact_mut(4) {
            Px::between(&self.pic, u, v).mix(256 - (light >> 8), tone, light >> 8).put(px);
            (u, v, light) = (u + du, v + dv, light + more);
        }
    }

    /// A bit of a line of a cloth with holes.
    #[inline(always)]
    fn bit(&self, line: &mut [u8], b: &Bit, y: i32, k: Knot, step: &Knot, crawls: bool) {
        let (tone, end): (Px, Knot) = (Px::of(self.light), std::array::from_fn(|i| k[i] + step[i] * b.n));
        let on = step[AT] * b.n;
        let part = |q: i32| self.run(b.x, y, place(&k, q), place(&end, q + on), b.n);
        let q = if crawls { half(k[AT]) } else { 0 };
        let (mut one, mut two) = (part(q), if b.two { part(half(k[AT] + ONE / 2)) } else { (0, 0, 0, 0) });
        let (mut w, dw) = if crawls { (ONE / 2 - q.abs(), -step[AT] * q.signum()) } else { (ONE / 2, 0) };
        let mut light = k[4];
        for px in line.chunks_exact_mut(4) {
            let share = (w >> 7).clamp(0, 256);
            let c = match (b.one, b.two) {
                (true, true) => Px::between(&self.pic, one.0, one.1).mix(share, Px::between(&self.pic, two.0, two.1), 256 - share),
                (true, false) => Px::between(&self.pic, one.0, one.1).less(share),
                _ => Px::between(&self.pic, two.0, two.1).less(256 - share),
            };
            let solid = c.solid();
            // (the light is only as strong as the paint is solid)
            if solid > 0 { if light > 255 { c.mix(256 - (light >> 8), tone.less(solid + (solid >> 7)), light >> 8) } else { c }.over(px); }
            one = (one.0 + one.2, one.1 + one.3, one.2, one.3);
            two = (two.0 + two.2, two.1 + two.3, two.2, two.3);
            (w, light) = (w + dw, light + step[4]);
        }
    }
}

impl Stream {
    fn read(s: SavedStream, k: f32, unpack: Unpack) -> Option<Stream> {
        let (w, h) = (times(s.w, k).max(4), times(s.h, k).max(4));
        if s.way.len() < 2 || s.kinds < 1 || s.kinds > 64 || s.n > 2000 || !(s.seconds > 0.1) { return None; }
        Some(Stream { way: s.way.iter().map(|p| (p.0 * k, p.1 * k, p.2 * k)).collect(), n: s.n, seconds: s.seconds, a: s.a, on: s.on, turned: s.turned, kinds: s.kinds, w, pic: unpack(&s.png)?.soft(w * s.kinds, h)? })
    }

    /// Where its marks are. Each has its own pace, and each time it sets out another place beside the way.
    fn marks(&self, stream: usize, t: f32, ease: f32, off: impl Fn(f32, f32) -> (f32, f32)) -> impl Iterator<Item = Mark> + '_ {
        let all: Vec<Mark> = (0..self.n).filter_map(|i| {
            let own = i * 7 + stream as u32 * 7919;
            let p = t / self.seconds * (0.75 + 0.5 * dice(own, 1)) + dice(own, 2);
            let (lap, p) = (p.floor() as u32 * 5, p.fract());
            let k = self.a * ease * (0.45 + 0.55 * dice(own, lap + 3)) * smooth(p / 0.14) * smooth((1.0 - p) / 0.18);
            if k < 0.01 { return None; }
            let at = p * (self.way.len() - 1) as f32;
            let (i, f) = ((at as usize).min(self.way.len() - 2), at.fract());
            let (a, b) = (self.way[i], self.way[i + 1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy).max(0.001);
            let (cos, sin) = (dx / long, dy / long);
            let aside = (2.0 * dice(own, lap + 4) - 1.0) * (a.2 + (b.2 - a.2) * f);
            let (x, y) = (a.0 + dx * f - sin * aside, a.1 + dy * f + cos * aside);
            let (ox, oy) = off(x, y);
            let (sin, cos) = if self.turned { (sin, cos) } else { (0.0, 1.0) };
            Some(Mark { x: x + ox, y: y + oy, sin, cos, k: (k * 256.0) as u32, from: (dice(own, lap + 5) * self.kinds as f32) as i32 * self.w, stream })
        }).collect();
        all.into_iter()
    }
}

/// A piece of a picture, `w` wide from `from` on, turned round its middle at (x, y).
fn stamp(out: &mut [u8], pic: &Pic, m: &Mark, w: i32, (wide, y0, y1): (i32, i32, i32)) {
    let (hw, hh) = (w as f32 / 2.0 - 1.0, pic.h as f32 / 2.0 - 1.0);
    let tall = (hw * m.sin).abs() + (hh * m.cos).abs();
    let one = |v: f32| (v * ONE as f32) as i32;
    for y in ((m.y - tall) as i32).max(y0)..((m.y + tall) as i32 + 1).min(y1) {
        let dy = y as f32 + 0.5 - m.y;
        // where the line is inside it: between its short sides and between its long ones
        let (mut l, mut r) = (-1e9f32, 1e9f32);
        for (by, mid, half) in [(m.cos, -m.sin * dy, hw), (-m.sin, -m.cos * dy, hh)] {
            if by.abs() < 1e-4 { if mid.abs() > half { r = l; } continue; }
            let (a, b) = ((mid - half) / by, (mid + half) / by);
            (l, r) = (l.max(a.min(b)), r.min(a.max(b)));
        }
        let (l, r) = (((m.x + l - 0.5).ceil().max(0.0)) as i32, ((m.x + r - 0.5).floor().min(wide as f32 - 1.0)) as i32 + 1);
        if l >= r { continue; }
        let dx = l as f32 + 0.5 - m.x;
        let (mut u, mut v) = (one(m.cos * dx + m.sin * dy + w as f32 / 2.0 - 0.5) + (m.from << 16), one(m.cos * dy - m.sin * dx + pic.h as f32 / 2.0 - 0.5));
        let (du, dv, at) = (one(m.cos), one(-m.sin), ((y - y0) * wide) as usize);
        for px in out[(at + l as usize) * 4..(at + r as usize) * 4].chunks_exact_mut(4) {
            let c = pic.between(u, v);
            if c >> 24 > 0 { cover(px, c, m.k); }
            (u, v) = (u + du, v + dv);
        }
    }
}

impl Living {
    /// `still`: the picture it starts from. `words` (with where they are) and `layers`: what lies on it and goes along.
    pub fn read(cloths: Vec<SavedCloth>, streams: Vec<SavedStream>, k: f32, still: Arc<Pic>, words: Vec<(i32, i32, Pic)>, layers: Vec<Layer>, unpack: Unpack) -> Option<Living> {
        // the heavy ones are unpacked side by side
        let (n, pic) = (cloths.len(), &*still);
        let cloths: Vec<Cloth> = std::thread::scope(|s| { let all: Vec<_> = cloths.into_iter().map(|c| s.spawn(move || Cloth::read(c, k, pic, unpack))).collect(); all.into_iter().filter_map(|t| t.join().ok().flatten()).collect() });
        if n == 0 || cloths.len() != n || !cloths[0].solid { return None; }
        Some(Living { streams: streams.into_iter().filter_map(|s| Stream::read(s, k, unpack)).filter(|s| s.on < n).collect(), words: words.into_iter().map(Cloth::words).collect(), cloths, layers, still })
    }

    /// The scene on `out`, `age` after the window came up and `since` after it began to live, by so many threads. `shown`: how much is left
    /// of all that isn't in the still picture (256 all).
    pub fn draw(&self, out: &mut [u8], (age, since): (Duration, Duration), ease: f32, shown: u32, threads: usize) {
        let (t, w) = (since.as_secs_f32(), self.still.w);
        let knots: Vec<Vec<Knot>> = self.cloths.iter().map(|c| c.net.as_ref().map_or(Vec::new(), |n| n.at(t, ease))).collect();
        let off = |on: usize, x: f32, y: f32| self.cloths[on].net.as_ref().map_or((0.0, 0.0), |n| n.off(&knots[on], x - self.cloths[on].x as f32, y - self.cloths[on].y as f32));
        let marks: Vec<Mark> = self.streams.iter().enumerate().flat_map(|(i, s)| s.marks(i, t, ease, |x, y| off(s.on, x, y))).collect();
        // those of the painting begin at rest with it, the others have been there before
        let layers: Vec<_> = self.layers.iter().map(|l| match l.on.filter(|on| *on < self.cloths.len()) { Some(on) => (l, since, if l.breath == 0.0 { 1.0 } else { ease }, off(on, l.mid.0, l.mid.1)), None => (l, age, 1.0, (0.0, 0.0)) }).collect();
        let meshes: Vec<Vec<Mesh>> = self.cloths.iter().zip(&knots).map(|(c, k)| c.net.as_ref().map_or(Vec::new(), |n| n.meshes(k))).collect();
        let bands = Mutex::new(out.chunks_mut(w as usize * 4 * BAND).enumerate());
        let work = || { let mut bits = Vec::new(); loop {
            let Some((i, px)) = bands.lock().unwrap_or_else(|e| e.into_inner()).next() else { break };
            let lines = (w, (i * BAND) as i32, (i * BAND) as i32 + px.len() as i32 / 4 / w);
            for (i, c) in self.cloths.iter().enumerate() {
                c.draw(px, &meshes[i], lines, &mut bits);
                for m in marks.iter().filter(|m| self.streams[m.stream].on == i) { let s = &self.streams[m.stream]; stamp(px, &s.pic, m, s.w, lines); }
            }
            let area: Area = (0, lines.1, w, lines.2);
            for (l, age, k, off) in &layers { l.draw(px, *age, *k, *off, area); }
            for c in &self.words { c.draw(px, &[], lines, &mut bits); }
            if shown < 256 { for (d, s) in px.chunks_exact_mut(4).zip(self.still.px[i * BAND * w as usize * 4..].chunks_exact(4)) { d.copy_from_slice(&both(read(d), shown, read(s), 256 - shown).to_le_bytes()); } }
        } };
        std::thread::scope(|s| { for _ in 1..threads { s.spawn(work); } work(); });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_page_throws_the_same_dice() {
        // src/splash/living.test.ts has the same numbers
        assert_eq!([(0, 1), (7, 2), (7919, 3), (55440, 18)].map(|(a, b)| (super::dice(a, b) * 16_777_216.0) as u32), [4_608_125, 2_634_080, 16_381_542, 4_301_878]);
    }
}
