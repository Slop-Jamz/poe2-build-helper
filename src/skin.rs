//! How the window looks: the plain original, or worn bronze or gold over dark stone. All of the art is worked out
//! here when the skin is chosen, so there are no picture files and nothing is taken from any game.
use crate::app::{CARD, DIM, GOLD, TEXT};
use crate::light::Light;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Response, RichText, Shape, Stroke, TextureHandle, Ui, WidgetText, pos2, vec2};
use std::sync::Arc;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Skin { Exile, Emerald, Original }

impl Skin {
    pub const ALL: [(Skin, &str, &str); 3] = [(Skin::Exile, "exile", "Worn bronze"), (Skin::Emerald, "unearthed", "Unearthed gold"), (Skin::Original, "original", "Original")];
    /// A name this version doesn't know gets the usual skin.
    pub fn named(id: &str) -> Skin { Skin::ALL.iter().find(|s| s.1 == id).map_or(Skin::Exile, |s| s.0) }
    /// Whether it is made of metal and stone, which take light.
    pub fn worn(self) -> bool { self != Skin::Original }
    /// The panel's first size.
    pub fn size(self) -> [f32; 2] { if self.worn() { [490.0, 700.0] } else { [460.0, 660.0] } }
}

/// The art of a worn skin. The original has none.
struct Look { skin: Skin, stone: Relief, frame: Nine, thin: Nine, crest: Relief, light: Option<Arc<Light>> }

/// A picture, and which way each point of it faces, with how much it shines.
struct Relief { art: TextureHandle, bumps: TextureHandle }

/// A picture whose corners stay as they are and whose edges repeat.
struct Nine { art: Relief, corner: f32, middle: f32 }

#[derive(Clone, Copy)]
enum Tone { Rest, Hover, Down, Chosen, Off, Card, Mine }

fn slot() -> egui::Id { egui::Id::new("look") }
fn look(ctx: &egui::Context) -> Option<Arc<Look>> { ctx.data(|d| d.get_temp::<Option<Arc<Look>>>(slot())).flatten() }

/// Whether the skin is the gold one with emeralds, not the bronze one with rubies.
fn golden(ctx: &egui::Context) -> bool { look(ctx).is_some_and(|l| l.skin == Skin::Emerald) }
/// Whether the blur is on. Then all inside the frame is flat and smooth, as in the original skin.
fn glassy(ctx: &egui::Context) -> bool { Light::of(ctx).is_some_and(|l| l.frost.is_on()) }
/// The worn look for what is inside the frame.
fn inside(ctx: &egui::Context) -> Option<Arc<Look>> { look(ctx).filter(|_| !glassy(ctx)) }

/// False if the chosen font can't be used, so the skin's own is.
pub fn wear(ctx: &egui::Context, skin: Skin, font: &str) -> bool {
    let look = skin.worn().then(|| Arc::new(Look::new(ctx, skin)));
    ctx.data_mut(|d| d.insert_temp(slot(), look));
    ctx.set_theme(egui::Theme::Dark);
    let own = if font.is_empty() { None } else { own_font(font) };
    let ok = font.is_empty() || own.is_some();
    ctx.set_fonts(fonts(skin, own));
    dress(ctx, skin, glassy(ctx));
    ok
}

fn dressed() -> egui::Id { egui::Id::new("dressed") }

/// The colors and sizes egui draws with.
fn dress(ctx: &egui::Context, skin: Skin, glassy: bool) {
    ctx.data_mut(|d| d.insert_temp(dressed(), glassy));
    ctx.all_styles_mut(|s| {
        *s = egui::Style { visuals: egui::Visuals::dark(), ..Default::default() };
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.panel_fill = Color32::TRANSPARENT;
        s.visuals.selection.bg_fill = Color32::from_rgb(92, 72, 34);
        s.visuals.selection.stroke.color = TEXT;
        s.visuals.extreme_bg_color = Color32::from_rgb(12, 11, 10);
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(9.0, 4.0);
        for f in s.text_styles.values_mut() { f.size += 1.0; }
        if skin == Skin::Original { return; }

        // For the bronze skin, and for the gold one
        let gold = skin == Skin::Emerald;
        let c = |a: [u8; 3], b: [u8; 3]| { let [r, g, b] = if gold { b } else { a }; Color32::from_rgb(r, g, b) };
        let bronze = c([96, 76, 46], [124, 92, 34]);
        for f in s.text_styles.values_mut() { f.size += 1.0; }
        s.spacing.button_padding = vec2(11.0, 4.0);
        s.spacing.interact_size.y = 27.0;
        s.spacing.scroll = egui::style::ScrollStyle { bar_width: 7.0, ..egui::style::ScrollStyle::solid() };
        if glassy { return; }
        let v = &mut s.visuals;
        v.selection.bg_fill = c([98, 34, 22], [18, 76, 48]);
        v.extreme_bg_color = Color32::from_rgba_unmultiplied(5, 4, 4, 215);
        v.faint_bg_color = Color32::from_rgba_unmultiplied(190, 150, 90, 12);
        v.hyperlink_color = Color32::from_rgb(222, 164, 88);
        v.window_fill = Color32::from_rgb(20, 17, 14);
        v.window_stroke = Stroke::new(1.0_f32, bronze);
        v.window_corner_radius = 2.into();
        v.menu_corner_radius = 2.into();
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c([66, 53, 34], [84, 63, 26]));
        for (w, fill, line) in [
            (&mut v.widgets.inactive, c([74, 58, 36], [84, 62, 24]), bronze),
            (&mut v.widgets.hovered, c([120, 94, 56], [142, 106, 40]), GOLD),
            (&mut v.widgets.active, c([146, 112, 64], [170, 128, 50]), GOLD),
            (&mut v.widgets.open, c([74, 58, 36], [84, 62, 24]), GOLD),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = Color32::TRANSPARENT;
            w.bg_stroke = Stroke::new(1.0_f32, line);
            w.corner_radius = 1.into();
            w.expansion = 0.0;
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(200, 150, 80, 34);
    });
}

/// Palatino comes with Windows. Without it the usual lettering stays.
fn fonts(skin: Skin, own: Option<egui::FontData>) -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default()).join("Fonts");
    let mut title = f.families[&egui::FontFamily::Proportional].clone();
    if skin.worn() {
        for (name, file) in [("body", "pala.ttf"), ("title", "palab.ttf")] {
            let Ok(data) = std::fs::read(dir.join(file)) else { continue };
            f.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(data).tweak(egui::FontTweak { y_offset_factor: 0.12, ..Default::default() })));
            if name == "body" { f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, name.into()); } else { title.insert(0, name.into()); }
        }
    }
    if let Some(own) = own {
        // First, so the others only fill in letters it doesn't have
        f.font_data.insert("own".into(), Arc::new(own));
        f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "own".into());
        title.insert(0, "own".into());
    }
    f.families.insert(title_family(), title);
    f
}

/// Fonts that come with the program, as the setting's value, the name and the file. The star keeps them
/// apart from the player's files, which can't have one in their names.
pub const BUILT_IN: [(&str, &str, &[u8]); 1] = [("*thornwrought", "Thornwrought", include_bytes!("../fonts/thornwrought.ttf"))];

/// Where the player's own fonts go. They stay on this computer: many may be used but not passed on.
pub fn font_folder() -> std::path::PathBuf { crate::settings::dir().join("fonts") }

/// The files in it, and what to call them.
pub fn own_fonts() -> Vec<(String, String)> {
    let mut all: Vec<_> = std::fs::read_dir(font_folder()).into_iter().flatten().flatten().filter_map(|f| {
        let file = f.file_name().into_string().ok()?;
        let end = file.rsplit_once('.')?.1.to_lowercase();
        matches!(end.as_str(), "ttf" | "otf").then(|| (font_name(&file), file))
    }).map(|(name, file)| (file, name)).collect();
    all.sort_by_key(|f| f.1.to_lowercase());
    all
}

/// "ErodedMotta.ttf" is Eroded Motta.
pub fn font_name(file: &str) -> String {
    if let Some(b) = BUILT_IN.iter().find(|b| b.0 == file) { return b.1.into(); }
    let mut out = String::new();
    for c in file.rsplit_once('.').map_or(file, |f| f.0).chars() {
        if c.is_uppercase() && out.ends_with(char::is_lowercase) { out.push(' '); }
        out.push(if c == '_' || c == '-' { ' ' } else { c });
    }
    out
}

fn own_font(file: &str) -> Option<egui::FontData> {
    if let Some(b) = BUILT_IN.iter().find(|b| b.0 == file) { return usable(b.2.to_vec()); }
    // Only a name, never a way out of the folder
    if file.contains(['/', '\\', ':']) { return None; }
    usable(std::fs::read(font_folder().join(file)).ok()?)
}

/// egui stops the program over a file that isn't a font, so that is checked first.
fn usable(data: Vec<u8>) -> Option<egui::FontData> {
    use ab_glyph::Font;
    let f = ab_glyph::FontRef::try_from_slice(&data).ok()?;
    let em = f.units_per_em().filter(|u| (16.0..=16384.0).contains(u))?;
    // Capitals go in the middle of a line, wherever the font itself puts them
    let tall = f.outline(f.glyph_id('H')).map_or(em * 0.7, |o| o.bounds.height().abs());
    let y_offset_factor = ((tall - f.ascent_unscaled() - f.descent_unscaled()) / 2.0 / em).clamp(-0.5, 0.5);
    Some(egui::FontData::from_owned(data).tweak(egui::FontTweak { y_offset_factor, ..Default::default() }))
}

fn title_family() -> egui::FontFamily { egui::FontFamily::Name("title".into()) }

// ---- The window ----

/// The room between the panel's edge and what is in it.
pub fn margin(ctx: &egui::Context) -> egui::Margin {
    if look(ctx).is_some() { egui::Margin { left: 19, right: 19, top: 25, bottom: 19 } } else { 12.into() }
}

fn behind(ctx: &egui::Context) -> Painter { ctx.layer_painter(egui::LayerId::background()) }

/// What lies under everything else.
pub fn back(ctx: &egui::Context) {
    let (p, panel) = (behind(ctx), ctx.content_rect());
    let (look, glassy) = (look(ctx), glassy(ctx));
    if ctx.data(|d| d.get_temp::<bool>(dressed())) != Some(glassy) { dress(ctx, look.as_ref().map_or(Skin::Original, |l| l.skin), glassy); }
    if let Some(light) = Light::of(ctx) { light.begin(); }
    let l = match look {
        Some(l) if !glassy => l,
        look => {
            // The worn frame has its own edge, and square corners
            let (round, line) = if look.is_some() { (0.0, 0.0) } else { (6.0, 1.0_f32) };
            p.rect(panel, round, Color32::from_rgba_premultiplied(18, 16, 14, 238), Stroke::new(line, Color32::from_rgb(84, 68, 40)), egui::StrokeKind::Inside);
            if let Some(light) = Light::of(ctx) {
                let mut all = Mesh::default();
                all.add_colored_rect(panel.shrink(line), Color32::WHITE);
                p.add(crate::frost::over(&light, &all, round));
            }
            return;
        }
    };
    // Darker towards the edges, warmer near the top
    let stone = l.slab(panel, 58.0, |x, y| {
        let edge = if x == 0.0 || x == 1.0 || y == 0.0 || y == 1.0 { 0.28 } else { 1.0 };
        let warm = 1.0 - y;
        Color32::from_rgba_premultiplied((edge * (66.0 + 26.0 * warm)) as u8, (edge * (58.0 + 14.0 * warm)) as u8, (edge * (50.0 + 6.0 * warm)) as u8, 255)
    });
    p.add(l.lit(stone, &l.stone, 0.75));
}

/// The frame, over the edges of what is in the panel.
pub fn front(ctx: &egui::Context) {
    let Some(l) = look(ctx) else { return };
    let (p, panel) = (behind(ctx), ctx.content_rect());
    if let Some(light) = &l.light {
        let mut all = Mesh::with_texture(l.stone.art.id());
        all.add_rect_with_uv(panel, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        p.add(light.on(&all, &l.stone.bumps, 0.0));
    }
    p.add(l.lit(l.frame.around(panel, Color32::WHITE), &l.frame.art, 1.5));
    let r = Rect::from_min_size(pos2(panel.center().x - 54.0, panel.top()), vec2(108.0, 27.0));
    let mut crest = Mesh::with_texture(l.crest.art.id());
    crest.add_rect_with_uv(r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    p.add(l.lit(crest, &l.crest, 1.5));
}

pub fn title(ui: &mut Ui, text: &str) {
    let worn = inside(ui.ctx()).is_some();
    let t = RichText::new(text).color(GOLD).strong().size(if worn { 20.0 } else { 17.0 });
    if !worn { ui.add(egui::Label::new(t).selectable(false)); return; }
    let under = ui.painter().add(Shape::Noop);
    let font = egui::FontId::new(20.0, title_family());
    let r = ui.add(egui::Label::new(t.family(title_family())).selectable(false));
    let dark = ui.painter().layout_no_wrap(text.into(), font, Color32::BLACK);
    ui.painter().set(under, egui::epaint::TextShape::new(r.rect.min + vec2(1.0, 2.0), dark, Color32::BLACK).with_override_text_color(Color32::BLACK));
}

pub fn heading(ui: &mut Ui, t: &str) {
    if inside(ui.ctx()).is_none() { ui.label(RichText::new(t).color(GOLD).strong().size(16.0)); return; }
    let r = ui.label(RichText::new(t).color(GOLD).family(title_family()).size(18.0)).rect;
    let (from, to, y) = (r.right() + 12.0, ui.max_rect().right(), r.center().y + 1.0);
    if to - from > 24.0 { stud(ui.painter(), pos2(from, y), 3.5); fade(ui.painter(), from + 6.0, to, y); }
}

/// A line that wears away towards `to`.
fn fade(p: &Painter, from: f32, to: f32, y: f32) {
    let metal = if golden(p.ctx()) { Color32::from_rgb(172, 128, 48) } else { Color32::from_rgb(150, 118, 70) };
    for (dy, c) in [(0.0, metal), (1.0, Color32::from_black_alpha(200))] {
        let mut m = Mesh::default();
        for (x, c) in [(from, c), (to, Color32::TRANSPARENT)] { m.colored_vertex(pos2(x, y + dy), c); m.colored_vertex(pos2(x, y + dy + 1.0), c); }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        p.add(m);
    }
}

fn stud(p: &Painter, c: Pos2, r: f32) {
    let d = |r: f32| vec![c - vec2(0.0, r), c + vec2(r, 0.0), c + vec2(0.0, r), c - vec2(r, 0.0)];
    let (rim, gem) = if golden(p.ctx()) { (Color32::from_rgb(186, 138, 52), Color32::from_rgb(22, 140, 84)) } else { (Color32::from_rgb(158, 124, 74), Color32::from_rgb(150, 38, 24)) };
    p.add(Shape::convex_polygon(d(r + 1.0), Color32::from_rgb(20, 14, 9), Stroke::new(1.0_f32, rim)));
    p.add(Shape::convex_polygon(d(r - 1.5), gem, Stroke::NONE));
}

// ---- What is in it ----

/// The program's own buttons and boxes, in whichever skin is worn.
pub trait Worn {
    fn act(&mut self, text: impl Into<WidgetText>) -> Response;
    fn act_small(&mut self, text: impl Into<WidgetText>) -> Response;
    fn act_if(&mut self, on: bool, text: impl Into<WidgetText>) -> Response;
    /// One of a row, of which one is chosen.
    fn tab<T: PartialEq>(&mut self, now: &mut T, this: T, text: impl Into<WidgetText>) -> Response;
    fn field(&mut self, edit: egui::TextEdit) -> Response;
    fn pick(&mut self, list: egui::ComboBox, add: impl FnOnce(&mut Ui)) -> Response;
    fn rule(&mut self);
}

impl Worn for Ui {
    fn act(&mut self, text: impl Into<WidgetText>) -> Response { self.act_if(true, text) }
    fn act_if(&mut self, on: bool, text: impl Into<WidgetText>) -> Response { press(self, on, false, egui::Button::new(text.into())) }
    fn act_small(&mut self, text: impl Into<WidgetText>) -> Response {
        let b = egui::Button::new(text.into()).small();
        if inside(self.ctx()).is_none() { return self.add(b); }
        press(self, true, false, b.min_size(vec2(0.0, 22.0)))
    }

    fn tab<T: PartialEq>(&mut self, now: &mut T, this: T, text: impl Into<WidgetText>) -> Response {
        if inside(self.ctx()).is_none() { return self.selectable_value(now, this, text.into()); }
        let on = *now == this;
        let text = text.into().color(if on { Color32::from_rgb(250, 222, 166) } else { DIM });
        let mut r = press(self, true, on, egui::Button::new(text));
        if r.clicked() && !on { *now = this; r.mark_changed(); }
        r
    }

    fn field(&mut self, edit: egui::TextEdit) -> Response {
        let Some(l) = inside(self.ctx()) else { return self.add(edit) };
        let r = self.add(edit.margin(egui::Margin::symmetric(8, 5)));
        let p = self.painter();
        // Sunk into the stone
        let mut m = Mesh::default();
        let top = r.rect.shrink(2.0);
        for (y, c) in [(top.top(), Color32::from_black_alpha(190)), (top.top() + 7.0, Color32::TRANSPARENT)] { m.colored_vertex(pos2(top.left(), y), c); m.colored_vertex(pos2(top.right(), y), c); }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        p.add(m);
        p.add(l.lit(l.thin.around(r.rect, if r.has_focus() { Color32::WHITE } else { Color32::from_gray(135) }), &l.thin.art, 1.3));
        r
    }

    fn pick(&mut self, list: egui::ComboBox, add: impl FnOnce(&mut Ui)) -> Response {
        let under = self.painter().add(Shape::Noop);
        let r = list.show_ui(self, add).response;
        if let Some(l) = inside(self.ctx()) { self.painter().set(under, l.plate(r.rect, if r.hovered() { Tone::Hover } else { Tone::Rest })); }
        r
    }

    fn rule(&mut self) {
        if inside(self.ctx()).is_none() { self.separator(); return; }
        let (r, _) = self.allocate_exact_size(vec2(self.available_width(), 11.0), egui::Sense::hover());
        let c = r.center();
        fade(self.painter(), c.x - 9.0, r.left(), c.y);
        fade(self.painter(), c.x + 9.0, r.right(), c.y);
        stud(self.painter(), c, 4.0);
    }
}

fn press(ui: &mut Ui, on: bool, chosen: bool, b: egui::Button) -> Response {
    let Some(l) = inside(ui.ctx()) else { return ui.add_enabled(on, b) };
    let under = ui.painter().add(Shape::Noop);
    let r = ui.add_enabled(on, b.fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
    let tone = if !on { Tone::Off } else if chosen { Tone::Chosen } else if r.is_pointer_button_down_on() { Tone::Down } else if r.hovered() { Tone::Hover } else { Tone::Rest };
    ui.painter().set(under, l.plate(r.rect, tone));
    r
}

/// `mine` is for what the player said.
pub fn card(ui: &mut Ui, mine: bool, add: impl FnOnce(&mut Ui)) {
    let fill = |ui: &mut Ui| { ui.set_width(ui.available_width()); add(ui) };
    let Some(l) = inside(ui.ctx()) else {
        egui::Frame::new().fill(if mine { Color32::from_rgb(58, 46, 24) } else { CARD }).corner_radius(4).inner_margin(8).show(ui, fill);
        return;
    };
    let under = ui.painter().add(Shape::Noop);
    let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, fill).response.rect;
    ui.painter().set(under, l.plate(r, if mine { Tone::Mine } else { Tone::Card }));
}

impl Look {
    fn new(ctx: &egui::Context, skin: Skin) -> Look {
        let gold = skin == Skin::Emerald;
        let load = |name: &str, Art { size, px, bumps }: Art, wrap_mode| {
            let o = egui::TextureOptions { wrap_mode, mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            Relief { art: ctx.load_texture(name, egui::ColorImage::new(size, px), o), bumps: ctx.load_texture(format!("{name} bumps"), egui::ColorImage::new(size, bumps), o) }
        };
        let edge = egui::TextureWrapMode::ClampToEdge;
        Look {
            skin,
            stone: load("stone", stone(), egui::TextureWrapMode::Repeat),
            // Drawn larger than it is shown
            frame: Nine { art: load("frame", frame(gold), edge), corner: 48.0, middle: 48.0 },
            thin: Nine { art: load("thin", thin(gold), edge), corner: 8.0, middle: 32.0 },
            crest: load("crest", crest(gold), edge),
            light: Light::of(ctx),
        }
    }

    /// With the light that falls on it, if there is any.
    fn lit(&self, mesh: Mesh, of: &Relief, gain: f32) -> Shape {
        let light = self.light.as_ref().map_or(Shape::Noop, |l| l.on(&mesh, &of.bumps, gain));
        Shape::Vec(vec![Shape::mesh(mesh), light])
    }

    fn slab(&self, r: Rect, rim: f32, tint: impl Fn(f32, f32) -> Color32) -> Mesh { sheet(self.stone.art.id(), r, rim, tint) }

    fn plate(&self, r: Rect, tone: Tone) -> Shape {
        // Top, bottom, and how bright the metal is
        let gold = self.skin == Skin::Emerald;
        let ([a, b], metal) = match tone {
            Tone::Rest if gold => ([[112, 90, 54], [50, 40, 24]], 175),
            Tone::Hover if gold => ([[164, 126, 64], [78, 58, 28]], 255),
            Tone::Chosen if gold => ([[34, 128, 80], [12, 50, 32]], 255),
            Tone::Rest => ([[112, 92, 68], [50, 41, 32]], 175),
            Tone::Hover => ([[160, 124, 80], [76, 58, 38]], 255),
            Tone::Down => ([[40, 32, 25], [84, 66, 46]], 215),
            Tone::Chosen => ([[172, 50, 30], [70, 20, 14]], 255),
            Tone::Off => ([[52, 46, 40], [34, 30, 26]], 90),
            Tone::Card => ([[46, 40, 34], [34, 29, 25]], 120),
            Tone::Mine => ([[98, 66, 36], [58, 38, 22]], 170),
        };
        let r2 = r.shrink(1.5);
        let fill = self.slab(r2, 6.0, |_, y| { let c = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * y) as u8; Color32::from_rgb(c(0), c(1), c(2)) });
        Shape::Vec(vec![self.lit(fill, &self.stone, 0.70), self.lit(self.thin.around(r, Color32::from_gray(metal)), &self.thin.art, 1.3)])
    }
}

/// A picture that repeats, tinted by where on it each point is. `rim` is how far in from the edge the edge's tint reaches.
fn sheet(of: egui::TextureId, r: Rect, rim: f32, tint: impl Fn(f32, f32) -> Color32) -> Mesh {
    let mut m = Mesh::with_texture(of);
    let cuts = |len: f32| { let e = rim.min(len / 2.0) / len.max(1.0); [0.0, e, 1.0 - e, 1.0] };
    for y in cuts(r.height()) {
        for x in cuts(r.width()) {
            let at = r.min + r.size() * vec2(x, y);
            m.vertices.push(egui::epaint::Vertex { pos: at, uv: (at.to_vec2() / 512.0).to_pos2(), color: tint(x, y) });
        }
    }
    for y in 0..3 { for x in 0..3 { let i = y * 4 + x; m.add_triangle(i, i + 1, i + 4); m.add_triangle(i + 1, i + 4, i + 5); } }
    m
}

/// The pages of the journal, in every skin.
pub const INK: Color32 = Color32::from_rgb(46, 30, 18);
pub const FADED: Color32 = Color32::from_rgb(104, 76, 48);
pub const RED_INK: Color32 = Color32::from_rgb(122, 30, 18);
/// Words that open a card, on paper and on stone.
pub const BLUE_INK: Color32 = Color32::from_rgb(22, 66, 168);
pub const BLUE: Color32 = Color32::from_rgb(112, 174, 255);

/// Old paper with worn, darkened edges and the shadow it throws.
pub fn page(ctx: &egui::Context, r: Rect) -> Shape {
    let id = egui::Id::new("paper");
    let art = ctx.data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let o = egui::TextureOptions { wrap_mode: egui::TextureWrapMode::Repeat, ..egui::TextureOptions::LINEAR };
        let t = ctx.load_texture("paper", egui::ColorImage::new([512, 512], paper()), o);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let shadow = egui::Shadow { offset: [2, 4], blur: 14, spread: 1, color: Color32::from_black_alpha(170) }.as_shape(r, 2.0);
    let leaf = sheet(art.id(), r, 26.0, |x, y| if x == 0.0 || x == 1.0 || y == 0.0 || y == 1.0 { Color32::from_rgb(168, 134, 92) } else { Color32::WHITE });
    let line = |by: f32, a: u8| Shape::rect_stroke(r.shrink(by), 0.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(84, 52, 26, a)), egui::StrokeKind::Inside);
    Shape::Vec(vec![shadow.into(), Shape::mesh(leaf), line(0.0, 255), line(5.0, 120), line(7.0, 70)])
}

/// Text in one color and links in another. A color set for all text would hide the links.
pub fn plain_links(ui: &mut Ui, text: Color32, link: Color32) {
    let v = ui.visuals_mut();
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke.color = text;
    v.hyperlink_color = link;
}

/// Ink for everything written inside.
pub fn inked(ui: &mut Ui) {
    plain_links(ui, INK, BLUE_INK);
    ui.spacing_mut().scroll.bar_width = 5.0;
    let v = ui.visuals_mut();
    v.selection.bg_fill = Color32::from_rgb(196, 160, 104);
    v.selection.stroke.color = INK;
    v.text_cursor.stroke.color = INK;
    v.extreme_bg_color = Color32::from_rgb(120, 92, 58);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.fg_stroke.color = INK;
        w.bg_stroke = Stroke::new(1.0_f32, FADED);
        w.bg_fill = Color32::from_rgb(128, 96, 58);
        w.weak_bg_fill = Color32::from_rgba_unmultiplied(120, 80, 40, 36);
    }
    v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(120, 80, 40, 90);
}

/// A place to write on paper.
pub fn jotted(ui: &mut Ui, edit: egui::TextEdit, hint: &str) -> Response {
    ui.add(edit.hint_text(RichText::new(hint).color(FADED)).text_color(INK).background_color(Color32::from_rgba_unmultiplied(120, 80, 40, 30)).margin(egui::Margin::symmetric(6, 4)))
}

/// A heading on paper.
pub fn written(ui: &mut Ui, t: &str, size: f32) -> Response { ui.label(RichText::new(t).color(RED_INK).family(title_family()).size(size)) }

/// A line drawn by hand, thinning at both ends.
pub fn penned(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0), egui::Sense::hover());
    let mut m = Mesh::default();
    for (x, h) in [(r.left(), 0.2), (r.center().x, 0.9), (r.right(), 0.2)] { for s in [-1.0, 1.0] { m.colored_vertex(pos2(x, r.center().y + h * s), FADED); } }
    for i in [0, 1, 2, 3] { m.add_triangle(i, i + 1, i + 2); }
    ui.painter().add(m);
}

/// Where the pieces of an edge go, and which part of the picture each shows. The repeats stretch a little
/// so that a whole number of them fits.
fn pieces(len: f32, corner: f32, middle: f32) -> Vec<[f32; 4]> {
    let c = corner.min(len / 2.0);
    let all = corner * 2.0 + middle;
    let n = ((len - c * 2.0) / middle).round().max(1.0);
    let each = (len - c * 2.0) / n;
    let mut out = vec![[0.0, c, 0.0, c / all]];
    for i in 0..n as usize { out.push([c + each * i as f32, c + each * (i + 1) as f32, corner / all, (corner + middle) / all]); }
    out.push([len - c, len, 1.0 - c / all, 1.0]);
    out
}

impl Nine {
    fn around(&self, r: Rect, tint: Color32) -> Mesh {
        let mut m = Mesh::with_texture(self.art.art.id());
        let (xs, ys) = (pieces(r.width(), self.corner, self.middle), pieces(r.height(), self.corner, self.middle));
        for (j, y) in ys.iter().enumerate() {
            for (i, x) in xs.iter().enumerate() {
                // The middle is empty
                if i > 0 && i + 1 < xs.len() && j > 0 && j + 1 < ys.len() { continue; }
                m.add_rect_with_uv(Rect::from_min_max(r.min + vec2(x[0], y[0]), r.min + vec2(x[1], y[1])), Rect::from_min_max(pos2(x[2], y[2]), pos2(x[3], y[3])), tint);
            }
        }
        m
    }
}

// ---- The art ----

struct Art { size: [usize; 2], px: Vec<Color32>, bumps: Vec<Color32> }

/// A slope, right and down, and a shine from 0 to 1, as a pixel of a bump map.
fn bump(gx: f32, gy: f32, shine: f32) -> Color32 {
    let n = (gx * gx + gy * gy + 1.0).sqrt();
    Color32::from_rgb((127.5 - gx / n * 127.5).round() as u8, (127.5 - gy / n * 127.5).round() as u8, (shine.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Marks how much of a pixel of a bump map is an emerald, which keeps a light of its own in the dark.
fn hold(b: Color32, gem: f32) -> Color32 { Color32::from_rgba_premultiplied(b.r(), b.g(), b.b(), 255 - (gem * 255.0) as u8) }

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Smooth noise from 0 to 1 that repeats every `n` cells.
fn noise(x: f32, y: f32, n: i32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - i), s(y - j));
    let at = |a: i32, b: i32| hash((i as i32 + a).rem_euclid(n), (j as i32 + b).rem_euclid(n), seed);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}

/// Layers of noise. `x` and `y` repeat every 1.
pub fn rough(x: f32, y: f32, cells: i32, layers: u32, seed: u32) -> f32 {
    let (mut sum, mut size, mut all) = (0.0, 1.0, 0.0);
    for l in 0..layers {
        let n = cells << l;
        sum += size * noise(x * n as f32, y * n as f32, n, seed + l);
        all += size;
        size *= 0.55;
    }
    sum / all
}

pub fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn ridge(x: f32, at: f32, wide: f32) -> f32 { (1.0 - ((x - at) / wide).powi(2)).max(0.0).sqrt() }

/// Pitted stone with cracks and scratches, light enough to be tinted.
fn stone() -> Art {
    const N: usize = 512;
    let at = |i: usize| ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
    let mut h: Vec<f32> = (0..N * N).map(|i| {
        let (x, y) = at(i);
        let bend = rough(x, y, 6, 3, 40) * 0.12;
        let crack = 1.0 - (rough(x + bend, y + bend, 4, 3, 7) - 0.5).abs() * 2.0;
        rough(x, y, 5, 6, 1) * 1.5 + rough(x, y, 64, 2, 21) * 0.30 - step(0.984, 1.0, crack) * 0.24
    }).collect();
    for k in 0..90 {
        let r = |n: i32| hash(k, n, 99);
        let (mut x, mut y, turn) = (r(0) * N as f32, r(1) * N as f32, r(2) * 1.2 - 0.9);
        let len = 14.0 + r(3) * 70.0;
        for s in 0..len as usize {
            let fall = 1.0 - (s as f32 / len * 2.0 - 1.0).abs();
            h[(y as usize % N) * N + x as usize % N] -= 0.16 * r(4) * fall;
            x = (x + turn.cos()).rem_euclid(N as f32);
            y = (y + turn.sin()).rem_euclid(N as f32);
        }
    }
    let (px, bumps) = (0..N * N).map(|i| {
        let (x, y) = (i % N, i / N);
        let near = |a: usize, b: usize| h[(b % N) * N + a % N];
        let (gx, gy) = (near(x + 1, y) - near(x + N - 1, y), near(x, y + 1) - near(x, y + N - 1));
        let slope = gx + gy;
        let v = (0.02 + h[i] * 0.44 + slope * 0.55).clamp(0.05, 1.0);
        let (u, w) = at(i);
        let rust = step(0.52, 0.72, rough(u, w, 7, 4, 60)) * 0.16;
        let c = |k: f32| (v * k * 255.0) as u8;
        (Color32::from_rgb(c(1.0), c(0.96 - rust), c(0.90 - rust * 1.7)), bump(gx * 3.2, gy * 3.2, 0.10))
    }).unzip();
    Art { size: [N, N], px, bumps }
}

/// Paper that has yellowed unevenly, with its fibers and a few old stains.
fn paper() -> Vec<Color32> {
    const N: usize = 512;
    (0..N * N).map(|i| {
        let (x, y) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
        let age = rough(x, y, 4, 5, 301) - 0.5;
        let fiber = rough(x, y, 128, 2, 307) - 0.5;
        // A stain is darkest at its rim
        let s = rough(x, y, 3, 3, 311);
        let stain = step(0.60, 0.64, s) * 0.05 + (1.0 - ((s - 0.625) / 0.02).abs()).max(0.0) * 0.05;
        let v = 0.97 + age * 0.20 + fiber * 0.09 - stain;
        let c = |k: f32, warm: f32| ((k * v + age * warm).clamp(0.0, 1.0) * 255.0) as u8;
        Color32::from_rgb(c(0.86, 0.0), c(0.76, 0.03), c(0.575, 0.10))
    }).collect()
}

/// How high the metal stands at a point, how solid it is there, and how much of it is a gem.
#[derive(Clone, Copy, Default)]
struct Point { high: f32, solid: f32, gem: f32 }

impl Point {
    /// `d` is how far inside the shape's edge the point is.
    fn over(&mut self, d: f32, high: f32) {
        let solid = (d * 2.0 + 0.5).clamp(0.0, 1.0);
        if solid > 0.0 { self.high = self.high.max(high * solid); self.solid = self.solid.max(solid); }
    }
    fn ring(&mut self, x: f32, y: f32, r: f32, wide: f32, high: f32) {
        let d = ((x * x + y * y).sqrt() - r).abs();
        self.over(wide - d, high * (0.45 + 0.55 * ridge(d, 0.0, wide)));
    }
    /// A leaf from `x` = 0 to `len`, widest at its foot.
    fn leaf(&mut self, x: f32, y: f32, len: f32, wide: f32) {
        if x < 0.0 || x > len { return; }
        let w = wide * (1.0 - x / len).powf(0.7);
        self.over(w - y.abs(), 0.5 + 0.5 * (1.0 - y.abs() / w.max(0.1)));
    }
    /// A leaf with a rib and veins.
    fn veined(&mut self, x: f32, y: f32, len: f32, wide: f32) {
        if x < 0.0 || x > len { return; }
        let w = wide * (std::f32::consts::PI * (x / len).powf(0.75)).sin().max(0.0).powf(0.8);
        let vein = ((x - y.abs() * 0.9) / 3.6).rem_euclid(1.0) - 0.5;
        self.over(w - y.abs(), 0.45 + 0.45 * (1.0 - y.abs() / w.max(0.1)) + 0.25 * ridge(vein, 0.0, 0.5) - 0.35 * ridge(y, 0.0, 0.6));
    }
    /// A diamond with a gem set in it, whose top is flat if it is `cut`.
    fn boss(&mut self, x: f32, y: f32, r: f32, cut: bool) {
        let d = r - x.abs() - y.abs();
        if d < -1.0 { return; }
        self.over(d * 0.7, 0.55 + 0.6 * (d / 4.0).clamp(0.0, 1.0) - 0.55 * ridge(d, r * 0.42, 1.3));
        let g = r * 0.42 - x.abs() - y.abs();
        if g > 0.0 { self.gem = (g * 1.5).min(1.0); self.high = 0.7 + if cut { 0.55 * (g / (r * 0.42)).min(0.55) } else { 0.35 * (g / (r * 0.42)) }; }
    }
}

/// Lights a shape as old bronze with rubies, or as old gold with emeralds: rubbed bright on its edges and black in
/// its hollows.
/// `scale` is pixels to a unit, and the wear repeats every `period` units.
fn cast(gold: bool, w: usize, h: usize, scale: f32, period: f32, shape: impl Fn(f32, f32) -> Point) -> Art {
    let wear = |x: f32, y: f32, cells, layers, seed| rough(x / period, y / period, cells, layers, seed);
    let all: Vec<Point> = (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32 / scale + 0.25, (i / w) as f32 / scale + 0.25);
        // Edges are a little chipped
        let mut p = shape(x + (wear(x, y, 12, 2, 5) - 0.5) * 0.9, y + (wear(x, y, 12, 2, 9) - 0.5) * 0.9);
        p.high += (wear(x, y, 16, 3, 13) - 0.5) * 0.34 * p.solid * (1.0 - p.gem);
        p
    }).collect();
    let high = |x: i32, y: i32| all[y.clamp(0, h as i32 - 1) as usize * w + x.clamp(0, w as i32 - 1) as usize].high;
    let (px, bumps) = (0..w * h).map(|i| {
        let (x, y, p) = ((i % w) as i32, (i / w) as i32, all[i]);
        if p.solid <= 0.0 { return (Color32::TRANSPARENT, bump(0.0, 0.0, 0.0)); }
        let (gx, gy) = ((high(x + 1, y) - high(x - 1, y)) * scale * 0.75, (high(x, y + 1) - high(x, y - 1)) * scale * 0.75);
        let n = (gx * gx + gy * gy + 1.0).sqrt();
        let light = ((gx * 0.5 + gy * 0.72 + 0.5) / n).max(0.0);
        let around = (high(x + 3, y) + high(x - 3, y) + high(x, y + 3) + high(x, y - 3)) / 4.0;
        let rubbed = ((p.high - around) * 2.4).clamp(-1.0, 1.0);
        let (u, v) = (x as f32 / scale, y as f32 / scale);
        let old = step(0.38, 0.68, wear(u, v, 5, 4, 31));
        let shine = light.powi(5);
        let c = if gold && p.gem > 0.0 {
            // Clear green: dark where the light enters, glowing where it comes out again
            let through = ((-gx * 0.5 - gy * 0.72 + 0.5) / n).max(0.0);
            let (body, glint) = (0.30 + 0.70 * light + 0.62 * through * through, light.powi(14));
            [14.0 * body + 170.0 * glint, 168.0 * body + 215.0 * glint, 92.0 * body + 185.0 * glint]
        } else if gold {
            // The gold of the mouse pointers: black dirt in the hollows, bright where hands have rubbed it
            let clean = (0.66 + 0.55 * rubbed - 0.24 * old).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * clean;
            let own = [mix(0.085, 0.80), mix(0.050, 0.53), mix(0.026, 0.19)];
            let (flat, sheen, hard) = (0.24 + light * 1.25, light.powi(8) * 0.95 * clean * clean, light.powi(30) * 1.3 * clean * clean);
            let deep = 0.78 + 0.40 * p.high.min(1.2);
            let c = |k: usize, white: f32| 255.0 * (1.0 - (-1.25 * (own[k] * (flat * deep + sheen) + white * hard)).exp());
            [c(0, 1.0), c(1, 0.80), c(2, 0.46)]
        } else if p.gem > 0.0 {
            let l = 0.25 + light * 0.9;
            [168.0 * l + 150.0 * shine, 26.0 * l + 90.0 * shine, 16.0 * l + 70.0 * shine]
        } else {
            let l = (0.20 + light * 0.95) * (0.62 + 0.42 * p.high.min(1.2)) * (1.0 - 0.42 * old) * (1.0 + rubbed * 0.55);
            [142.0 * l + 84.0 * shine, (112.0 - 10.0 * old) * l + 70.0 * shine, (70.0 - 14.0 * old) * l + 44.0 * shine]
        };
        let a = p.solid;
        let shine = if p.gem > 0.0 { if gold { 0.45 } else { 1.0 } } else { (0.42 + rubbed * 0.45) * (1.0 - 0.5 * old) };
        (Color32::from_rgba_premultiplied((c[0] * a).clamp(0.0, 255.0 * a) as u8, (c[1] * a).clamp(0.0, 255.0 * a) as u8, (c[2] * a).clamp(0.0, 255.0 * a) as u8, (a * 255.0) as u8), hold(bump(gx, gy, shine), if gold { p.gem } else { 0.0 }))
    }).unzip();
    Art { size: [w, h], px, bumps }
}

/// The medallion that stands in for the hidden window, `n` pixels wide, as blue, green, red and how solid it is. A
/// twisted rim around a cut stone, brighter while the mouse is over it.
pub fn medal(gold: bool, n: usize, over: bool) -> Vec<u32> {
    let scale = (n * FINE) as f32 / 60.0;
    let art = cast(gold, n * FINE, n * FINE, scale, 60.0, |x, y| {
        let (x, y) = (x - 30.0, y - 29.0);
        let (r, turn) = (x.hypot(y), y.atan2(x) / std::f32::consts::TAU);
        let mut p = Point::default();
        // The dish that holds it all together
        p.over(24.0 - r, 0.30);
        p.ring(x, y, 24.3, 1.3, 0.75);
        let strand = ((turn * 26.0 + (r - 21.0) * 0.16).rem_euclid(1.0) - 0.5) * 2.0;
        p.over(2.6 - (r - 20.9).abs(), 0.42 + 0.85 * ridge(r, 20.9, 2.7) * ridge(strand, 0.0, 1.05));
        p.ring(x, y, 16.2, 1.9, 1.15);
        let g = 14.4 - r;
        if g > 0.0 {
            // Eight sides rising to a flat top
            let side = ((turn * 8.0).rem_euclid(1.0) - 0.5) * std::f32::consts::TAU / 8.0;
            p.gem = (g * 1.5).min(1.0);
            p.high = 0.55 + (15.0 - r * side.cos()).min(6.2) * 0.17;
        }
        p
    });
    // The clear green one glows alike on every side, so its cut is shown by how much light each side gives back
    let cut = |i: usize| {
        let (x, y) = ((i % (n * FINE)) as f32 / scale - 29.75, (i / (n * FINE)) as f32 / scale - 28.75);
        let (r, turn) = (x.hypot(y), y.atan2(x) / std::f32::consts::TAU);
        if !gold || r > 14.4 { return 1.0; }
        let mid = ((turn * 8.0).floor() + 0.5) / 8.0 * std::f32::consts::TAU;
        let to = |a: f32| -(a.cos() * 0.57 + a.sin() * 0.82);
        if r * (turn * std::f32::consts::TAU - mid).cos() < 8.8 { 0.80 - 0.022 * (x * 0.57 + y * 0.82) } else { 0.92 + 0.55 * to(mid) }
    };
    let px = art.px.iter().enumerate().map(|(i, p)| { let (p, cut) = (p.to_array().map(f32::from), cut(i)); [p[0] * cut, p[1] * cut, p[2] * cut, p[3]] }).collect::<Vec<_>>();
    shrunk(&px, n, over, |x, y| (x - 30.0).hypot(y - 31.2) - 22.5)
}

/// How many times finer than it is shown a widget is worked out.
const FINE: usize = 3;

/// A widget as Windows takes it, from one `FINE` times as large. `out` is how far a place is outside of the shape its
/// shadow has, where the whole is 60 wide.
fn shrunk(px: &[[f32; 4]], n: usize, over: bool, out: impl Fn(f32, f32) -> f32) -> Vec<u32> {
    (0..n * n).map(|i| {
        let (x, y) = (i % n, i / n);
        let mut sum = [0.0f32; 4];
        for k in 0..FINE * FINE { 
            let p = px[(y * FINE + k / FINE) * n * FINE + x * FINE + k % FINE];
            for (s, v) in sum.iter_mut().zip(p) { *s += v / (FINE * FINE) as f32; }
        }
        let shade = 150.0 * (1.0 - step(0.0, 6.5, out((x as f32 + 0.5) * 60.0 / n as f32, (y as f32 + 0.5) * 60.0 / n as f32))) * (1.0 - sum[3] / 255.0);
        let a = (sum[3] + shade).round().min(255.0);
        let c = |v: f32| ((v * if over { 1.28 } else { 1.0 }).min(a)) as u32;
        (a as u32) << 24 | c(sum[0]) << 16 | c(sum[1]) << 8 | c(sum[2])
    }).collect()
}

/// Where the corners of a flat face are seen, and the way back from there: across from the first to the second, and down.
struct Face([[f32; 3]; 3]);

impl Face {
    /// `a` to `b` is across the top, and `d` and `c` lie below them.
    fn new(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Face {
        let (x1, x2, x3) = (b[0] - c[0], d[0] - c[0], a[0] - b[0] + c[0] - d[0]);
        let (y1, y2, y3) = (b[1] - c[1], d[1] - c[1], a[1] - b[1] + c[1] - d[1]);
        let det = x1 * y2 - x2 * y1;
        let (g, h) = ((x3 * y2 - x2 * y3) / det, (x1 * y3 - x3 * y1) / det);
        let m = [[b[0] - a[0] + g * b[0], d[0] - a[0] + h * d[0], a[0]], [b[1] - a[1] + g * b[1], d[1] - a[1] + h * d[1], a[1]], [g, h, 1.0]];
        let minor = |r: usize, c: usize| { let (i, j, k, l) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3); m[i][k] * m[j][l] - m[i][l] * m[j][k] };
        Face([0, 1, 2].map(|r| [0, 1, 2].map(|c| minor(c, r))))
    }
    /// How far across and down a seen place is, both from 0 to 1 on the face.
    fn find(&self, x: f32, y: f32) -> (f32, f32) {
        let [a, b, c] = self.0.map(|r| r[0] * x + r[1] * y + r[2]);
        (a / c, b / c)
    }
}

/// A place on the tome: how high it stands, how solid it is, how much of it is metal, and its own color.
#[derive(Clone, Copy)]
struct Bit { high: f32, solid: f32, metal: f32, own: [f32; 3] }

/// The same as an old tome seen from above one corner: tooled leather, straps on the spine, and metal corners and clasps.
pub fn book(gold: bool, n: usize, over: bool) -> Vec<u32> {
    let (wide, scale) = (n * FINE, (n * FINE) as f32 / 60.0);
    const LONG: f32 = 1.3;
    let [a, b, c, d, b2, c2, d2] = [[27.0, 5.6], [56.0, 14.6], [36.4, 46.6], [4.2, 34.4], [56.0, 21.4], [36.4, 54.0], [4.2, 41.4]];
    let (cover, front, side) = (Face::new(a, b, c, d), Face::new(d, c, c2, d2), Face::new(c, b, b2, c2));
    let grain = |x: f32, y: f32, cells, seed| rough(x / 60.0, y / 60.0, cells, 3, seed);
    let near = |d: f32, wide: f32| ridge(d, 0.0, wide);
    // One is about 30 of the picture's 60 across, so an edge is this soft
    let on = |d: f32| (d * 40.0 + 0.5).clamp(0.0, 1.0);
    let hide = |x: f32, y: f32, pale: f32| {
        let old = step(0.35, 0.75, grain(x, y, 9, 77)) * 0.75 + pale;
        let red = if gold { 0.0 } else { 0.022 };
        [0.074 + red + 0.150 * old, 0.040 + 0.076 * old, 0.027 + 0.040 * old]
    };
    let top = |x: f32, y: f32| {
        let (u, v) = cover.find(x, y);
        let v = v * LONG;
        let edge = u.min(1.0 - u).min(v).min(LONG - v);
        // The corners are a little round
        let (qx, qy) = ((0.05 - u.min(1.0 - u)).max(0.0), (0.05 - v.min(LONG - v)).max(0.0));
        let mut p = Bit { high: 0.55 * grain(x, y, 40, 71), solid: on(edge.min(0.05 - qx.hypot(qy))), metal: 0.0, own: hide(x, y, 0.75 * (1.0 - step(0.0, 0.05, edge))) };
        // The spine is round and rubbed pale, and the cover folds beside it
        if u < 0.15 { p.high += 1.5 * ridge(u, 0.09, 0.13); p.own = hide(x, y, 0.75); }
        p.high -= 1.1 * near(u - 0.165, 0.022);
        // Two tooled borders with a braid between them
        let inset = (u - 0.225).min(0.835 - u).min(v - 0.085).min(LONG - 0.085 - v);
        for at in [0.0, 0.082] { p.high += 0.62 * near(inset - at, 0.017); }
        if (0.012..0.07).contains(&inset) {
            let along = if (u - 0.225).min(0.835 - u) < (v - 0.085).min(LONG - 0.085 - v) { v } else { u };
            let wave = (along * 46.0).sin() * 0.017;
            p.high += 0.50 * near(inset - 0.041 - wave, 0.013).max(near(inset - 0.041 + wave, 0.013)) - 0.25;
        }
        // A pointed medallion pressed into the middle
        let (mx, my) = (u - 0.53, v - LONG / 2.0);
        let t = (my.abs() / 0.335).min(1.0);
        let half = 0.205 * (1.0 - t * t).max(0.0) * (1.0 - 0.10 * (t * std::f32::consts::TAU).sin().max(0.0) - 0.16 * step(0.45, 0.85, t));
        let (r, turn) = (mx.hypot(my), my.atan2(mx));
        let rim = half - mx.abs();
        if t < 1.0 && rim > -0.02 {
            p.high += 0.95 * near(rim, 0.026) - 0.35 * step(0.0, 0.03, rim);
            p.high += 0.75 * near(r - 0.105, 0.017) + 0.55 * near(r - 0.052, 0.045 * (0.55 + 0.45 * (turn * 6.0).cos().abs()));
            if r > 0.125 && rim > 0.03 { p.high += 0.40 * (my * 62.0).sin().abs() * (mx * 50.0).cos(); }
            p.own = p.own.map(|c| c * 1.3);
        }
        // Straps over the spine, each held by a stud
        for at in [0.24, 0.65, 1.06] {
            let d = (0.058 - (v - at).abs()).min(0.215 - u - 6.0 * (v - at).powi(2)).min(u + 0.03);
            if d > 0.0 {
                p = Bit { high: 1.2 + 0.7 * step(0.0, 0.016, d) + 1.2 * ridge(u, 0.09, 0.14) + 0.25 * grain(x, y, 40, 73), solid: 1.0, metal: 0.0, own: hide(x, y, 0.0).map(|c| c * 0.62) };
                let r = (u - 0.150).hypot(v - at);
                if r < 0.043 { p.metal = 1.0; p.high = 2.6 + 1.5 * near(r, 0.045); }
            }
        }
        // Metal over the corners of the open side
        let (cx, cy) = (1.0 - u, v.min(LONG - v));
        let d = 0.245 - cx - cy + 0.05 * near(cx - cy, 0.07);
        if d > 0.0 && cx > -0.01 && cy > -0.01 {
            p.metal = on(d);
            p.high = 1.3 + 0.8 * near(d - 0.022, 0.024) + 0.7 * near(cx.min(cy) - 0.018, 0.022) + 0.9 * near((cx - 0.075).hypot(cy - 0.075), 0.034) + 0.35 * ((cx * 85.0).sin() * (cy * 85.0).sin());
        }
        // The clasps start here and go on over the side
        for at in [0.41, 0.93] {
            let d = (0.052 - (v - at).abs()).min(u - 0.80);
            if d > 0.0 { p.metal = 1.0; p.high = 1.5 + clasp(v - at) + 0.8 * near((u - 0.835).hypot((v - at).abs() - 0.026), 0.017); }
        }
        p
    };
    fn clasp(d: f32) -> f32 { 0.8 * ridge(d.abs(), 0.041, 0.014) + 0.55 * ridge(d, 0.0, 0.026) }
    // The open side is leather too, bent over the pages
    let right = |x: f32, y: f32| {
        let (u, t) = side.find(x, y);
        let v = (1.0 - u) * LONG;
        let mut p = Bit { high: 0.45 * grain(x, y, 40, 72) + 1.3 * ridge(t, 0.35, 0.9), solid: on(u.min(1.0 - u).min(0.3 * t.min(1.0 - t))), metal: 0.0, own: hide(x, y, 0.45 * near(t, 0.16)) };
        p.high -= 0.9 * near(t - 0.76, 0.06);
        for at in [0.41, 0.93] { if (v - at).abs() < 0.052 && t < 0.88 { p.metal = 1.0; p.high = 1.5 + clasp(v - at) + 1.2 * ridge(t, 0.3, 0.9) + 0.6 * near(((v - at).abs()).hypot((t - 0.45) * 0.25), 0.018); } }
        p
    };
    // The pages, between two boards and the round of the spine
    let below = |x: f32, y: f32| {
        let (u, t) = front.find(x, y);
        let round = 0.05 * (1.0 - (1.0 - ((0.06 - u) / 0.06).clamp(0.0, 1.0).powi(2)).sqrt());
        let mut p = Bit { high: 0.0, solid: on((u - round * 0.6).min(1.0 - u).min(0.3 * t.min(1.0 - t) - round)), metal: 0.0, own: hide(x, y, 0.3) };
        let page = (t - 0.13).min(0.85 - t).min((u - 0.055) * 3.0).min((0.975 - u) * 4.0);
        if page > 0.0 {
            let line = 0.86 + 0.14 * ((t + 0.02 * (u * 9.0).sin()) * 62.0).sin();
            // Dark under the cover
            let l = line * (0.45 + 0.55 * step(0.0, 0.22, t - 0.13)) * (0.86 + 0.28 * grain(x, y * 3.0, 14, 79));
            p.own = [0.62 * l, 0.47 * l, 0.27 * l];
        } else { p.high = 0.7 * near(page, 0.1); }
        p
    };
    let brass = |clean: f32| if gold { [0.085 + 0.715 * clean, 0.050 + 0.480 * clean, 0.026 + 0.164 * clean] } else { [0.080 + 0.500 * clean, 0.062 + 0.365 * clean, 0.040 + 0.195 * clean] };
    // What faces up is brightest
    let shaded = |of: &dyn Fn(f32, f32) -> Bit, x: f32, y: f32, bright: f32| -> [f32; 4] {
        const STEP: f32 = 0.22;
        let p = of(x, y);
        if p.solid <= 0.0 { return [0.0; 4]; }
        let (l, r, u, d) = (of(x - STEP, y), of(x + STEP, y), of(x, y - STEP), of(x, y + STEP));
        // Past an edge there is nothing to slope to
        let high = |b: Bit| if b.solid > 0.0 { b.high } else { p.high };
        let (gx, gy) = ((high(r) - high(l)) * 1.15, (high(d) - high(u)) * 1.15);
        let len = (gx * gx + gy * gy + 1.0).sqrt();
        let light = ((gx * 0.5 + gy * 0.72 + 0.62) / len).max(0.0);
        let up = ((p.high - (high(l) + high(r) + high(u) + high(d)) / 4.0) * 3.0).clamp(-1.0, 1.0);
        let out = if p.metal > 0.5 {
            let clean = (0.70 + 0.5 * up - 0.25 * step(0.4, 0.7, grain(x, y, 8, 31))).clamp(0.0, 1.0);
            let (own, white) = (brass(clean), light.powi(16) * 1.1 * clean);
            [0, 1, 2].map(|k| own[k] * (0.22 + light * 1.35 + light.powi(6) * 0.8) + white * [1.0, 0.82, 0.52][k])
        } else {
            // Leather has a dull shine where it is rubbed
            let shine = light.powi(10) * 0.10 * (1.0 + up);
            p.own.map(|c| c * (0.30 + 1.45 * light) * (1.0 + 0.35 * up) + shine * 0.8)
        };
        let c = out.map(|v| 255.0 * (1.0 - (-1.55 * v * bright).exp()) * p.solid);
        [c[0], c[1], c[2], 255.0 * p.solid]
    };
    let pixel = |i: usize| {
        let (x, y) = ((i % wide) as f32 / scale + 0.17, (i / wide) as f32 / scale + 0.17);
        let mut out = shaded(&top, x, y, 1.0);
        for (of, bright) in [(&right as &dyn Fn(f32, f32) -> Bit, 0.62), (&below, 0.80)] {
            if out[3] >= 255.0 { break; }
            let (under, clear) = (shaded(of, x, y, bright), 1.0 - out[3] / 255.0);
            for (o, u) in out.iter_mut().zip(under) { *o += u * clear; }
        }
        out
    };
    // In strips at the same time, so that a large one keeps up with its slider
    let mut px = vec![[0.0f32; 4]; wide * wide];
    let strip = (wide * wide).div_ceil(6);
    std::thread::scope(|s| for (k, part) in px.chunks_mut(strip).enumerate() {
        let pixel = &pixel;
        s.spawn(move || for (i, p) in part.iter_mut().enumerate() { *p = pixel(k * strip + i); });
    });
    // Clockwise around all of it
    let around = [a, b, b2, c2, d2, d];
    shrunk(&px, n, over, |x, y| {
        let (mut near, mut inside) = (f32::MAX, true);
        for i in 0..6 {
            let (p, q) = (around[i], around[(i + 1) % 6]);
            let (ex, ey, x, y) = (q[0] - p[0], q[1] - p[1], x - p[0], y - 1.2 - p[1]);
            inside &= x * ey - y * ex <= 0.0;
            let t = ((x * ex + y * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
            near = near.min((x - t * ex).hypot(y - t * ey));
        }
        // Gone before the picture ends
        if inside { 0.0 } else { (near + 0.3).max(6.5 - 1.6 * x.min(60.0 - x).min(y).min(60.0 - y)) }
    })
}

/// The window's frame: a plaited band between two rims, with a set stone and scrolls at each corner. The gold one
/// has a band of laurel, and leaves at its corners.
fn frame(gold: bool) -> Art {
    const S: f32 = 192.0;
    cast(gold, 384, 384, 2.0, 64.0, |x, y| {
        let (dx, dy) = (x.min(S - x), y.min(S - y));
        let (a, along) = if dx < dy { (dx, y) } else { (dy, x) };
        let mut p = Point::default();
        if gold {
            let s = (a - 7.8).abs();
            let f = ((along + s * 1.1) / 8.0).rem_euclid(1.0) - 0.5;
            let leaf = ridge(f, 0.0, 0.52) * (1.0 - 0.10 * s) - 0.45 * ridge(s, 0.0, 0.7);
            p.over((a - 2.4).min(13.2 - a), 0.12 + ridge(a, 3.2, 0.9) * 0.75 + ridge(a, 12.3, 0.9) * 0.7 + if s < 3.9 { leaf.max(0.0) * 0.9 } else { 0.0 });
            for (u, v) in [(dx, dy), (dy, dx)] {
                p.veined(u - 24.0, v - 10.5, 34.0, 7.5);
                p.ring(u - 30.0, v - 19.5, 4.2, 1.7, 1.1);
                p.ring(u - 30.0, v - 19.5, 0.0, 1.9, 1.15);
            }
            p.veined((dx + dy) * 0.707 - 24.0, (dx - dy) * 0.707, 17.0, 5.0);
        } else {
            let turn = std::f32::consts::PI / 8.0;
            let plait = (turn * (along + (a - 8.0) * 1.6)).sin().abs().max((turn * (along - (a - 8.0) * 1.6)).cos().abs());
            let inner = ridge(a, 8.0, 2.8) * 0.5 * plait;
            p.over((a - 3.0).min(13.0 - a), 0.22 + ridge(a, 4.2, 1.3) * 0.75 + ridge(a, 11.8, 1.3) * 0.6 + inner);
            for (u, v) in [(dx, dy), (dy, dx)] {
                p.leaf(u - 40.0, v - 9.0, 22.0, 6.5);
                p.ring(u - 35.0, v - 12.0, 6.5, 2.0, 1.1);
                p.ring(u - 35.0, v - 12.0, 0.0, 2.6, 1.15);
            }
            // A claw pointing into the panel
            p.leaf((dx + dy) * 0.707 - 27.0, (dx - dy) * 0.707, 13.0, 4.0);
        }
        p.boss(dx - 14.5, dy - 14.5, 14.5, gold);
        p
    })
}

/// A narrow rim with cut corners, for buttons and boxes.
fn thin(gold: bool) -> Art {
    const S: f32 = 48.0;
    cast(gold, 144, 144, 3.0, 32.0, |x, y| {
        let (dx, dy) = (x.min(S - x), y.min(S - y));
        let d = dx.min(dy).min((dx + dy - 4.0) * 0.707);
        let mut p = Point::default();
        p.over((d - 0.3).min(2.3 - d), 0.35 + ridge(d, 1.3, 1.1) * 0.7);
        let c = 1.9 - (dx - 4.0).abs() - (dy - 4.0).abs();
        p.over(c, 0.6 + c * 0.25);
        p
    })
}

/// The ornament in the middle of the frame's top.
fn crest(gold: bool) -> Art {
    cast(gold, 288, 72, 2.0, 64.0, |x, y| {
        let m = (x - 72.0).abs();
        let mut p = Point::default();
        if gold {
            p.veined(m - 36.0, y - 9.0, 34.0, 6.0);
            p.veined(m - 14.0, y - 21.0 + m * 0.22, 32.0, 6.5);
            p.ring(m - 27.0, y - 8.0, 5.0, 1.8, 1.1);
            p.ring(m - 27.0, y - 8.0, 0.0, 2.2, 1.15);
        } else {
            p.leaf(m - 32.0, y - 9.0, 36.0, 5.5);
            p.leaf(m - 12.0, y - 23.0 + m * 0.35, 26.0, 4.0);
            p.ring(m - 26.0, y - 11.0, 7.0, 2.0, 1.1);
            p.ring(m - 26.0, y - 11.0, 0.0, 2.6, 1.15);
        }
        p.boss(m, y - 17.0, 16.5, gold);
        p
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_covered_without_gaps() {
        for len in [10.0, 22.0, 96.0, 333.3, 700.0] {
            let p = pieces(len, 8.0, 32.0);
            assert_eq!(p[0][0], 0.0);
            assert!((p.last().unwrap()[1] - len).abs() < 0.01);
            assert!(p.windows(2).all(|w| (w[0][1] - w[1][0]).abs() < 0.01 && w[1][1] >= w[1][0]));
        }
    }

    #[test]
    fn the_frame_leaves_the_middle_open() {
      for gold in [false, true] {
        let Art { size: [w, h], px, bumps } = frame(gold);
        assert_eq!(bumps.iter().any(|b| b.a() < 100), gold, "only emeralds glow");
        assert_eq!(bumps.len(), px.len());
        assert!(bumps.iter().any(|b| b.r() > 170) && bumps.iter().any(|b| b.r() < 85), "it has slopes both ways");
        assert_eq!(px[h / 2 * w + w / 2].a(), 0);
        assert!(px[h / 2 * w + 16].a() > 200, "the band is solid");
        assert!(px.iter().all(|c| c.r() <= c.a() && c.g() <= c.a() && c.b() <= c.a()), "premultiplied");
      }
    }

    #[test]
    fn only_real_fonts_are_used() {
        assert!(usable(b"not a font".to_vec()).is_none() && usable(vec![]).is_none());
        assert!(own_font("../settings.json").is_none() && own_font("gone.ttf").is_none());
        let real = egui::FontDefinitions::default().font_data.values().next().unwrap().font.to_vec();
        assert!(usable(real).is_some());
        for (id, name, data) in BUILT_IN {
            assert!(own_font(id).is_some());
            assert_eq!(font_name(id), name);
            use ab_glyph::Font;
            let f = ab_glyph::FontRef::try_from_slice(data).unwrap();
            for c in (' '..='~').chain("…×“”‘’•–—é→".chars()) { assert!(f.glyph_id(c).0 != 0 && (c == ' ' || f.outline(f.glyph_id(c)).is_some()), "{name} has no {c}"); }
        }
        assert_eq!(font_name("ErodedMotta.ttf"), "Eroded Motta");
        assert_eq!(font_name("IM_Fell-DW.otf"), "IM Fell DW");
    }

    #[test]
    fn skins_have_names() {
        for (s, id, _) in Skin::ALL { assert_eq!(Skin::named(id), s); }
        assert_eq!(Skin::named("from a later version"), Skin::Exile);
        let old: crate::settings::Settings = serde_json::from_str(r#"{"notes":"kept"}"#).unwrap();
        assert!(old.shadow && old.who.notes == "kept" && Skin::named(&old.skin) == Skin::Exile);
    }
}
