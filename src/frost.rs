//! Frosted glass: a blurred picture of what is behind the window, drawn on its background.
//!
//! It uses the same looks at the screen as `light`, and all said there about the game's policy goes for this too.
//! For the screen to show what is behind the window, Windows has to leave the window out of every picture of the
//! screen. So while this is on, it is missing from screenshots, recordings and screen sharing.
use crate::light::Kit;
use crate::skin::Worn;
use eframe::egui::{self, Mesh, Shape};
use eframe::egui_glow::{self, glow};
use glow::HasContext;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The player's choices, in percent.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Glass { pub blur: u16, pub clear: u16 }

impl Default for Glass { fn default() -> Glass { Glass { blur: 100, clear: 85 } } }

impl Glass {
    /// The controls in Setup. True when there is something new to save.
    pub fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut done = false;
        egui::Grid::new("glass").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for (name, about, most, at) in [
                ("Blur", "How soft the picture behind the window is", 300, &mut self.blur),
                ("Clearness", "How much of the picture shows through the window", 100, &mut self.clear),
            ] {
                ui.label(name).on_hover_text(about);
                let r = ui.add(egui::Slider::new(at, 0..=most).suffix("%")).on_hover_text(about);
                done |= r.drag_stopped() || (r.changed() && !r.dragged());
                ui.end_row();
            }
            ui.label("");
            if ui.act_small("Default").on_hover_text("Puts Blur and Clearness back as they were").clicked() { *self = Default::default(); done = true; }
            ui.end_row();
        });
        done
    }
}

/// A small picture of the screen: each pixel stands for `step` across and down, from `left`, `top` on the screen.
/// `left` and `top` are always whole steps, so two pictures line up pixel for pixel.
#[derive(Clone, PartialEq, Debug)]
pub struct Picture { pub px: Vec<[f32; 3]>, pub w: i32, pub h: i32, pub left: i32, pub top: i32, pub step: i32 }

impl Picture {
    fn at(&self, x: i32, y: i32) -> Option<[f32; 3]> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| self.px[(y * self.w + x) as usize])
    }

    /// Gaussian blur, across and then down, which is the same as both at once and much quicker. `sigma` in pixels.
    pub fn blurred(mut self, sigma: f32) -> Picture {
        let reach = (sigma * 3.0).ceil() as i32;
        let mut weights: Vec<f32> = (-reach..=reach).map(|d| (-(d * d) as f32 / (2.0 * sigma * sigma)).exp()).collect();
        let sum: f32 = weights.iter().sum();
        weights.iter_mut().for_each(|w| *w /= sum);
        for (dx, dy) in [(1, 0), (0, 1)] {
            let px = (0..self.w * self.h).map(|i| {
                let (x, y) = (i % self.w, i / self.w);
                let mut c = [0.0; 3];
                for (k, w) in weights.iter().enumerate() {
                    let d = k as i32 - reach;
                    // Past the edge, the edge goes on
                    let p = self.px[((y + dy * d).clamp(0, self.h - 1) * self.w + (x + dx * d).clamp(0, self.w - 1)) as usize];
                    for (c, p) in c.iter_mut().zip(p) { *c += p * w; }
                }
                c
            }).collect();
            self.px = px;
        }
        self
    }

    /// The picture part of the way from this one to `aim`, in `aim`'s place. None when they are as good as the same.
    fn towards(&self, aim: &Picture, by: f32) -> Option<Picture> {
        let (dx, dy) = ((aim.left - self.left) / aim.step, (aim.top - self.top) / aim.step);
        let mut far = (dx, dy, self.w, self.h) != (0, 0, aim.w, aim.h);
        let px = (0..aim.w * aim.h).map(|i| {
            let to = aim.px[i as usize];
            let from = self.at(i % aim.w + dx, i / aim.w + dy).unwrap_or(to);
            std::array::from_fn(|k| {
                let d = to[k] - from[k];
                if d.abs() > 0.008 { far = true; from[k] + d * by } else { from[k] }
            })
        }).collect();
        far.then(|| Picture { px, ..*aim })
    }
}

#[derive(Default)]
pub struct Frost { on: AtomicBool, glass: Mutex<Glass>, /// The last look, blurred
    aim: Mutex<Option<Picture>>, /// What is drawn, on its way there
    now: Mutex<Option<Arc<Picture>>>, art: Mutex<Art> }

#[derive(Default)]
enum Art { #[default] New, Ready(Kit, glow::Texture, Option<Arc<Picture>>), Failed }

impl Frost {
    pub fn is_on(&self) -> bool { self.on.load(Relaxed) }

    /// False when Windows can't leave the window out of pictures of the screen. Then this stays off.
    pub fn set(&self, window: isize, on: bool, glass: Glass) -> bool {
        *self.glass.lock().unwrap() = glass;
        if on == self.is_on() { return true; }
        if !unseen(window, on) && on { return false; }
        crate::shadow::unseen(on);
        self.on.store(on, Relaxed);
        self.forget();
        true
    }

    /// Nothing is drawn until the next look, as after the window was hidden.
    pub fn forget(&self) { *self.aim.lock().unwrap() = None; *self.now.lock().unwrap() = None; }

    pub fn see(&self, p: Picture) {
        if !self.is_on() { return; }
        let sigma = (24.0 / p.step as f32 * self.glass.lock().unwrap().blur as f32 / 100.0).max(0.8);
        let p = p.blurred(sigma);
        self.now.lock().unwrap().get_or_insert_with(|| Arc::new(p.clone()));
        *self.aim.lock().unwrap() = Some(p);
    }

    /// Eases towards the last look, `time` counted in how long that should take. True when there is something new to draw.
    pub fn ease(&self, time: f32) -> bool {
        let (aim, mut now) = (self.aim.lock().unwrap(), self.now.lock().unwrap());
        let (Some(aim), Some(from)) = (&*aim, &*now) else { return false };
        let Some(next) = from.towards(aim, 1.0 - (-time).exp()) else { return false };
        *now = Some(Arc::new(next));
        true
    }
}

/// The glass over `mesh`. `round` is the radius of the window's corners.
pub fn over(light: &Arc<crate::light::Light>, mesh: &Mesh, round: f32) -> Shape {
    if !light.frost.is_on() || mesh.vertices.is_empty() { return Shape::Noop; }
    let (points, order, me) = (crate::light::points(mesh), mesh.indices.clone(), light.clone());
    let paint = move |info: egui::PaintCallbackInfo, p: &egui_glow::Painter| {
        let (Some(now), glass) = (me.frost.now.lock().unwrap().clone(), *me.frost.glass.lock().unwrap()) else { return };
        let Some(corner) = corner(me.window) else { return };
        let gl = p.gl();
        let mut art = me.frost.art.lock().unwrap();
        unsafe {
            if let Art::New = *art {
                *art = match Kit::new(gl, FRAGMENT).and_then(|k| Ok((k, gl.create_texture()?))) { Ok((k, t)) => Art::Ready(k, t, None), Err(e) => { eprintln!("No blur: {e}"); Art::Failed } };
            }
            let Art::Ready(kit, texture, sent) = &mut *art else { return };
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(*texture));
            if !sent.as_ref().is_some_and(|s| Arc::ptr_eq(s, &now)) {
                let px: Vec<u8> = now.px.iter().flat_map(|c| { let [r, g, b] = c.map(|v| (v * 255.0).round() as u8); [r, g, b, 255] }).collect();
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, now.w, now.h, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                *sent = Some(now.clone());
            }
            kit.begin(gl, &info);
            kit.one(gl, "u_clear", glass.clear as f32 / 100.0);
            kit.one(gl, "u_round", round * info.pixels_per_point);
            kit.two(gl, "u_from", (corner.0 - now.left) as f32, (corner.1 - now.top) as f32);
            kit.two(gl, "u_whole", (now.w * now.step) as f32, (now.h * now.step) as f32);
            kit.draw(gl, &points, &order, &[("u_behind", *texture)]);
        }
    };
    Shape::Callback(egui::PaintCallback { rect: mesh.calc_bounds(), callback: Arc::new(egui_glow::CallbackFn::new(paint)) })
}

const FRAGMENT: &str = "
in vec2 v_at; in vec2 v_uv; in vec4 v_tint;
out vec4 o_color;
uniform sampler2D u_behind;
uniform vec2 u_size; uniform vec2 u_from; uniform vec2 u_whole;
uniform float u_clear; uniform float u_round;
void main() {
    // Outside the rounded corners there is no window
    vec2 q = abs(v_at - u_size * 0.5) - u_size * 0.5 + u_round;
    float inside = clamp(0.5 + u_round - length(max(q, 0.0)), 0.0, 1.0);
    vec3 c = texture(u_behind, (v_at + u_from) / u_whole).rgb;
    // Dim yellow looks green, so firelight leans to orange
    c.g *= 1.0 - 0.22 * clamp((c.r - c.b) / max(c.r, 0.001), 0.0, 1.0) * clamp(c.g / max(c.r, 0.001) * 2.0 - 0.8, 0.0, 1.0);
    // Dark scenes are lifted and bright ones ease off, so there is something to see and words can be read. All
    // three colors by as much, or bright ones would fade to grey
    float top = max(c.r, max(c.g, c.b)) + 0.0001;
    c *= 0.48 * (1.0 - exp(-top * 1.5 / 0.48)) / top;
    // A grain finer than a shade, so dark scenes have no bands
    c += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
    float a = u_clear * inside;
    o_color = vec4(max(c, 0.0) * a, 1.0 - a);
}";

#[cfg(windows)]
fn unseen(window: isize, on: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};
    unsafe { SetWindowDisplayAffinity(windows::Win32::Foundation::HWND(window as *mut _), if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }).is_ok() }
}
#[cfg(not(windows))]
fn unseen(_: isize, on: bool) -> bool { !on }

/// Where the window is on the screen.
#[cfg(windows)]
fn corner(window: isize) -> Option<(i32, i32)> {
    let mut r = windows::Win32::Foundation::RECT::default();
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(windows::Win32::Foundation::HWND(window as *mut _), &mut r) }.ok()?;
    Some((r.left, r.top))
}
#[cfg(not(windows))]
fn corner(_: isize) -> Option<(i32, i32)> { None }

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(left: i32, f: impl Fn(i32, i32) -> f32) -> Picture {
        Picture { px: (0..20 * 20).map(|i| [f(i % 20, i / 20); 3]).collect(), w: 20, h: 20, left, top: 0, step: 8 }
    }

    #[test]
    fn blur_spreads_evenly_and_loses_nothing() {
        let p = picture(0, |x, y| if (x, y) == (10, 10) { 1.0 } else { 0.0 }).blurred(1.5);
        let at = |x, y| p.at(x, y).unwrap()[0];
        assert!((p.px.iter().map(|c| c[0]).sum::<f32>() - 1.0).abs() < 0.001);
        assert!((at(8, 10) - at(12, 10)).abs() < 1e-6 && (at(10, 8) - at(12, 10)).abs() < 1e-6, "the same all round");
        // A Gaussian: a step of one sigma from the middle leaves e^-0.5 of it
        let q = picture(0, |x, y| if (x, y) == (10, 10) { 1.0 } else { 0.0 }).blurred(2.0);
        assert!((q.at(12, 10).unwrap()[0] / q.at(10, 10).unwrap()[0] - (-0.5f32).exp()).abs() < 0.001);
        let flat = picture(0, |_, _| 0.5).blurred(3.0);
        assert!(flat.px.iter().all(|c| (c[0] - 0.5).abs() < 0.001), "edges are not darkened");
    }

    #[test]
    fn a_moved_window_keeps_the_scene_in_place() {
        // The same scene, seen from 16 pixels further right
        let (a, b) = (picture(0, |x, _| x as f32 / 40.0), picture(16, |x, _| (x + 2) as f32 / 40.0));
        assert_eq!(a.towards(&b, 0.3).unwrap(), b);
        assert!(b.towards(&b, 0.3).is_none(), "nothing to draw when nothing changed");
    }
}
