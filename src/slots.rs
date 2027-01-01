//! Reads the stash tabs that have a fixed place for every item, from a picture of the game. What an item is follows from
//! where it is, so its icon is never looked at. Only the number in the corner is read.
//!
//! The layouts, templates and method come from other open tools, see data/stash/NOTICE.md. All sizes are for a game window
//! 1440 pixels high. The game draws everything in proportion to that height.
use base64::Engine;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const HIGH: usize = 1440;
/// The stash is in this much of the left.
const PANEL: usize = 900;
/// How far in from its edge a slot's frame reaches.
const RING: usize = 12;
/// How alike a frame has to be.
const ALIKE: f64 = 0.75;
/// The share of a tab's slots that have to be in sight.
const ENOUGH: f64 = 0.8;
/// How much larger the largest text setting makes the numbers.
const LARGEST: f64 = 1.3;

/// A picture from Windows: blue, green, red and nothing.
pub struct Picture<'a> { pub w: usize, pub h: usize, pub px: &'a [u8] }

impl Picture<'_> {
    fn at(&self, x: usize, y: usize) -> [u8; 3] { let i = (y * self.w + x) * 4; [self.px[i], self.px[i + 1], self.px[i + 2]] }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Count {
    Is(u64),
    /// Read, but only one of two ways of reading it worked.
    Maybe(u64),
    /// A number is there that can't be read.
    Unreadable,
    /// Something is in front of the slot.
    Covered,
}

#[derive(Debug)]
pub struct Slot {
    /// None where the tab takes anything.
    pub name: Option<&'static str>,
    pub count: Count,
    /// Left, top and size in the picture.
    pub at: [usize; 3],
    #[cfg_attr(not(test), allow(dead_code))]
    pub key: String,
}

#[derive(Debug)]
pub struct Read { pub tab: &'static str, pub slots: Vec<Slot> }

impl Read {
    /// The part of the picture with everything in the slots that take anything: left, top, width and height.
    pub fn free(&self) -> Option<[usize; 4]> {
        let mut b: Option<[usize; 4]> = None;
        for s in self.slots.iter().filter(|s| s.name.is_none() && !matches!(s.count, Count::Is(0) | Count::Covered)) {
            let [x, y, n] = s.at;
            let o = b.unwrap_or([x, y, x + n, y + n]);
            b = Some([o[0].min(x), o[1].min(y), o[2].max(x + n), o[3].max(y + n)]);
        }
        b.map(|[x, y, r, d]| [x, y, r - x, d - y])
    }
}

#[derive(Deserialize)]
struct Layout { name: String, signature: Vec<[i32; 2]>, slots: HashMap<String, String>, origin: [i32; 2], sizes: Vec<usize> }

struct Frame { size: usize, /// Each pixel of the frame: across, down, brightness, and whether it's in the corner some tabs put a badge on
    ring: Vec<(usize, usize, f64, bool)>, /// All of them squared, and those outside that corner
    sums: [f64; 2] }

struct Glyph { is: char, w: usize, px: Vec<f64> }
/// The numbers as they look at one text setting, in a window lower than 1440.
#[derive(Clone, Copy)]
struct Small<'a> { glyphs: &'a [Glyph], high: usize, start: [i32; 2], base: [i32; 2] }
struct Set { glyphs: Vec<(char, usize, Vec<u8>)>, high: usize, start: [i32; 2], base: [i32; 2] }

struct Known { layouts: Vec<Layout>, frames: Vec<Frame>, digits: Vec<(char, Vec<u8>)>, small: (f64, Vec<Set>) }

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        #[derive(Deserialize)]
        struct F { width: usize, height: usize, margin: usize, data: String }
        #[derive(Deserialize)]
        struct G { w: usize, data: String }
        #[derive(Deserialize)]
        struct S { height: usize, #[serde(rename = "startX")] start: [i32; 2], baseline: [i32; 2], glyphs: HashMap<String, G> }
        #[derive(Deserialize)]
        struct Ss { scale: f64, sets: HashMap<String, S> }
        const OK: &str = "checked by the tests";
        let raw = |t: &str| base64::engine::general_purpose::STANDARD.decode(t).expect(OK);
        let frames: Vec<F> = serde_json::from_str(include_str!("../data/stash/frames.json")).expect(OK);
        let digits: HashMap<String, String> = serde_json::from_str(include_str!("../data/stash/digits.json")).expect(OK);
        let small: Ss = serde_json::from_str(include_str!("../data/stash/digits-1080.json")).expect(OK);
        let is = |t: &str| t.chars().next().expect(OK);
        Known {
            layouts: serde_json::from_str(include_str!("../data/stash/layouts.json")).expect(OK),
            frames: frames.iter().map(|f| {
                let (px, corner) = (raw(&f.data), |n: usize| (n as f64 * 0.4).round() as usize);
                let mut ring = vec![];
                for y in f.margin..f.height - f.margin { for x in f.margin..f.width - f.margin {
                    if x >= RING && x < f.width - RING && y >= RING && y < f.height - RING { continue; }
                    ring.push((x, y, px[y * f.width + x] as f64, x < corner(f.width) && y < corner(f.height)));
                } }
                let sum = |all: bool| ring.iter().filter(|r| all || !r.3).map(|r| r.2 * r.2).sum();
                Frame { size: f.height, sums: [sum(true), sum(false)], ring }
            }).collect(),
            digits: digits.iter().map(|(d, t)| (is(d), raw(t))).collect(),
            small: (small.scale, small.sets.into_values().map(|s| Set { glyphs: s.glyphs.iter().map(|(g, t)| (is(g), t.w, raw(&t.data))).collect(), high: s.height, start: s.start, base: s.baseline }).collect()),
        }
    })
}

/// Shades of grey.
struct Grey { w: usize, h: usize, px: Vec<u8> }

/// The stash's part of the picture, as large as it would be in a window 1440 high.
fn grey(p: &Picture, scale: f64) -> Grey {
    let w = ((PANEL as f64 * scale).round() as usize).min(p.w);
    let mut px = Vec::with_capacity(w * p.h);
    for y in 0..p.h { for x in 0..w { let [b, g, r] = p.at(x, y).map(f64::from); px.push((0.114 * b + 0.587 * g + 0.299 * r).round() as u8); } }
    if p.h == HIGH { return Grey { w, h: p.h, px }; }
    let to = (w as f64 / scale).round() as usize;
    Grey { w: to, h: HIGH, px: resized(&px, w, p.h, to, HIGH, scale > 1.0) }
}

/// Which pixels of a line make up each new one, and by how much.
fn shares(from: usize, to: usize, area: bool, both: bool) -> Vec<Vec<(usize, f64)>> {
    let step = from as f64 / to as f64;
    (0..to).map(|i| {
        if both {
            let (a, b) = (i as f64 * step, ((i + 1) as f64 * step).min(from as f64));
            return (a as usize..(b.ceil() as usize).min(from)).map(|j| (j, ((j + 1) as f64).min(b) - (j as f64).max(a))).filter(|s| s.1 > 1e-9).map(|(j, s)| (j, s / (b - a))).collect();
        }
        let (at, part) = if area {
            let at = (i as f64 * step).floor();
            let part = (i + 1) as f64 - (at + 1.0) / step;
            (at, if part <= 0.0 { 0.0 } else { part - part.floor() })
        } else { let c = (i as f64 + 0.5) * step - 0.5; (c.floor(), c - c.floor()) };
        let inside = |j: f64| j.clamp(0.0, (from - 1) as f64) as usize;
        vec![(inside(at), 1.0 - part), (inside(at + 1.0), part)]
    }).collect()
}

/// `area` is for making things smaller, and for what the digit templates were made with.
fn resized(px: &[u8], w: usize, h: usize, to_w: usize, to_h: usize, area: bool) -> Vec<u8> {
    let both = area && w >= to_w && h >= to_h;
    let (xs, ys) = (shares(w, to_w, area, both), shares(h, to_h, area, both));
    let rows: Vec<f32> = (0..h).flat_map(|y| { let row = &px[y * w..(y + 1) * w]; xs.iter().map(move |s| s.iter().map(|(x, k)| row[*x] as f64 * k).sum::<f64>() as f32) }).collect();
    let mut out = Vec::with_capacity(to_w * to_h);
    for s in &ys { for x in 0..to_w { out.push(s.iter().map(|(y, k)| rows[y * to_w + x] as f64 * k).sum::<f64>().round().clamp(0.0, 255.0) as u8); } }
    out
}

/// How much a place looks like a slot's frame, as the best within `slack` pixels.
fn framed(g: &Grey, f: &Frame, x: i32, y: i32, slack: i32) -> f64 {
    if x < slack || y < slack || (x + slack) as usize + f.size > g.w || (y + slack) as usize + f.size > g.h { return 0.0; }
    let mut best: f64 = 0.0;
    for y in y - slack..=y + slack { for x in x - slack..=x + slack {
        let from = y as usize * g.w + x as usize;
        let (mut both, mut own, mut both_c, mut own_c) = (0.0, 0.0, 0.0, 0.0);
        for (dx, dy, t, corner) in &f.ring {
            let v = g.px[from + dy * g.w + dx] as f64;
            both += v * t;
            own += v * v;
            if *corner { both_c += v * t; own_c += v * v; }
        }
        if own > 0.0 { best = best.max(both / (own * f.sums[0]).sqrt()); }
        if own - own_c > 0.0 { best = best.max((both - both_c) / ((own - own_c) * f.sums[1]).sqrt()); }
    } }
    best
}

/// Without any light and dark there is no frame, though it would be like one on average.
fn plain(g: &Grey, f: &Frame, x: i32, y: i32) -> bool {
    let (x, y) = (x as usize, y as usize);
    if x + f.size > g.w || y + f.size > g.h { return true; }
    let (lo, hi) = f.ring.iter().map(|(dx, dy, ..)| g.px[(y + dy) * g.w + x + dx]).fold((255, 0), |(a, b), v| (a.min(v), b.max(v)));
    hi - lo < 20
}

/// A slot is nearly black just inside its frame, unlike pictures on the panel that look like one.
fn dark_inside(g: &Grey, x: i32, y: i32) -> bool {
    let (x0, y0) = (x as usize + RING, y as usize + RING);
    let (x1, y1) = ((x as usize + 73).min(g.w), (y as usize + 73).min(g.h));
    if x1 < x0 + 20 || y1 < y0 + 20 { return false; }
    let mut all = vec![];
    for y in y0..y1 {
        let row = &g.px[y * g.w + x0..y * g.w + x1];
        if y < y0 + 5 || y >= y1 - 5 { all.extend_from_slice(row); }
        all.extend_from_slice(&row[..5]);
        all.extend_from_slice(&row[row.len() - 5..]);
    }
    all.sort_unstable();
    all[(all.len() - 1) / 4] <= 20
}

/// The tab that is open and which of its slots are in sight, if everything on it is this far from where it usually is.
fn open_tab(g: &Grey, [right, down]: [i32; 2]) -> Option<(&'static Layout, Vec<bool>)> {
    let k = known();
    let mut best: Option<(&Layout, Vec<bool>, usize)> = None;
    for l in &k.layouts {
        let seen = |i: usize| {
            let (x, y) = (l.signature[i][0] + l.origin[0] + right, l.signature[i][1] + l.origin[1] + down);
            x > 0 && y > 0 && dark_inside(g, x, y) && k.frames.iter().find(|f| f.size == l.sizes[i]).is_some_and(|f| !plain(g, f, x, y) && framed(g, f, x, y, 1) >= ALIKE)
        };
        let n = l.signature.len();
        // A few of them first, which rules out nearly every other tab
        let mut some = 0;
        for i in 0..8 { some += seen(i * n / 8) as usize; if some + 7 - i < 4 { break; } }
        if some < 4 { continue; }
        let all: Vec<bool> = (0..n).map(seen).collect();
        let hits = all.iter().filter(|s| **s).count();
        // The slots of a small tab can all lie on slots of a larger one
        if hits as f64 >= ENOUGH * n as f64 && best.as_ref().is_none_or(|b| hits > b.2) { best = Some((l, all, hits)); }
    }
    best.map(|(l, s, _)| (l, s))
}

/// Everything in the tab that is open, or None if it isn't one with fixed places.
pub fn read(p: &Picture) -> Option<Read> {
    if p.h < 600 || p.w * p.h * 4 > p.px.len() { return None; }
    let scale = p.h as f64 / HIGH as f64;
    let g = grey(p, scale);
    // With a second row of tab names the stash is lower, and a window can have a border. The nearest place wins
    let mut places: Vec<[i32; 2]> = (-10..=30).flat_map(|y| (-4..=4).map(move |x| [x * 3, y * 3])).collect();
    places.sort_by_key(|[x, y]| x.abs() + y.abs());
    let ([mut right, mut down], (l, mut seen)) = places.into_iter().find_map(|at| Some((at, open_tab(&g, at)?)))?;
    // The first place that will do can be a few pixels off
    if [right, down] != [0, 0] {
        let fit = |at: [i32; 2]| l.signature.iter().zip(&l.sizes).filter_map(|(s, size)| Some(framed(&g, known().frames.iter().find(|f| f.size == *size)?, s[0] + l.origin[0] + at[0], s[1] + l.origin[1] + at[1], 0))).sum::<f64>();
        let near = (-5..=5).flat_map(|y| (-5..=5).map(move |x| [right + x, down + y]));
        let best = near.map(|at| (fit(at), at)).max_by(|a, b| a.0.total_cmp(&b.0))?.1;
        if let Some((l2, s)) = open_tab(&g, best) && l2.name == l.name { ([right, down], seen) = (best, s); }
    }
    let small = Sizes::new(scale);
    let px = |v: f64| (v * scale).round() as usize;
    let place = |i: usize| ((l.signature[i][0] + l.origin[0] + right) as f64, (l.signature[i][1] + l.origin[1] + down) as f64);
    // In a small window thin numbers have to be found to the pixel, which the frames alone don't settle
    let mut nudge = [0, 0];
    if [right, down] != [0, 0] && scale < 1.0 {
        let some: Vec<usize> = (0..seen.len()).filter(|i| seen[*i] && { let (x, y) = place(*i); filled(p, px(x), px(y), px(l.sizes[*i] as f64)) }).take(8).collect();
        let sure = |n: [i32; 2]| some.iter().map(|i| { let (x, y) = place(*i); small.first(p, px(x + 8.0) as i32 + n[0], px(y + 8.0) as i32 + n[1]) }).sum::<f64>();
        nudge = (-2..=2).flat_map(|y| (-2..=2).map(move |x| [x, y])).map(|n| (sure(n), n)).max_by(|a, b| a.0.total_cmp(&b.0))?.1;
    }
    let mut size = None;
    let even = OnceLock::new();
    let has = |c: Count| matches!(c, Count::Is(1..));
    let slots = l.signature.iter().enumerate().map(|(i, [rx, ry])| {
        let key = format!("{rx},{ry}");
        let (x, y) = place(i);
        let count = if !seen[i] { Count::Covered } else if !filled(p, px(x), px(y), px(l.sizes[i] as f64)) { Count::Is(0) } else {
            let own = number(p, px(x + 8.0).saturating_add_signed(nudge[0] as isize), px(y + 8.0).saturating_add_signed(nudge[1] as isize), scale, &small, &mut size);
            // A second try, or a check, with the picture at the size the digits are known in
            let again = |n: Count| if scale == 1.0 { n } else {
                let px = even.get_or_init(|| at_1440(p, scale));
                number(&Picture { w: px.0, h: HIGH, px: &px.1 }, x as usize + 8, y as usize + 8, 1.0, &small, &mut None)
            };
            match (own, if scale > 1.0 || !has(own) { again(own) } else { own }) {
                (a, b) if has(a) && has(b) => if a == b { a } else { Count::Unreadable },
                (Count::Is(n), _) if (0.7..1.0).contains(&scale) && n > 0 => Count::Is(n),
                (a, b) => if let (Count::Is(n @ 1..), _) | (_, Count::Is(n @ 1..)) = (a, b) { Count::Maybe(n) } else { Count::Unreadable },
            }
        };
        Slot { name: l.slots.get(&key).map(String::as_str), count, at: [px(x), px(y), px(l.sizes[i] as f64)], key }
    }).collect();
    Some(Read { tab: title(&l.name), slots })
}

/// The game paints dark blue behind every item, and leaves a slot with none grey.
fn filled(p: &Picture, x: usize, y: usize, size: usize) -> bool {
    let (from, to) = (size * 14 / 100, size * 86 / 100);
    let band = ((to - from) / 10).max(3);
    let (mut blue, mut all) = (0, 0);
    for dy in from..to { for dx in from..to {
        // The left, the right and the bottom, where pictures seldom reach and the number never does
        if dx >= from + band && dx < to - band && dy < to - band || x + dx >= p.w || y + dy >= p.h { continue; }
        let [b, g, r] = p.at(x + dx, y + dy);
        all += 1;
        blue += (r.max(g) <= 30 && b >= r.max(g) + 7) as usize;
    } }
    blue * 4 >= all && all > 0
}

/// The stash's part of the picture in colour, as it would be in a window 1440 high.
fn at_1440(p: &Picture, scale: f64) -> (usize, Vec<u8>) {
    let w = ((PANEL as f64 * scale).round() as usize).min(p.w);
    let to = (w as f64 / scale).round() as usize;
    let mut out = vec![0; to * HIGH * 4];
    for c in 0..3 {
        let one: Vec<u8> = (0..p.h).flat_map(|y| (0..w).map(move |x| (y * p.w + x) * 4 + c)).map(|i| p.px[i]).collect();
        for (i, v) in resized(&one, w, p.h, to, HIGH, scale > 1.0).into_iter().enumerate() { out[i * 4 + c] = v; }
    }
    (to, out)
}

fn title(name: &str) -> &'static str {
    match name {
        "abyss" => "Abyss", "breach" => "Breach", "currency" => "Currency", "delirium" => "Delirium", "essence" => "Essence", "expedition" => "Expedition",
        "fragments" => "Fragments", "ritual" => "Ritual", "socketables_augments" => "Ancient Augments", "socketables_idols" => "Idols",
        "socketables_kalguuran" => "Kalguuran Runes", "socketables_runes" => "Runes", "socketables_soulcores" => "Soul Cores", _ => "Stash tab",
    }
}

fn number(p: &Picture, x: usize, y: usize, scale: f64, small: &Sizes, size: &mut Option<usize>) -> Count {
    let (w, h) = ((64.0 * scale).round() as usize, (34.0 * LARGEST * scale).round() as usize);
    let text = if scale < 1.0 { small.number(p, x, y, w, h, scale, size) } else {
        cut(p, x, y, w, h, scale).1.iter().map(|g| match g {
            Cut::Point => Some('.'),
            Cut::Digit(px) => known().digits.iter().map(|(d, t)| (alike(px, t), *d)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|m| m.0 >= 0.5).map(|m| m.1),
        }).collect()
    };
    match text { Some(t) => value(&t), None => Count::Unreadable }
}

/// "340", or "21.6K" for what the game no longer writes out.
fn value(t: &str) -> Count {
    if t.is_empty() { return Count::Is(0); }
    if t.starts_with('0') { return Count::Unreadable; }
    if let Some(k) = t.strip_suffix('K') {
        let (whole, part) = k.split_once('.').unwrap_or((k, "0"));
        return match (whole.parse::<u64>(), part.parse::<u64>()) { (Ok(a), Ok(b)) if part.len() == 1 => Count::Is(a * 1000 + b * 100), _ => Count::Unreadable };
    }
    t.parse().map_or(Count::Unreadable, Count::Is)
}

/// From -1 to 1.
fn alike<A: Copy + Into<f64>, B: Copy + Into<f64>>(a: &[A], b: &[B]) -> f64 {
    let n = a.len().min(b.len()) as f64;
    let (ma, mb) = (a.iter().map(|v| (*v).into()).sum::<f64>() / n, b.iter().map(|v| (*v).into()).sum::<f64>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) { let (x, y) = ((*x).into() - ma, (*y).into() - mb); ab += x * y; aa += x * x; bb += y * y; }
    if aa > 0.0 && bb > 0.0 { ab / (aa * bb).sqrt() } else { 0.0 }
}

/// A white blob.
#[derive(Clone, Copy)]
struct Blob { id: u32, x: i32, y: i32, w: i32, h: i32, area: i32, /// How much of its edge is dark, as it is around digits
    edge: f64 }

enum Cut { Digit(Vec<u8>), Point }

/// Cuts the digits out of a corner of a slot, left to right. Also gives every white blob that could be one.
fn cut(p: &Picture, rx: usize, ry: usize, w: usize, h: usize, scale: f64) -> (Vec<Blob>, Vec<Cut>) {
    const EDGE: f64 = 0.35;
    let (w, h) = (w.min(p.w.saturating_sub(rx)), h.min(p.h.saturating_sub(ry)));
    if w == 0 || h == 0 { return (vec![], vec![]); }
    let white: Vec<bool> = (0..w * h).map(|i| p.at(rx + i % w, ry + i / w).iter().all(|c| *c > 190)).collect();
    let (all, of) = blobs(&white, w, h);
    let big = scale * LARGEST;
    let edge = |b: &Blob| {
        let (mut dark, mut total) = (0, 0);
        for y in (b.y - 1).max(0)..=(b.y + b.h).min(h as i32 - 1) { for x in (b.x - 1).max(0)..=(b.x + b.w).min(w as i32 - 1) {
            if of[y as usize * w + x as usize] != 0 { continue; }
            let near = |dx: i32, dy: i32| { let (x, y) = (x + dx, y + dy); x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && of[y as usize * w + x as usize] == b.id };
            if !(-1..=1).any(|dy| (-1..=1).any(|dx| near(dx, dy))) { continue; }
            total += 1;
            dark += (p.at(rx + x as usize, ry + y as usize).iter().max() < Some(&110)) as i32;
        } }
        if total > 0 { dark as f64 / total as f64 } else { 0.0 }
    };
    let f = |v: i32| v as f64;
    let mut boxes: Vec<Blob> = all.iter().filter(|b| f(b.h) >= 12.0 * scale && f(b.h) <= 32.0 * big && f(b.area) >= 20.0 * scale * scale).map(|b| Blob { edge: edge(b), ..*b }).collect();
    boxes.sort_by_key(|b| (b.x, b.y));
    let digit = |b: &Blob| f(b.w) <= 12.0 * big && f(b.h) <= 20.0 * big && f(b.area) >= 0.2 * f(b.w * b.h);
    // The highest one at the left sets the line. The first digit is the leftmost on that line, because pictures below can
    // reach further left
    let near: Vec<&Blob> = boxes.iter().filter(|b| f(b.x) <= 22.0 * big && b.edge >= EDGE && digit(b)).collect();
    let Some(top) = near.iter().map(|b| b.y).min() else { return (boxes, vec![]) };
    let Some(start) = near.iter().find(|b| f(b.y) <= f(top) + 3.0 * big).map(|b| **b) else { return (boxes, vec![]) };
    // Something in front of it on the line may hide another digit
    if boxes.iter().any(|b| b.x < start.x && f(b.y) <= f(start.y) + 3.0 * big && b.y + b.h > start.y && b.edge >= EDGE && !digit(b)) { return (boxes, vec![Cut::Digit(vec![0; 14 * 22])]); }
    let (mut run, mut point) = (vec![start], None);
    for b in &boxes {
        if b.id == start.id || b.x < start.x || b.y >= start.y + start.h || b.y + b.h <= start.y || !digit(b) { continue; }
        if b.edge < EDGE || f((b.y - start.y).abs()) > 3.0 * big || f((b.h - start.h).abs()) > 3.0 * big { break; }
        let last = run[run.len() - 1];
        let end = last.x + last.w;
        let close = f(b.x) <= f(end) + 6.0 * big;
        // The point of "21.6K", which has to stand clear of both digits if they are as close as digits are
        let clear = if close { 1 } else { -1 };
        let dot = point.is_none() && all.iter().any(|d| f(d.w) <= 5.0 * big && f(d.h) <= 5.0 * big && f(d.area) >= 3.0 * scale * scale
            && d.x >= end + clear && f(d.x) <= f(end) + 6.0 * big && d.x + d.w <= b.x - clear && f(b.x) <= f(d.x + d.w) + 6.0 * big
            && f((d.y + d.h - start.y - start.h).abs()) <= 2.0 * big && edge(d) >= EDGE);
        if dot { point = Some(run.len()); } else if !close { break; }
        run.push(*b);
    }
    let mut out: Vec<Cut> = run.iter().map(|b| {
        let px: Vec<u8> = (0..b.h).flat_map(|y| (0..b.w).map(move |x| (x, y))).map(|(x, y)| if white[(b.y + y) as usize * w + (b.x + x) as usize] { 255 } else { 0 }).collect();
        Cut::Digit(resized(&px, b.w as usize, b.h as usize, 14, 22, true))
    }).collect();
    if let Some(i) = point { out.insert(i, Cut::Point); }
    (boxes, out)
}

/// The blobs of a picture, and which one each pixel is in, from 1.
fn blobs(white: &[bool], w: usize, h: usize) -> (Vec<Blob>, Vec<u32>) {
    let (mut of, mut all, mut todo) = (vec![0u32; white.len()], vec![], vec![]);
    for from in 0..white.len() {
        if !white[from] || of[from] != 0 { continue; }
        let id = all.len() as u32 + 1;
        let (mut x0, mut y0, mut x1, mut y1, mut area) = (w, h, 0, 0, 0);
        of[from] = id;
        todo.push(from);
        while let Some(i) = todo.pop() {
            let (x, y) = (i % w, i / w);
            area += 1;
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            for y in y.saturating_sub(1)..(y + 2).min(h) { for x in x.saturating_sub(1)..(x + 2).min(w) {
                let j = y * w + x;
                if white[j] && of[j] == 0 { of[j] = id; todo.push(j); }
            } }
        }
        all.push(Blob { id, x: x0 as i32, y: y0 as i32, w: (x1 - x0 + 1) as i32, h: (y1 - y0 + 1) as i32, area, edge: 0.0 });
    }
    (all, of)
}

/// The digits of each text setting for one window height below 1440. There they are too thin to be cut out, so their
/// pictures are laid over the number instead, from left to right.
struct Sizes(Vec<(Vec<Glyph>, usize, [i32; 2], [i32; 2])>);

#[derive(Clone, Copy)]
struct Hit { is: char, x: i32, base: i32, w: i32, score: f64 }

/// The digit that fits best between these places.
fn best(p: &Picture, [rx_, ry_]: [i32; 2], s: Small, [x0, x1]: [i32; 2], [b0, b1]: [i32; 2]) -> Hit {
    let mut r = Hit { is: ' ', x: 0, base: 0, w: 0, score: -1.0 };
    let mut patch: Vec<f64> = vec![];
    for base in b0..=b1 {
        let top = base - s.high as i32 + 1;
        if ry_ + top < 0 || ry_ + base >= p.h as i32 { continue; }
        for x in x0..=x1 { for g in s.glyphs {
            if rx_ + x < 0 || (rx_ + x) as usize + g.w > p.w { continue; }
            patch.clear();
            for y in 0..s.high { for k in 0..g.w { patch.push(*p.at((rx_ + x) as usize + k, (ry_ + top) as usize + y).iter().min().expect("three") as f64); } }
            let score = alike(&patch, &g.px);
            if score > r.score { r = Hit { is: g.is, x, base, w: g.w as i32, score }; }
        } }
    }
    r
}

impl Sizes {
    fn new(scale: f64) -> Sizes {
        if scale >= 1.0 { return Sizes(vec![]); }
        let (at, sets) = &known().small;
        let f = scale / at;
        let r = |v: i32| (v as f64 * f).round() as i32;
        Sizes(sets.iter().map(|s| {
            let high = r(s.high as i32).max(4) as usize;
            let glyphs = s.glyphs.iter().map(|(is, w, px)| {
                let to = if f == 1.0 { *w } else { r(*w as i32).max(2) as usize };
                let px = if f == 1.0 { px.clone() } else { resized(px, *w, s.high, to, high, true) };
                Glyph { is: *is, w: to, px: px.iter().map(|v| *v as f64).collect() }
            }).collect();
            (glyphs, high, s.start.map(r), s.base.map(r))
        }).collect())
    }

    /// How well a number's first digit fits exactly here.
    fn first(&self, p: &Picture, rx: i32, ry: i32) -> f64 {
        self.0.iter().map(|s| best(p, [rx, ry], Small { glyphs: &s.0, high: s.1, start: s.2, base: s.3 }, s.2, s.3).score).fold(0.0, f64::max)
    }

    /// None if something that looks like a digit isn't explained. `size` is the text setting, once a number made it clear.
    #[allow(clippy::too_many_arguments)]
    fn number(&self, p: &Picture, rx: usize, ry: usize, w: usize, h: usize, scale: f64, size: &mut Option<usize>) -> Option<String> {
        let (rx_, ry_) = (rx as i32, ry as i32);
        let best = |s: Small, x0: i32, x1: i32, b0: i32, b1: i32| best(p, [rx_, ry_], s, [x0, x1], [b0, b1]);
        let sets: Vec<(usize, Small)> = self.0.iter().enumerate().filter(|(i, _)| size.is_none_or(|s| s == *i)).map(|(i, s)| (i, Small { glyphs: &s.0, high: s.1, start: s.2, base: s.3 })).collect();
        let mut firsts: Vec<(usize, Small, Hit)> = sets.iter().map(|(i, s)| (*i, *s, best(*s, s.start[0] - 1, s.start[1] + 1, s.base[0] - 1, s.base[1] + 1))).collect();
        firsts.sort_by(|a, b| b.2.score.total_cmp(&a.2.score));
        let (i, set, mut cur) = *firsts.first()?;
        if size.is_none() && cur.score >= 0.85 && cur.score - firsts.get(1).map_or(0.0, |f| f.2.score) >= 0.1 { *size = Some(i); }
        let slack = ((set.high as f64 / 4.0).round() as i32).max(3);
        let start = sets.iter().map(|s| s.1.start[0]).min()? - 1;
        let (mut text, mut spans, mut next, mut base) = (String::new(), vec![], start, set.base[1]);
        while cur.score >= 0.65 && spans.len() < 7 {
            text.push(cur.is);
            spans.push(cur);
            (next, base) = (cur.x + cur.w - 2, cur.base);
            cur = best(set, next, next + slack, base - 1, base + 1);
        }
        // Whatever looks like a digit on that line has to be part of what was read, or the number is short or wrong
        let of: Vec<i32> = if text.is_empty() { sets.iter().map(|s| s.1.high as i32).collect() } else { vec![set.high as i32] };
        let (tall, low) = ((of.iter().max()? - 2) as f64, (of.iter().min()? - 2) as f64 * 0.5);
        let high = set.high as i32;
        let missed = cut(p, rx, ry, w, h, scale).0.iter().any(|b| {
            b.x >= spans.first().map_or(start, |s| s.x) - 1
                && b.x as f64 <= if text.is_empty() { next as f64 + tall } else { (next + slack + 3) as f64 }
                && (text.is_empty() || ((b.y as f64 + b.h as f64 / 2.0) - (base as f64 - high as f64 / 2.0)).abs() <= high as f64 / 2.0)
                && b.h as f64 >= low && b.h as f64 <= tall * 1.4 && b.w as f64 <= tall && b.edge >= 0.45
                && !spans.iter().any(|s| b.x >= s.x - 1 && b.x + b.w <= s.x + s.w + 1 && b.y >= s.base - high && b.y + b.h - 1 <= s.base + 1 && b.h <= high - 2)
        });
        (!missed).then_some(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(path: &std::path::Path) -> (usize, usize, Vec<u8>) {
        let i = image::open(path).unwrap().to_rgba8();
        let (w, h) = (i.width() as usize, i.height() as usize);
        let mut px = i.into_raw();
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        (w, h, px)
    }

    #[test]
    fn a_tab_is_read_by_where_things_are() {
        let i = image::load_from_memory(include_bytes!("../data/stash/essence.jpg")).unwrap().to_rgba8();
        let (w, h) = (i.width() as usize, i.height() as usize);
        let mut px = i.into_raw();
        px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let r = read(&Picture { w, h, px: &px }).unwrap();
        let of = |n: &str| r.slots.iter().find(|s| s.name == Some(n)).unwrap().count;
        assert_eq!((r.tab, r.slots.len(), r.slots.iter().filter(|s| matches!(s.count, Count::Is(1..))).count()), ("Essence", 82, 42));
        assert_eq!((of("Greater Essence of Command"), of("Perfect Essence of Thawing"), r.free()), (Count::Is(12), Count::Is(4), None));
        assert!(read(&Picture { w, h, px: &vec![9; px.len()] }).is_none());
    }

    #[test]
    fn every_slot_has_one_name() {
        for l in &known().layouts {
            assert_eq!(l.signature.len(), l.sizes.len());
            assert_ne!(title(&l.name), "Stash tab");
            let mut names: Vec<_> = l.signature.iter().filter_map(|[x, y]| l.slots.get(&format!("{x},{y}"))).collect();
            assert_eq!(names.len(), l.slots.len());
            names.sort();
            names.dedup();
            assert_eq!(names.len(), l.slots.len(), "{}", l.name);
        }
    }

    /// Prints what is in the pictures listed in STASH_PICTURES.
    #[test]
    #[ignore]
    fn some_pictures() {
        for f in std::env::var("STASH_PICTURES").unwrap().split(':') {
            let (w, h, px) = open(f.as_ref());
            let t = std::time::Instant::now();
            let r = read(&Picture { w, h, px: &px });
            println!("{f}, {} ms: {:?}", t.elapsed().as_millis(), r.map(|r| (r.tab, r.slots.iter().filter(|s| s.count != Count::Is(0)).map(|s| format!("{:?} {}", s.count, s.name.unwrap_or("?"))).collect::<Vec<_>>())));
        }
    }

    /// Compares with what the tool the data comes from has on record. STASH_SAMPLES is its main/test/stash folder.
    #[test]
    #[ignore]
    fn every_sample() {
        let dir = std::path::PathBuf::from(std::env::var("STASH_SAMPLES").unwrap());
        let (mut right, mut all) = (0, 0);
        for d in std::fs::read_dir(dir.join("samples")).unwrap() { for f in std::fs::read_dir(d.unwrap().path()).unwrap() {
            let f = f.unwrap().path();
            let want: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("expected").join(f.parent().unwrap().file_name().unwrap()).join(f.file_stem().unwrap()).with_extension("json")).unwrap()).unwrap();
            let (w, h, px) = open(&f);
            let t = std::time::Instant::now();
            let r = read(&Picture { w, h, px: &px });
            let took = t.elapsed().as_millis();
            let Some(r) = r else { println!("{}: NO TAB, wanted {}", f.display(), want["tab"]); continue };
            let mut bad = vec![];
            for s in &r.slots {
                let got = match s.count { Count::Is(n) => n.to_string(), Count::Maybe(n) => format!("maybe {n}"), Count::Unreadable => "unreadable".into(), Count::Covered => "null".into() };
                let w = want["slots"][&s.key].to_string().replace(['"', '~'], "");
                all += 1;
                if got == w { right += 1; } else { bad.push(format!("{} {:?}: {got}, not {w}", s.key, s.name)); }
            }
            println!("{} {} {took} ms, tab {}: {:?}", f.file_stem().unwrap().to_string_lossy(), r.tab, title(want["tab"].as_str().unwrap_or("")) == r.tab, bad);
        } }
        println!("{right} of {all} slots");
    }
}
