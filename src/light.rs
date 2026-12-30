//! Light on the skin: from what is on the screen around the window, and a little from the mouse.
//!
//! Only used while "Light from the game" is on, which it isn't unless the player turns it on. While the window
//! shows, it looks at the screen around it ten times a second, or as often as the player sets, keeps only the average colour of each stretch of
//! the edge, and saves and sends nothing.
//!
//! Know before publishing: the game's policy (pathofexile.com/developer/docs, Third-Party Policy) says "Reading
//! from the screen or clipboard may only be performed once per manual key press." This looks more often than that.
use crate::frost::{Frost, Picture};
use crate::skin::Worn;
use eframe::egui::{self, Mesh, Shape, TextureHandle};
use eframe::egui_glow::{self, glow};
use glow::HasContext;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Places along the edges that light comes from: this many across the top and the bottom, and down each side.
const ACROSS: usize = 8;
const DOWN: usize = 12;
const PLACES: usize = (ACROSS + DOWN) * 2;
/// How near and how far from the window it looks, at 100% scale. Nearer is the window's own shadow.
const NEAR: f32 = 34.0;
const FAR: f32 = 160.0;

/// Where a light is in the window, and its colour. In pixels.
type Lamp = [f32; 5];

/// How the light looks, as the player likes it. All but the mouse's colour are percentages.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Tune { pub glow: u16, pub color: u16, pub warmth: u16, pub reach: u16, pub dark: u16, pub edge: u16, pub shine: u16, pub depth: u16, pub mouse: u16, pub mouse_color: [u8; 3] }

impl Default for Tune {
    fn default() -> Tune { Tune { glow: 50, color: 100, warmth: 65, reach: 100, dark: 100, edge: 100, shine: 100, depth: 100, mouse: 100, mouse_color: [255, 189, 107] } }
}

impl Tune {
    /// Each percentage: its name, what it does, the most it goes to, and where it is kept.
    pub fn sliders(&mut self) -> [(&'static str, &'static str, u16, &mut u16); 9] {
        [
            ("Glow", "How strongly the screen lights the stone and metal", 300, &mut self.glow),
            ("Color", "How vivid the light's colors are. 0 is close to what is on the screen", 300, &mut self.color),
            ("Warmth", "Pulls yellow light, like fire and lava, towards orange", 100, &mut self.warmth),
            ("Reach", "How far the light travels into the window", 300, &mut self.reach),
            ("Darkness", "How dark the window is before any light falls on it", 100, &mut self.dark),
            ("Edge haze", "The soft glow in the air along the edges and around your mouse", 300, &mut self.edge),
            ("Shine", "How much raised metal and stone glint", 300, &mut self.shine),
            ("Depth", "How deep the bumps and cracks look", 200, &mut self.depth),
            ("Mouse light", "How bright the light at your mouse is", 300, &mut self.mouse),
        ]
    }

    /// The controls in Setup. True when there is something new to save.
    pub fn controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut done = false;
        egui::Grid::new("light").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for (name, about, most, at) in self.sliders() {
                ui.label(name).on_hover_text(about);
                let r = ui.add(egui::Slider::new(at, 0..=most).suffix("%")).on_hover_text(about);
                // Saved when let go of, not all the way along
                done |= r.drag_stopped() || (r.changed() && !r.dragged());
                ui.end_row();
            }
            ui.label("Mouse color").on_hover_text("The color of the light at your mouse");
            ui.horizontal(|ui| {
                done |= ui.color_edit_button_srgb(&mut self.mouse_color).changed();
                if ui.act_small("Reset light").on_hover_text("Puts all of these back as they were").clicked() { *self = Default::default(); done = true; }
            });
            ui.end_row();
        });
        done
    }
}

fn part(percent: u16) -> f32 { percent as f32 / 100.0 }

pub struct Light { on: AtomicBool, /// Looks at the screen in a second
    looks: AtomicU16, tune: Mutex<Tune>, pub frost: Frost, pub window: isize, /// The colours from the last look at the screen
    caught: Mutex<[[f32; 3]; PLACES]>, /// Where the window was at that look: left, top, right, bottom
    was: Mutex<[i32; 4]>, lamps: Mutex<Vec<Lamp>>, /// The lamps for the frame being drawn, so all of it is lit alike
    shown: Mutex<Vec<Lamp>>, looker: std::sync::OnceLock<std::thread::Thread>, art: Mutex<Art> }

/// What the graphics card needs, made the first time there is something to light.
enum Art { New, Ready(Kit), Failed }
pub struct Kit { program: glow::Program, vao: glow::VertexArray, points: glow::Buffer, order: glow::Buffer }

impl Light {
    pub fn new(ctx: &egui::Context, window: isize) -> Arc<Light> {
        let l = Arc::new(Light { on: AtomicBool::new(false), looks: AtomicU16::new(10), tune: Mutex::default(), frost: Frost::default(), window, caught: Mutex::new([[0.0; 3]; PLACES]), was: Mutex::default(), lamps: Mutex::default(), shown: Mutex::default(), looker: Default::default(), art: Mutex::new(Art::New) });
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("light"), l.clone()));
        let (me, ctx) = (l.clone(), ctx.clone());
        let t = std::thread::spawn(move || watch(&me, window, || ctx.request_repaint()));
        l.looker.set(t.thread().clone()).ok();
        l
    }
    pub fn of(ctx: &egui::Context) -> Option<Arc<Light>> { ctx.data(|d| d.get_temp(egui::Id::new("light"))) }

    pub fn set(&self, on: bool, tune: Tune) {
        *self.tune.lock().unwrap() = tune;
        self.on.store(on, Relaxed);
        if on { self.look(); } else { self.lamps.lock().unwrap().clear(); }
    }

    /// Frosted glass, on or off. False when this Windows can't do it.
    pub fn set_frost(&self, on: bool, glass: crate::frost::Glass) -> bool {
        let could = self.frost.set(self.window, on, glass);
        if on && could { self.look(); }
        could
    }

    /// How many times a second to look at the screen.
    pub fn set_looks(&self, looks: u16) { self.looks.store(looks.clamp(crate::settings::LOOKS.0, crate::settings::LOOKS.1), Relaxed); }

    /// Wakes the thread that looks at the screen.
    fn look(&self) { if let Some(t) = self.looker.get() { t.unpark(); } }

    /// To be called before anything in a frame is lit.
    pub fn begin(&self) { *self.shown.lock().unwrap() = self.lamps.lock().unwrap().clone(); }

    /// One look at the screen around the window.
    pub fn catch(&self) {
        if !self.on.load(Relaxed) && !self.frost.is_on() { return; }
        #[cfg(windows)]
        unsafe {
            use windows::Win32::Foundation::{HWND, RECT};
            use windows::Win32::UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetWindowRect};
            let (h, mut r) = (HWND(self.window as *mut _), RECT::default());
            if GetWindowRect(h, &mut r).is_err() { return; }
            let scale = GetDpiForWindow(h) as f32 / 96.0;
            let Some(seen) = look::around(r, (FAR * scale).ceil() as i32) else { return };
            if self.frost.is_on() { self.frost.see(seen.picture()); }
            if !self.on.load(Relaxed) { return; }
            let tune = *self.tune.lock().unwrap();
            // The screen shows a moving window a little behind where it is. Leaving out everywhere it has just been
            // keeps it from being lit by its own frame, which flickers
            let here = [r.left, r.top, r.right, r.bottom];
            let was = std::mem::replace(&mut *self.was.lock().unwrap(), here);
            let been = if was[2] > was[0] { [was[0].min(here[0]), was[1].min(here[1]), was[2].max(here[2]), was[3].max(here[3])] } else { here };
            let edge = NEAR * scale;
            let skip = [(been[0] - here[0]) as f32 - edge, (been[1] - here[1]) as f32 - edge, (been[2] - here[0]) as f32 + edge, (been[3] - here[1]) as f32 + edge];
            let spots = places((r.right - r.left) as f32, (r.bottom - r.top) as f32, scale);
            for (c, (_, b)) in self.caught.lock().unwrap().iter_mut().zip(&spots) {
                if let Some(s) = seen.average(*b, skip) { *c = glow_of(s, &tune); }
            }
        }
    }

    /// The light on the mouse pointer at `x`, `y`, worked out as the shader does for the skin: how bright the room
    /// is, and each light's direction and color. None while the light is off.
    pub fn falling(&self, x: f32, y: f32, scale: f32) -> Option<(f32, Vec<crate::cursor::Ray>)> {
        if !self.on.load(Relaxed) { return None; }
        let (lamps, tune) = (self.lamps.lock().unwrap().clone(), *self.tune.lock().unwrap());
        let (mouse, round) = lamps.split_last()?;
        let (room, eyes) = mood(&lamps, &tune);
        let mut rays: Vec<_> = round.iter().map(|l| {
            let d = [(l[0] - x) / scale, (l[1] - y) / scale, 42.0];
            let far = d.iter().map(|v| v * v).sum::<f32>().sqrt();
            let c = [l[2], l[3], l[4]];
            let (most, f2) = (c[0].max(c[1]).max(c[2]) + 0.0001, (far / part(tune.reach).max(0.1)).powi(2));
            // Small and made of metal, so it catches more than the stone does, and from further away
            (d.map(|v| v / far), c.map(|c| eyes * 2.6 * (c / (1.0 + f2 / 6000.0) + c * (c / most).powf(0.8) * 0.5 / (1.0 + f2 / 60000.0))))
        }).collect();
        // The mouse's own light is held just over it
        rays.push(([-0.24, -0.32, 0.92], [mouse[2], mouse[3], mouse[4]].map(|c| c * eyes * 0.7)));
        Some((room, rays))
    }

    /// The light that falls on `mesh`, to go right after it. `bumps` says which way each point of it faces,
    /// and `gain` how much light it gives back. No gain makes it a veil: glowing air, over what is there already.
    pub fn on(self: &Arc<Light>, mesh: &Mesh, bumps: &TextureHandle, gain: f32) -> Shape {
        if !self.on.load(Relaxed) || mesh.vertices.is_empty() { return Shape::Noop; }
        let points = points(mesh);
        let (order, art, bumps, me) = (mesh.indices.clone(), mesh.texture_id, bumps.id(), self.clone());
        let paint = move |info: egui::PaintCallbackInfo, p: &egui_glow::Painter| {
            let (lamps, tune) = (me.shown.lock().unwrap().clone(), *me.tune.lock().unwrap());
            let (Some(art), Some(bumps)) = (p.texture(art), p.texture(bumps)) else { return };
            if lamps.is_empty() { return; }
            let mut kit = me.art.lock().unwrap();
            if let Art::New = *kit {
                *kit = match unsafe { Kit::new(p.gl(), FRAGMENT) } { Ok(k) => Art::Ready(k), Err(e) => { eprintln!("No light on the skin: {e}"); Art::Failed } };
            }
            if let Art::Ready(k) = &*kit { unsafe { k.paint(p.gl(), &info, &points, &order, art, bumps, gain, &lamps, &tune) } }
        };
        Shape::Callback(egui::PaintCallback { rect: mesh.calc_bounds(), callback: Arc::new(egui_glow::CallbackFn::new(paint)) })
    }
}

/// How much of the skin's own brightness is left in a room this dark, and how much the light counts for.
fn mood(lamps: &[Lamp], tune: &Tune) -> (f32, f32) {
    let round = &lamps[..lamps.len() - 1];
    let bright = round.iter().map(|l| l[2] * 0.3 + l[3] * 0.6 + l[4] * 0.1).sum::<f32>() / round.len() as f32;
    // Eyes get used to a bright place, so light all round counts for less than one lamp in the dark
    (1.0 - part(tune.dark) * (1.0 - 0.75 * bright.min(1.0)), part(tune.glow) * 1.25 / (1.0 + 2.6 * (bright - 0.5).max(0.0)))
}

/// A mesh as the shaders take it: place, place in the art and tint of each corner.
pub fn points(mesh: &Mesh) -> Vec<f32> {
    mesh.vertices.iter().flat_map(|v| {
        let [r, g, b, a] = v.color.to_array().map(|c| c as f32 / 255.0);
        [v.pos.x, v.pos.y, v.uv.x, v.uv.y, r, g, b, a]
    }).collect()
}

const VERTEX: &str = "
in vec2 a_pos; in vec2 a_uv; in vec4 a_tint;
out vec2 v_at; out vec2 v_uv; out vec4 v_tint;
uniform vec2 u_size; uniform float u_scale;
void main() {
    v_at = a_pos * u_scale; v_uv = a_uv; v_tint = a_tint;
    gl_Position = vec4(v_at.x / u_size.x * 2.0 - 1.0, 1.0 - v_at.y / u_size.y * 2.0, 0.0, 1.0);
}";

/// Dims the skin to what a room this dark would leave of it, then adds the light: strong and raking by the edge,
/// deeper in colour the further it gets, like firelight on a wall. As a veil it is only the glow in the air.
const FRAGMENT: &str = "
in vec2 v_at; in vec2 v_uv; in vec4 v_tint;
out vec4 o_color;
uniform sampler2D u_art; uniform sampler2D u_bumps;
uniform float u_scale; uniform float u_gain; uniform float u_most; uniform float u_room; uniform float u_reach; uniform float u_edge; uniform float u_shine; uniform float u_depth; uniform int u_count;
uniform vec3 u_lamp[LAMPS]; uniform vec3 u_color[LAMPS];
void main() {
    vec4 art = texture(u_art, v_uv) * v_tint;
    vec4 b = texture(u_bumps, v_uv);
    vec2 lean = (b.xy * 2.0 - 1.0) * 1.35 * u_depth;
    vec3 n = normalize(vec3(lean, sqrt(max(0.06, 1.0 - dot(lean, lean)))));
    vec3 lit = vec3(0.0), shine = vec3(0.0), air = vec3(0.0); vec2 from = vec2(0.0); float all = 0.0;
    for (int i = 0; i < u_count; i++) {
        vec3 d = vec3(u_lamp[i].xy - v_at, u_lamp[i].z) / u_scale;
        float far = length(d); vec3 l = d / far; far /= u_reach;
        vec3 c = u_color[i];
        vec3 deep = c * pow(c / (max(c.r, max(c.g, c.b)) + 0.0001), vec3(0.8));
        air += deep * exp(-length(d.xy) / (42.0 * u_reach));
        c = c / (1.0 + far * far / 5000.0) + deep * 0.38 / (1.0 + far * far / 45000.0);
        lit += c * max(dot(n, l), 0.0);
        shine += c * pow(max(dot(n, normalize(l + vec3(0.0, 0.0, 1.0))), 0.0), 18.0);
        float s = dot(c, vec3(0.3, 0.6, 0.1)); from += l.xy * s; all += s;
    }
    if (u_edge > 0.0) { o_color = vec4(u_most * (1.0 - exp(-air / u_most * 0.55 * u_edge)), 1.0); return; }
    if (art.a < 0.01) discard;
    // Emeralds hold some light of their own, or they would look black by a fire
    float away = clamp(-dot(n.xy, from) * 0.9 * u_depth, 0.0, 0.6);
    // The art is dark, so its colour is evened out before it takes the light
    vec3 add = (sqrt(art.rgb) * lit + shine * b.z * u_shine) * art.a * u_gain;
    // Eases off towards the most it may add, so bright scenes don't wash out the words
    o_color = vec4(u_most * (1.0 - exp(-add / u_most)), mix(1.0, max(u_room * (1.0 - away), (1.0 - b.a) * 0.75), art.a));
}";

impl Kit {
    pub unsafe fn new(gl: &glow::Context, fragment: &str) -> Result<Kit, String> {
        unsafe {
            let version = egui_glow::ShaderVersion::get(gl);
            if !version.is_new_shader_interface() { return Err("the graphics driver is too old".into()); }
            let program = gl.create_program()?;
            let start = format!("{}\n{}", version.version_declaration(), if version.is_embedded() { "precision highp float;" } else { "" });
            for (kind, text) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, fragment)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, &format!("{start}\n{}", text.replace("LAMPS", &(PLACES + 1).to_string())));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) { return Err(gl.get_shader_info_log(s)); }
                gl.attach_shader(program, s);
                gl.delete_shader(s);
            }
            for (i, name) in ["a_pos", "a_uv", "a_tint"].iter().enumerate() { gl.bind_attrib_location(program, i as u32, name); }
            gl.link_program(program);
            if !gl.get_program_link_status(program) { return Err(gl.get_program_info_log(program)); }
            let (vao, points, order) = (gl.create_vertex_array()?, gl.create_buffer()?, gl.create_buffer()?);
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(points));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(order));
            for (i, (n, at)) in [(2, 0), (2, 8), (4, 16)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, 32, at);
            }
            Ok(Kit { program, vao, points, order })
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo, points: &[f32], order: &[u32], art: glow::Texture, bumps: glow::Texture, gain: f32, lamps: &[Lamp], tune: &Tune) {
        unsafe {
            self.begin(gl, info);
            let at = |name| gl.get_uniform_location(self.program, name);
            // Stone has words on it, so it stays darker than the metal however bright the light
            gl.uniform_1_f32(at("u_most").as_ref(), if gain >= 1.0 { 0.9 } else { 0.40 });
            let (room, eyes) = mood(lamps, tune);
            gl.uniform_1_f32(at("u_room").as_ref(), room);
            gl.uniform_1_f32(at("u_gain").as_ref(), gain * eyes);
            // Never quite 0 for a veil: that is how the shader knows one
            gl.uniform_1_f32(at("u_edge").as_ref(), if gain <= 0.0 { (part(tune.edge) * eyes).max(0.0001) } else { 0.0 });
            gl.uniform_1_f32(at("u_reach").as_ref(), part(tune.reach).max(0.1));
            gl.uniform_1_f32(at("u_shine").as_ref(), part(tune.shine));
            gl.uniform_1_f32(at("u_depth").as_ref(), part(tune.depth));
            gl.uniform_1_i32(at("u_count").as_ref(), lamps.len() as i32);
            let place: Vec<f32> = lamps.iter().flat_map(|l| [l[0], l[1], 42.0 * info.pixels_per_point]).collect();
            let colour: Vec<f32> = lamps.iter().flat_map(|l| [l[2], l[3], l[4]]).collect();
            gl.uniform_3_f32_slice(at("u_lamp").as_ref(), &place);
            gl.uniform_3_f32_slice(at("u_color").as_ref(), &colour);
            self.draw(gl, points, order, &[("u_art", art), ("u_bumps", bumps)]);
        }
    }

    pub unsafe fn one(&self, gl: &glow::Context, name: &str, v: f32) { unsafe { gl.uniform_1_f32(gl.get_uniform_location(self.program, name).as_ref(), v) } }
    pub unsafe fn two(&self, gl: &glow::Context, name: &str, x: f32, y: f32) { unsafe { gl.uniform_2_f32(gl.get_uniform_location(self.program, name).as_ref(), x, y) } }

    pub unsafe fn begin(&self, gl: &glow::Context, info: &egui::PaintCallbackInfo) {
        unsafe {
            let [w, h] = info.screen_size_px;
            // The whole window, so places in it are the same for every piece. egui puts all of this back after
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(self.program));
            self.two(gl, "u_size", w as f32, h as f32);
            self.one(gl, "u_scale", info.pixels_per_point);
        }
    }

    /// Adds what the shader gives, over what is there times its alpha.
    pub unsafe fn draw(&self, gl: &glow::Context, points: &[f32], order: &[u32], art: &[(&str, glow::Texture)]) {
        unsafe {
            for (i, (name, t)) in art.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
                gl.uniform_1_i32(gl.get_uniform_location(self.program, name).as_ref(), i as i32);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.blend_func_separate(glow::ONE, glow::SRC_ALPHA, glow::ZERO, glow::ONE);
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.points));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(points), glow::STREAM_DRAW);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.order));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(order), glow::STREAM_DRAW);
            gl.draw_elements(glow::TRIANGLES, order.len() as i32, glow::UNSIGNED_INT, 0);
            gl.bind_vertex_array(None);
        }
    }
}

/// Numbers as the graphics card takes them. Only for f32 and u32, which have no gaps.
fn bytes<T: Copy>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, size_of_val(v)) } }

/// Where each lamp is around a window of this size, and the box of screen it takes its colour from:
/// left, top, right, bottom, from the window's corner.
fn places(w: f32, h: f32, scale: f32) -> [([f32; 2], [f32; 4]); PLACES] {
    let (near, far, out) = (NEAR * scale, FAR * scale, 30.0 * scale);
    std::array::from_fn(|i| {
        if i < ACROSS * 2 {
            let (step, k) = (w / ACROSS as f32, (i / 2) as f32);
            let (x0, x1) = (step * k, step * (k + 1.0));
            if i % 2 == 0 { ([(x0 + x1) / 2.0, -out], [x0, -far, x1, -near]) } else { ([(x0 + x1) / 2.0, h + out], [x0, h + near, x1, h + far]) }
        } else {
            let i = i - ACROSS * 2;
            let (step, k) = (h / DOWN as f32, (i / 2) as f32);
            let (y0, y1) = (step * k, step * (k + 1.0));
            if i % 2 == 0 { ([-out, (y0 + y1) / 2.0], [-far, y0, -near, y1]) } else { ([w + out, (y0 + y1) / 2.0], [w + near, y0, w + far, y1]) }
        }
    })
}

/// The light from an average of the screen, whose colours come squared so that bright spots count for more.
/// Bright things shine more than their share, as lava and lamps do.
fn glow_of(seen: [f32; 3], tune: &Tune) -> [f32; 3] {
    let [r, g, b] = seen.map(f32::sqrt);
    let l = r * 0.3 + g * 0.6 + b * 0.1;
    let [r, g, b] = [r, g, b].map(|c| (l + (c - l) * (1.0 + 0.7 * part(tune.color))).max(0.0) * (0.45 + 1.1 * l));
    // Yellow light on dark stone looks green, so firelight is pulled towards orange
    let most = r.max(g).max(b).max(0.0001);
    let fire = ((r - b) / most).clamp(0.0, 1.0) * ((r / g.max(0.0001) - 0.75) / 0.25).clamp(0.0, 1.0) * ((g / most - 0.35) / 0.45).clamp(0.0, 1.0);
    [r, g * (1.0 - 0.6 * part(tune.warmth) * fire), b]
}

/// Follows the mouse and the screen, and eases towards the light it sees.
#[cfg(windows)]
fn watch(me: &Light, window: isize, wake: impl Fn()) {
    use std::time::Duration;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsIconic, IsWindowVisible};
    let h = HWND(window as *mut _);
    let mut now = [[0.0f32; 3]; PLACES + 1];
    let mut held = [0.0f32; 2];
    let (mut looked, mut last) = (std::time::Instant::now() - Duration::from_secs(1), std::time::Instant::now());
    loop {
        let lit = me.on.load(Relaxed);
        if !lit { now = [[0.0; 3]; PLACES + 1]; }
        if !lit && !me.frost.is_on() { std::thread::park(); continue; }
        // Nothing to light while the window is hidden
        let mut r = RECT::default();
        if unsafe { !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowRect(h, &mut r).is_err() } { me.frost.forget(); std::thread::sleep(Duration::from_millis(100)); continue; }
        let scale = unsafe { GetDpiForWindow(h) } as f32 / 96.0;
        let (w, t) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        // The screen is looked at only so often, and the easing fills in between, slower the longer the wait
        let wait = 1.0 / me.looks.load(Relaxed) as f32;
        if looked.elapsed().as_secs_f32() >= wait - 0.004 { looked = std::time::Instant::now(); me.catch(); }
        let ease = 1.0 - (-last.elapsed().as_secs_f32() / (wait * 2.5)).exp();
        let glass = me.frost.ease(last.elapsed().as_secs_f32() / (wait * 1.2));
        last = std::time::Instant::now();
        // Frame by frame while something changes, so it glides. Otherwise only as often as there is something to see
        let rest = |busy| std::thread::sleep(if busy { crate::frame() } else { Duration::from_millis(50).min(Duration::from_secs_f32(wait)) });
        if !lit {
            if glass { wake(); }
            rest(glass);
            continue;
        }
        let mut aim = [[0.0f32; 3]; PLACES + 1];
        aim[..PLACES].copy_from_slice(&*me.caught.lock().unwrap());
        // The mouse is a candle, held out over the window
        let mut p = POINT::default();
        let _ = unsafe { GetCursorPos(&mut p) };
        let mouse = [(p.x - r.left) as f32, (p.y - r.top) as f32];
        let past = |v: f32, len: f32| (-v).max(v - len).max(0.0);
        let near = 1.0 - past(mouse[0], w).hypot(past(mouse[1], t)) / (150.0 * scale);
        if near > 0.0 { let tune = *me.tune.lock().unwrap(); aim[PLACES] = tune.mouse_color.map(|c| c as f32 / 255.0 * 0.5 * part(tune.mouse) * near); }

        let mut moved = false;
        for (n, a) in now.iter_mut().flatten().zip(aim.iter().flatten()) {
            // Close enough stays put, so nothing is drawn while nothing changes
            if (a - *n).abs() > 0.008 { *n += (a - *n) * ease; moved = true; }
        }
        let mut lamps: Vec<Lamp> = places(w, t, scale).iter().zip(&now).map(|((at, _), c)| [at[0], at[1], c[0], c[1], c[2]]).collect();
        let c = now[PLACES];
        lamps.push([mouse[0], mouse[1], c[0], c[1], c[2]]);
        let mut old = me.lamps.lock().unwrap();
        let shifted = c[0] > 0.01 && old.last().is_none_or(|o| (o[0] - mouse[0]).abs() + (o[1] - mouse[1]).abs() > 1.0);
        let resized = old.len() != lamps.len() || old.iter().zip(&lamps).take(PLACES).any(|(a, b)| a[..2] != b[..2]);
        let busy = moved || shifted || resized;
        if me.on.load(Relaxed) && busy { *old = lamps; }
        drop(old);
        let busy = busy || glass;
        if busy { wake(); }
        // The pointer is lit apart from the window, and by where it is
        let over = crate::cursor::chosen() && mouse[0] >= 0.0 && mouse[1] >= 0.0 && mouse[0] < w && mouse[1] < t;
        let went = over && mouse != std::mem::replace(&mut held, mouse);
        if over && (busy || went) { crate::cursor::relight(window); }
        rest(busy || went);
    }
}
#[cfg(not(windows))]
fn watch(_: &Light, _: isize, _: impl Fn()) {}

#[cfg(windows)]
mod look {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::*;

    /// Each pixel kept stands for this many across and down.
    const SHRINK: i32 = 8;

    pub struct Seen { px: Vec<u8>, w: i32, h: i32, /// Its corner on the screen, and from the window's corner
        at: [i32; 2], from: [f32; 2], /// The part of it that is on a screen
        real: [f32; 4] }

    /// A small, blurred look at the window's surroundings, `reach` pixels out.
    pub fn around(r: RECT, reach: i32) -> Option<Seen> {
        // From and to whole steps on the screen, so a still scene looks the same from wherever the window is
        let down = |v: i32| v.div_euclid(SHRINK) * SHRINK;
        let (left, top) = (down(r.left - reach), down(r.top - reach));
        let (w, h) = (down(r.right + reach) + SHRINK - left, down(r.bottom + reach) + SHRINK - top);
        let (sw, sh) = (w / SHRINK, h / SHRINK);
        if r.right <= r.left || r.bottom <= r.top { return None; }
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: sw, biHeight: -sh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let (mut bits, mut px) = (std::ptr::null_mut(), None);
            if let Ok(map) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old = SelectObject(dc, map.into());
                SetStretchBltMode(dc, HALFTONE);
                if StretchBlt(dc, 0, 0, sw, sh, Some(screen), left, top, w, h, SRCCOPY).as_bool() {
                    let _ = GdiFlush();
                    px = Some(std::slice::from_raw_parts(bits as *const u8, (sw * sh * 4) as usize).to_vec());
                }
                SelectObject(dc, old);
                let _ = DeleteObject(map.into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut i);
            let s = i.rcMonitor;
            Some(Seen { px: px?, w: sw, h: sh, at: [left, top], from: [(left - r.left) as f32, (top - r.top) as f32], real: [(s.left - r.left) as f32, (s.top - r.top) as f32, (s.right - r.left) as f32, (s.bottom - r.top) as f32] })
        }
    }

    impl Seen {
        pub fn picture(&self) -> super::Picture {
            let px = self.px.chunks_exact(4).map(|p| [p[2], p[1], p[0]].map(|c| c as f32 / 255.0)).collect();
            super::Picture { px, w: self.w, h: self.h, left: self.at[0], top: self.at[1], step: SHRINK }
        }

        /// The average light in a box measured from the window's corner, leaving out what is inside `skip`. Past
        /// the edge of the monitor is dark. None when too little is left to tell.
        pub fn average(&self, [x0, y0, x1, y1]: [f32; 4], skip: [f32; 4]) -> Option<[f32; 3]> {
            let (x0, y0, x1, y1) = (x0.max(self.real[0]), y0.max(self.real[1]), x1.min(self.real[2]), y1.min(self.real[3]));
            if x1 - x0 < SHRINK as f32 || y1 - y0 < SHRINK as f32 { return Some([0.0; 3]); }
            let cut = |v: f32, k: usize, max: i32| (((v - self.from[k]) / SHRINK as f32).round() as i32).clamp(0, max);
            let (a, b, c, d) = (cut(x0, 0, self.w), cut(y0, 1, self.h), cut(x1, 0, self.w), cut(y1, 1, self.h));
            let (mut sum, mut n) = ([0.0f32; 3], 0);
            // From a pixel to the middle of what it stands for
            let mid = |p: i32, k: usize| (p as f32 + 0.5) * SHRINK as f32 + self.from[k];
            for y in b..d { for x in a..c {
                if mid(x, 0) > skip[0] && mid(x, 0) < skip[2] && mid(y, 1) > skip[1] && mid(y, 1) < skip[3] { continue; }
                let i = ((y * self.w + x) * 4) as usize;
                for (k, s) in sum.iter_mut().enumerate() { *s += (self.px[i + 2 - k] as f32 / 255.0).powi(2); }
                n += 1;
            } }
            (n * 5 >= (c - a) * (d - b) && n > 0).then(|| sum.map(|s| s / n as f32))
        }
    }
}

#[cfg(test)]
#[test]
fn lamps_go_all_the_way_round() {
    let all = places(490.0, 700.0, 1.0);
    for (at, [x0, y0, x1, y1]) in all {
        assert!(x1 > x0 && y1 > y0);
        assert!(at[0] < 0.0 || at[0] > 490.0 || at[1] < 0.0 || at[1] > 700.0, "outside the window");
        assert!(x1 <= -NEAR || y1 <= -NEAR || x0 >= 490.0 + NEAR || y0 >= 700.0 + NEAR, "clear of the window and its shadow");
    }
    let side = |f: fn(&[f32; 2]) -> bool| all.iter().filter(|(at, _)| f(at)).count();
    assert_eq!([side(|p| p[1] < 0.0), side(|p| p[1] > 700.0), side(|p| p[0] < 0.0), side(|p| p[0] > 490.0)], [ACROSS, ACROSS, DOWN, DOWN]);
    let mut tune = Tune::default();
    assert_eq!(glow_of([0.0; 3], &tune), [0.0; 3]);
    let ice = glow_of([0.05, 0.2, 0.6], &tune);
    let fire = glow_of([0.8, 0.7, 0.1], &tune);
    tune.warmth = 0;
    assert!(glow_of([0.8, 0.7, 0.1], &tune)[1] > fire[1], "warmth takes green from fire");
    assert_eq!(glow_of([0.05, 0.2, 0.6], &tune), ice, "and leaves ice alone");
    assert!(fire[0] > fire[1] && fire[1] > fire[2]);
}

#[cfg(test)]
#[test]
fn old_or_partial_light_settings_still_load() {
    let s: crate::settings::Settings = serde_json::from_str("{}").unwrap();
    assert!(!s.light && s.tune == Tune::default());
    let s: crate::settings::Settings = serde_json::from_str(r#"{"light":true,"tune":{"glow":250}}"#).unwrap();
    assert!(s.light && s.tune == Tune { glow: 250, ..Tune::default() });
}

#[cfg(test)]
#[test]
fn sliders_move_and_ask_to_be_saved_once() {
    use egui::{Event, PointerButton, pos2};
    let (ctx, mut tune, mut saves) = (egui::Context::default(), Tune::default(), 0);
    let mut frame = |events: Vec<Event>| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(490.0, 700.0))), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| { egui::CentralPanel::default().show(ctx, |ui| saves += tune.controls(ui) as u32); });
        (tune, saves)
    };
    let press = |x: f32, pressed| Event::PointerButton { pos: pos2(x, 20.0), button: PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(vec![]);
    frame(vec![]);
    frame(vec![Event::PointerMoved(pos2(120.0, 20.0))]);
    frame(vec![press(120.0, true)]);
    for x in 13..18 { frame(vec![Event::PointerMoved(pos2(x as f32 * 10.0, 20.0))]); }
    let (held, asked) = frame(vec![]);
    assert!(held.glow > 100 && asked == 0, "it moves at once: {held:?}, asked {asked}");
    let (after, asked) = frame(vec![press(170.0, false)]);
    frame(vec![]);
    assert_eq!((after, asked), (Tune { glow: held.glow, ..Tune::default() }, 1), "only that one moves, saved when let go of");
}
