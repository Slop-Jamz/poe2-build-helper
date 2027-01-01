//! Mouse pointers of old gold: arrowheads, carved here from heights and lit like the window.
//!
//! It is a real Windows cursor, not a picture in the window, so it never trails behind the mouse and isn't cut
//! off at the window's edge.
use crate::light::Light;
use crate::skin::{rough, step};
use eframe::egui;
use std::f32::consts::{PI, TAU};

/// From tip to tail, at a scale of 1.
const LONG: f32 = 58.0;
/// The least and the most size, in percent.
pub const SIZES: (u16, u16) = (50, 400);
/// The size, in percent, at which the scale is 1.
const WHOLE: f32 = 200.0;
/// Room around it, for the shadow.
const ROOM: f32 = 9.0;
/// How far it leans from upright, as pointers do.
const LEAN: f32 = 0.38;
/// Each pixel is worked out this many times across and down.
const FINE: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Arrowhead, Shell, Cone, Leaf }

impl Kind {
    /// As the setting's value, and the name to show.
    pub const ALL: [(Kind, &str, &str); 4] = [(Kind::Arrowhead, "arrowhead", "Old arrowhead"), (Kind::Shell, "shell", "Shell and boss"), (Kind::Cone, "cone", "Pine cone"), (Kind::Leaf, "leaf", "Carved leaf")];
    /// None for the usual pointer.
    pub fn named(id: &str) -> Option<Kind> { Kind::ALL.iter().find(|k| k.1 == id).map(|k| k.0) }
}

/// A light: the way to it, and its color.
pub type Ray = ([f32; 3], [f32; 3]);

/// The arrowhead before any light falls on it, `FINE` times as large as it is shown.
/// `shade` is its shadow, by shown pixel.
pub struct Carving { w: usize, h: usize, points: Vec<Point>, shade: Vec<f32>, tip: (u32, u32) }

#[derive(Clone, Copy, Default)]
struct Point { solid: bool, n: [f32; 3], own: [f32; 3], shine: f32 }

/// A cursor as Windows takes it: straight alpha, red first.
pub struct Picture { pub w: usize, pub h: usize, pub px: Vec<[u8; 4]>, pub tip: (u32, u32) }

/// Whether a place is in the arrowhead. `u` is across and `v` along, from the tip at 0 to the tail at 1.
fn inside(u: f32, v: f32) -> bool {
    let s = u.abs();
    // The tail, broken off unevenly
    if (0.66..0.985 + 0.007 * (u * 60.0).sin()).contains(&v) && s < 0.074 - 0.045 * (v - 0.66) { return true; }
    let t = v / 0.84;
    if !(0.0..=1.0).contains(&t) { return false; }
    let side = 0.335 * (t + 0.16 * t * (1.0 - t));
    // Swept back into barbs
    let under = 0.685 + 0.155 * ((s - 0.05).max(0.0) / 0.285).powf(1.5);
    s < side && v < under
}

fn dome(x: f32) -> f32 { (1.0 - x * x).max(0.0).sqrt() }
fn groove(x: f32, w: f32) -> f32 { dome((x / w).clamp(-1.0, 1.0)) }
/// Overlapping scales, tips down. `x` and `y` count scales. Highest at each tip.
fn scales(x: f32, y: f32) -> f32 {
    let mut best = 0.0f32;
    for k in (0..3).rev() {
        // The one above lies over the one below
        let row = y.floor() - k as f32;
        let fx = (x + if (row as i32).rem_euclid(2) == 0 { 0.5 } else { 0.0 }).rem_euclid(1.0) - 0.5;
        let fy = y - row;
        // A scale is a petal, one wide and nearly two long
        let edge = 1.0 - (fx.abs() / 0.56).powi(2);
        if edge <= 0.0 { continue; }
        let end = 0.75 + 0.85 * edge.sqrt();
        if fy <= end { let up = 0.25 + 0.75 * fy / 1.6 - 0.30 * (fx / 0.5).powi(2) + 0.12 * groove(fx, 0.08); return up.max(best); }
        best = best.max(0.0);
    }
    0.1
}
/// How high the metal stands at a place `d` in from the edge.
fn high(kind: Kind, u: f32, v: f32, d: f32) -> f32 {
    let s = u.abs();
    let edge = |w: f32, tall: f32| groove((w - d).max(0.0), w) * tall;
    let under = 0.685 + 0.155 * ((s - 0.05).max(0.0) / 0.285).powf(1.5);
    let half = (0.335 * (v / 0.84) * (1.0 + 0.16 * (1.0 - v / 0.84))).max(0.001);
    if v > 0.72 && s < 0.08 && kind != Kind::Arrowhead {
        let round = 0.055 * dome((s / 0.075).min(1.0));
        return match kind {
            // Bound with cord
            Kind::Leaf => round + 0.022 * (((v - 0.72) / 0.045 + u * 3.0).fract() * std::f32::consts::PI).sin(),
            _ => round * 0.7 + 0.050 * scales(u / 0.062, (v - 0.72) / 0.050),
        };
    }
    match kind {
        // A shell fanned out from a boss
        Kind::Shell => {
            let rim = edge(0.024, 0.042) - 0.022 * step(0.030, 0.050, d);
            let (dx, dy) = (s, 0.645 - v);
            let r = dx.hypot(dy);
            let turn = dx.atan2(dy) + 0.55 * r * step(0.05, 0.5, s / 0.33);
            let flute = (turn / 0.42 + 0.5).fract() - 0.5;
            let carved = step(0.034, 0.052, d) * step(0.105, 0.14, r);
            let mut h = rim + carved * (dome(flute * 1.9) * 0.056 - 0.010);
            if r < 0.088 { h = h.max(0.045 + 0.085 * dome(r / 0.088)); }
            if (r - 0.108).abs() < 0.015 { h = h.max(0.018 + 0.030 * dome((r - 0.108) / 0.015)); }
            h
        }
        // The old arrowhead itself: a ridge down the middle and lines cut along the barbs
        Kind::Arrowhead => {
            let slant = 0.090 * (1.0 - s / half).max(0.0) * step(0.0, 0.25, v);
            let spine = if v < 0.72 { 0.030 * groove(s, 0.030) } else { 0.050 * dome((s / 0.07).min(1.0)) };
            let mut h = edge(0.016, 0.030) + slant + spine;
            let up = under - v;
            if s > 0.045 { for at in [0.052, 0.088] { h -= 0.034 * groove(up - at - 0.10 * s, 0.010); } }
            // Two long cuts beside the ridge
            h -= 0.028 * groove(s - 0.050 - 0.02 * v, 0.008) * step(0.20, 0.32, v) * (1.0 - step(0.50, 0.58, v));
            if v > 0.80 && s < 0.08 { h -= 0.022 * groove(((v - 0.80) / 0.055).fract() - 0.5, 0.22); }
            h
        }
        // Scales all over, inside a plain rim
        Kind::Cone => {
            let bed = step(0.026, 0.040, d);
            let big = 0.112;
            edge(0.024, 0.052) * (1.0 - bed) + bed * (0.085 * scales(u / big, v / 0.088) - 0.012 + 0.045 * dome((s / half).min(1.0)))
        }
        // Carved leaves, sweeping back from a stem into a scroll at each barb
        Kind::Leaf => {
            let (cx, cy) = (s - 0.212, v - 0.690);
            let r = cx.hypot(cy);
            let ball = 0.066;
            if r < ball && d > 0.002 {
                let turn = (cy.atan2(cx) / TAU - r / 0.036).rem_euclid(1.0) - 0.5;
                let eye = if r < 0.018 { 0.060 * dome(r / 0.018) } else { 0.0 };
                return (0.030 + 0.045 * dome(turn * 1.7) + 0.02 * dome(r / ball)).max(0.045 + eye);
            }
            let stem = if s < 0.034 { 0.050 + 0.045 * dome(s / 0.034) - 0.03 * groove(s, 0.006) } else { 0.0 };
            // Along each leaf the middle climbs away from the stem and curls over
            let q = (v - 1.05 * s + 1.1 * s * s) / 0.155 + 0.25;
            let f = q.fract() - 0.5;
            let leaf = 0.078 * dome(f * 1.95) - 0.034 * groove(f - 0.12, 0.055) - 0.030 * groove(f + 0.16, 0.05);
            stem.max(edge(0.022, 0.030) + step(0.004, 0.022, d) * leaf)
        }
    }
}

pub fn carve(kind: Kind, scale: f32) -> Carving {
    let long = LONG * scale;
    let (sin, cos) = LEAN.sin_cos();
    let room = (ROOM * scale).ceil();
    // The left barb reaches further left than the tip
    let left = (long * (0.335 * cos - 0.84 * sin)).max(0.0).ceil();
    let tip = (left + room * 0.5, (room * 0.5).floor());
    let (w, h) = ((tip.0 + long * (0.335 * cos + 0.84 * sin) + room * 1.3).ceil() as usize, (tip.1 + long * (cos + 0.03) + room * 1.3).ceil() as usize);
    let (fw, fh) = (w * FINE, h * FINE);
    let unit = long * FINE as f32;
    let place = |x: f32, y: f32| {
        let (x, y) = ((x - tip.0 * FINE as f32) / unit, (y - tip.1 * FINE as f32) / unit);
        (x * cos - y * sin, x * sin + y * cos)
    };
    let solid: Vec<bool> = (0..fw * fh).map(|i| { let (u, v) = place((i % fw) as f32 + 0.5, (i / fw) as f32 + 0.5); inside(u, v) }).collect();
    // How far in from the edge, as far as it matters
    let far = (unit * 0.060).ceil() as i32;
    let out = |x: i32, y: i32| x < 0 || y < 0 || x >= fw as i32 || y >= fh as i32 || !solid[y as usize * fw + x as usize];
    let down: Vec<i32> = (0..fw * fh).map(|i| { let (x, y) = ((i % fw) as i32, (i / fw) as i32); (0..far).find(|k| out(x, y - k) || out(x, y + k)).unwrap_or(far) }).collect();
    let depth: Vec<f32> = (0..fw * fh).map(|i| {
        let (x, y) = ((i % fw) as i32, i / fw);
        let near = (-far..=far).map(|k| { let a = x + k; k * k + if a < 0 || a >= fw as i32 { 0 } else { down[y * fw + a as usize].pow(2) } }).min().unwrap_or(0);
        (near.min(far * far) as f32).sqrt() / unit
    }).collect();
    let heights: Vec<f32> = (0..fw * fh).map(|i| {
        if !solid[i] { return 0.0; }
        let (u, v) = place((i % fw) as f32 + 0.5, (i / fw) as f32 + 0.5);
        // Dents and scratches from long use
        high(kind, u, v, depth[i]) + 0.007 * (rough(u + 0.5, v, 22, 3, 5) - 0.5)
    }).collect();
    let at = |x: i32, y: i32| heights[y.clamp(0, fh as i32 - 1) as usize * fw + x.clamp(0, fw as i32 - 1) as usize];
    let points = (0..fw * fh).map(|i| {
        if !solid[i] { return Point::default(); }
        let (x, y) = ((i % fw) as i32, (i / fw) as i32);
        let slope = |a: f32, b: f32| (a - b) * unit * 0.5 * 1.15;
        let (gx, gy) = (slope(at(x + 1, y), at(x - 1, y)), slope(at(x, y + 1), at(x, y - 1)));
        let n = (gx * gx + gy * gy + 1.0).sqrt();
        // Old dirt stays in the grooves, and handling keeps the high parts bright
        let reach = (unit * 0.022).ceil() as i32;
        let round = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)].iter().map(|(a, b)| at(x + a * reach, y + b * reach)).sum::<f32>() / 8.0;
        let up = ((at(x, y) - round) / 0.022).clamp(-1.0, 1.0);
        let (u, v) = place(x as f32, y as f32);
        let old = step(0.42, 0.72, rough(u + 0.5, v, 9, 4, 11));
        let clean = (0.52 + 0.48 * up - 0.22 * old).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * clean;
        Point { solid: true, n: [-gx / n, -gy / n, 1.0 / n], own: [mix(0.085, 0.80), mix(0.050, 0.53), mix(0.026, 0.19)], shine: clean * clean * (1.0 - 0.45 * old) }
    }).collect::<Vec<_>>();
    // The shadow falls down and to the right, softly
    let cover: Vec<f32> = (0..w * h).map(|i| (0..FINE * FINE).filter(|k| points[(i / w * FINE + k / FINE) * fw + i % w * FINE + k % FINE].solid).count() as f32 / (FINE * FINE) as f32).collect();
    let (soft, fall) = (2.3 * scale, ((3.0 * scale).round() as i32, (4.5 * scale).round() as i32));
    let reach = (soft * 2.5).ceil() as i32;
    let brush: Vec<f32> = (-reach..=reach).map(|k| (-(k * k) as f32 / (2.0 * soft * soft)).exp()).collect();
    let all: f32 = brush.iter().sum();
    let smear = |from: &[f32], (ax, ay): (i32, i32), (ox, oy): (i32, i32)| -> Vec<f32> { (0..w * h).map(|i| {
        let (x, y) = ((i % w) as i32 - ox, (i / w) as i32 - oy);
        (-reach..=reach).zip(&brush).map(|(k, b)| {
            let (x, y) = (x + k * ax, y + k * ay);
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0.0 } else { b * from[y as usize * w + x as usize] }
        }).sum::<f32>() / all
    }).collect() };
    let shade = smear(&smear(&cover, (1, 0), (0, 0)), (0, 1), fall);
    Carving { w, h, points, shade, tip: (tip.0 as u32, tip.1 as u32) }
}

/// The cursor in this light. `room` is how much of the everyday light there is, from 0 to 1.
pub fn lit(c: &Carving, room: f32, rays: &[Ray]) -> Picture {
    let fw = c.w * FINE;
    // The everyday light: from the top left, as on the skin, and a duller one from below
    let day: [Ray; 2] = [([-0.50, -0.62, 0.60], [1.25, 1.18, 1.05]), ([0.55, 0.60, 0.58], [0.20, 0.17, 0.15])];
    let day = day.map(|(d, c)| (d, c.map(|v| v * room)));
    let all: Vec<(Ray, [f32; 3])> = day.iter().chain(rays).map(|&(d, c)| {
        let half = [d[0], d[1], d[2] + 1.0];
        let l = half.iter().map(|v| v * v).sum::<f32>().sqrt();
        ((d, c), half.map(|v| v / l))
    }).collect();
    let dot = |a: [f32; 3], b: [f32; 3]| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).max(0.0);
    let fine: Vec<[f32; 3]> = c.points.iter().map(|p| {
        if !p.solid { return [0.0; 3]; }
        let mut out = p.own.map(|v| v * 0.16 * (0.4 + 0.6 * room));
        // Gold swallows blue and green. The world's light keeps much of its own color on it, or only fire would show
        let gray = p.own[0] * 0.45 + p.own[1] * 0.45 + p.own[2] * 0.1;
        let free = p.own.map(|v| v * 0.4 + gray * 0.75);
        for (i, &((d, color), half)) in all.iter().enumerate() {
            let (own, white) = if i < day.len() { (p.own, [1.0, 0.80, 0.46]) } else { (free, [1.0, 0.95, 0.88]) };
            let (flat, glint) = (dot(p.n, d), dot(p.n, half));
            let g2 = glint * glint;
            let g8 = g2 * g2 * g2 * g2;
            // Metal gives back light in its own color, in a broad sheen and a small hard glint
            let (sheen, hard) = (g8 * 0.85 * p.shine, g8 * g8 * g8 * g8 * 2.1 * p.shine);
            for k in 0..3 { out[k] += color[k] * (own[k] * (flat * 0.62 + sheen) + white[k] * hard); }
        }
        out.map(|v| 1.0 - (-v * 1.25).exp())
    }).collect();
    let px = (0..c.w * c.h).map(|i| {
        let (x, y) = (i % c.w * FINE, i / c.w * FINE);
        let (mut sum, mut n) = ([0.0f32; 3], 0.0);
        for k in 0..FINE * FINE {
            let j = (y + k / FINE) * fw + x + k % FINE;
            if c.points[j].solid { n += 1.0; for (s, v) in sum.iter_mut().zip(fine[j]) { *s += v; } }
        }
        let a = n / (FINE * FINE) as f32;
        let whole = a + c.shade[i] * 0.62 * (1.0 - a);
        if whole < 0.004 { return [0; 4]; }
        let [r, g, b] = sum.map(|s| (s / (FINE * FINE) as f32 / whole * 255.0).round() as u8);
        [r, g, b, (whole * 255.0).round() as u8]
    }).collect();
    Picture { w: c.w, h: c.h, px, tip: c.tip }
}

/// The light on it now, in few enough directions to be quick.
fn rays(light: Option<&Light>, at: egui::Pos2, scale: f32) -> (f32, Vec<Ray>) {
    const WAYS: usize = 8;
    let Some((room, lamps)) = light.and_then(|l| l.falling(at.x * scale, at.y * scale, scale)) else { return (1.0, vec![]) };
    let mut ways = [([0.0f32; 3], [0.0f32; 3], 0.0f32); WAYS];
    for (d, c) in lamps {
        let way = &mut ways[((d[1].atan2(d[0]) + PI) / TAU * WAYS as f32) as usize % WAYS];
        let bright = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
        for k in 0..3 { way.0[k] += d[k] * bright; way.1[k] += c[k]; }
        way.2 += bright;
    }
    let rays = ways.iter().filter(|w| w.2 > 0.002).map(|(d, c, _)| {
        let l = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        (d.map(|v| v / l), *c)
    }).collect();
    // Never so dark that it can't be found
    (0.42 + 0.58 * room, rays)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;

    thread_local! {
        /// The cursor to show, or none for the usual ones.
        static NOW: Cell<HCURSOR> = const { Cell::new(HCURSOR(std::ptr::null_mut())) };
        /// The pointer to carve, its scale and the screen's.
        static WANTED: Cell<Option<(Kind, f32, f32)>> = const { Cell::new(None) };
        static WINDOW: Cell<isize> = const { Cell::new(0) };
        static LAMPS: RefCell<Option<std::sync::Arc<Light>>> = const { RefCell::new(None) };
        static CARVED: RefCell<Option<((Kind, f32), Carving)>> = const { RefCell::new(None) };
        static LIGHT: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    }

    /// Whether a pointer of ours is chosen, for the thread that watches the light.
    static CHOSEN: AtomicBool = AtomicBool::new(false);
    pub fn chosen() -> bool { CHOSEN.load(Relaxed) }
    /// Asks for new light on the pointer, from any thread.
    const RELIGHT: u32 = WM_APP + 0x3A5;
    pub fn relight(h: isize) { unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), RELIGHT, WPARAM(0), LPARAM(0)); } }

    pub fn start(h: isize) { WINDOW.set(h); if h != 0 { unsafe { let _ = SetWindowSubclass(HWND(h as *mut _), Some(watch), 2, 0); } } }

    unsafe extern "system" fn watch(h: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        if msg == RELIGHT { renew(h); return LRESULT(0); }
        if msg == WM_SETCURSOR && (l.0 & 0xffff) as u32 == HTCLIENT && WANTED.get().is_some() && !NOW.get().is_invalid() {
            unsafe { SetCursor(Some(NOW.get())); }
            return LRESULT(1);
        }
        unsafe { DefSubclassProc(h, msg, w, l) }
    }

    /// To be called last in a frame, when it is known which pointer the frame wants.
    pub fn show(ctx: &egui::Context, kind: Option<Kind>, size: u16) {
        use egui::CursorIcon as C;
        let wanted = ctx.output(|o| o.cursor_icon);
        // The arrows for changing the window's size say something this can't
        let kind = kind.filter(|_| !matches!(wanted, C::ResizeSouthEast | C::ResizeNwSe | C::ResizeNeSw | C::ResizeHorizontal | C::ResizeVertical));
        CHOSEN.store(kind.is_some(), Relaxed);
        if kind.is_none() { WANTED.set(None); }
        let Some(kind) = kind else { return };
        // Always the same to egui, so it leaves the pointer alone
        ctx.output_mut(|o| o.cursor_icon = C::Default);
        let dpi = ctx.pixels_per_point();
        // Its size is its own, whatever the scale of the window
        WANTED.set(Some((kind, dpi / ctx.zoom_factor() * size.clamp(SIZES.0, SIZES.1) as f32 / WHOLE, dpi)));
        LAMPS.set(Light::of(ctx));
        renew(HWND(WINDOW.get() as *mut _));
    }

    /// Lights the pointer anew where it is now. It has no need of a frame, a click or the window being the active
    /// one, so it keeps up while the game is played.
    fn renew(h: HWND) {
        let Some((kind, scale, dpi)) = WANTED.get() else { return };
        let (mut p, mut r) = (POINT::default(), RECT::default());
        unsafe { if GetCursorPos(&mut p).is_err() || WindowFromPoint(p) != h || GetWindowRect(h, &mut r).is_err() { return; } }
        let at = egui::pos2((p.x - r.left) as f32 / dpi, (p.y - r.top) as f32 / dpi);
        let (room, rays) = LAMPS.with_borrow(|l| rays(l.as_deref(), at, dpi));
        // Drawn again only when the light on it has changed enough to see
        let mut key = vec![kind as i32, (scale * 100.0) as i32, (room * 50.0) as i32];
        key.extend(rays.iter().flat_map(|(d, c)| d.iter().map(|v| (v * 12.0).round() as i32).chain(c.iter().map(|v| (v * 50.0).round() as i32)).collect::<Vec<_>>()));
        if NOW.get().is_invalid() || LIGHT.with_borrow(|k| *k != key) {
            CARVED.with_borrow_mut(|c| {
                if c.as_ref().is_none_or(|c| c.0 != (kind, scale)) { *c = Some(((kind, scale), carve(kind, scale))); }
                let Some(new) = c.as_ref().and_then(|c| make(&lit(&c.1, room, &rays), hdr())) else { return };
                LIGHT.set(key);
                let old = NOW.replace(new);
                unsafe { SetCursor(Some(new)); if !old.is_invalid() { let _ = DestroyCursor(old); } }
            });
        } else if unsafe { GetCursor() } != NOW.get() {
            unsafe { SetCursor(Some(NOW.get())); }
        }
    }

    /// Whether a screen shows HDR now. Asked again every few seconds, as it can be switched at any time.
    fn hdr() -> bool {
        use windows::Win32::Devices::Display::*;
        thread_local! { static KNOWN: Cell<Option<(std::time::Instant, bool)>> = const { Cell::new(None) }; }
        if let Some((at, on)) = KNOWN.get() && at.elapsed().as_secs() < 5 { return on; }
        let ask = || unsafe {
            let (mut n, mut m) = (0, 0);
            GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m).ok().ok()?;
            let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize]);
            QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, paths.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None).ok().ok()?;
            Some(paths[..n as usize].iter().any(|p| {
                let mut c = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO::default();
                c.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, size: size_of_val(&c) as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
                // The second bit says that it is on
                DisplayConfigGetDeviceInfo(&mut c.header) == 0 && c.Anonymous.value & 2 != 0
            }))
        };
        let on = ask().unwrap_or(false);
        KNOWN.set(Some((std::time::Instant::now(), on)));
        on
    }

    /// Graphics cards draw the pointer themselves, over the finished picture. In HDR that leaves it far darker than
    /// all around it, except while a window is dragged, when Windows draws it into the picture. They can't take one
    /// this large, so with clear room around it Windows always does.
    const LARGE: usize = 288;

    fn make(p: &Picture, large: bool) -> Option<HCURSOR> {
        let mut wide;
        let p = if large && p.w.max(p.h) < LARGE {
            wide = Picture { w: LARGE, h: LARGE, px: vec![[0; 4]; LARGE * LARGE], tip: p.tip };
            for y in 0..p.h { wide.px[y * LARGE..y * LARGE + p.w].copy_from_slice(&p.px[y * p.w..(y + 1) * p.w]); }
            &wide
        } else { p };
        unsafe {
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let px: Vec<u8> = p.px.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]).collect();
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
            let blank = vec![0u8; p.w.div_ceil(16) * 2 * p.h];
            let mask = CreateBitmap(p.w as i32, p.h as i32, 1, 1, Some(blank.as_ptr() as *const _));
            let made = CreateIconIndirect(&ICONINFO { fIcon: false.into(), xHotspot: p.tip.0, yHotspot: p.tip.1, hbmMask: mask, hbmColor: color });
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            made.ok().map(|i| HCURSOR(i.0))
        }
    }
}
#[cfg(not(windows))]
mod imp {
    pub fn start(_: isize) {}
    pub fn chosen() -> bool { false }
    pub fn relight(_: isize) {}
    pub fn show(_: &eframe::egui::Context, _: Option<super::Kind>, _: u16) {}
}
pub use imp::{chosen, relight, show, start};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_points_where_it_clicks() {
        for (kind, scale) in Kind::ALL.iter().flat_map(|k| [0.25, 0.5, 1.0, 3.0].map(|s| (k.0, s))) {
            let c = carve(kind, scale);
            let p = lit(&c, 1.0, &[]);
            let metal = |x: usize, y: usize| p.px[y * p.w + x][3] > 200;
            let first = (0..p.w * p.h).find(|i| metal(i % p.w, i / p.w)).unwrap();
            let (x, y) = ((first % p.w) as f32, (first / p.w) as f32);
            assert!((x - p.tip.0 as f32).abs() <= 2.0 * scale.max(1.0) && (y - p.tip.1 as f32).abs() <= 5.0 * scale.max(1.0), "the tip is at {x},{y}, clicks at {:?}", p.tip);
            // Nothing is cut off at the edges
            for x in 0..p.w { assert!(!metal(x, 0) && !metal(x, p.h - 1)); }
            for y in 0..p.h { assert!(!metal(0, y) && !metal(p.w - 1, y)); }
        }
    }

    #[test]
    fn light_colors_the_side_it_comes_from() {
        let c = carve(Kind::Shell, 1.0);
        let p = lit(&c, 0.4, &[([-0.8, 0.0, 0.6], [1.5, 0.4, 0.0]), ([0.8, 0.0, 0.6], [0.0, 0.4, 1.5])]);
        let dark = lit(&c, 0.4, &[]);
        let sum = |p: &Picture, k: usize| p.px.iter().map(|c| c[k] as u64 * c[3] as u64).sum::<u64>();
        assert!(sum(&p, 0) > sum(&dark, 0) && sum(&p, 2) > sum(&dark, 2));
    }

    #[test]
    fn the_usual_pointer_is_the_default() {
        assert_eq!(Kind::named(&crate::settings::Settings::default().pointer), None);
        for (kind, id, _) in Kind::ALL { assert_eq!(Kind::named(id), Some(kind)); }
    }

    #[test]
    fn speed() {
        if std::env::var_os("CURSOR_SPEED").is_none() { return; }
        for scale in [1.0, 2.0, 3.0] {
            let t = std::time::Instant::now(); let c = carve(Kind::Leaf, scale); let a = t.elapsed();
            let rays = [([0.5, 0.5, 0.7], [0.5; 3]); 9];
            let t = std::time::Instant::now(); for _ in 0..20 { std::hint::black_box(lit(&c, 0.5, &rays)); }
            println!("size {scale}: carved in {a:?}, lit in {:?}", t.elapsed() / 20);
        }
    }
}
