//! The overlay window.
use crate::ask::{Ask, Shelf};
use crate::build::{self, Build};
use crate::chat;
use crate::compare::{self, Advice, GearTip, GemTip, Step};
use crate::data::{Kind, tree};
use crate::keys::{self, Event, Keys};
use crate::light::Light;
use crate::rates::Keeper;
use crate::settings::{self, Settings};
use crate::shadow;
use crate::skin::{self, Skin, Worn};
use crate::tome::Lore;
use crate::worth::Stash;
use crate::written::Written;
use eframe::egui::{self, Color32, RichText, Ui};
use std::sync::mpsc::{Receiver, channel};

pub const GOLD: Color32 = Color32::from_rgb(214, 178, 106);
pub const DIM: Color32 = Color32::from_rgb(158, 151, 138);
pub const TEXT: Color32 = Color32::from_rgb(232, 226, 214);
pub const GOOD: Color32 = Color32::from_rgb(140, 196, 126);
pub const WARN: Color32 = Color32::from_rgb(232, 142, 96);
pub const CARD: Color32 = Color32::from_rgb(33, 30, 26);

#[derive(PartialEq, Clone, Copy)]
pub enum Tab { Ask, Guides, Rates, Build, Lore, Setup }

#[derive(PartialEq, Clone, Copy)]
enum Page { Worn, Next, Passives, Gems, Gear }

/// The smallest the window can be made, at a scale of 100%. Any lower and what is above the chat box lies over it.
pub const LEAST: [f32; 2] = [340.0, 500.0];

pub struct App {
    pub s: Settings,
    goal: Option<Build>,
    me: Option<Build>,
    advice: Option<Advice>,
    pub tab: Tab,
    page: Page,
    pub ask: Ask,
    pub lore: Lore,
    pub used: crate::chat::Used,
    pub ctx: egui::Context,
    pub shelf: Shelf,
    pub rates: Keeper,
    /// What to convert under Rates.
    pub convert: String,
    pub stash: Stash,
    pub written: Written,
    keys: Keys,
    window: isize,
    light: std::sync::Arc<Light>,
    /// The scale on the slider while it is moved.
    scaling: u16,
    /// The window's size where the screen had no room for the one it should have had, and that one, in pixels.
    trimmed: Option<([f32; 2], [f32; 2])>,
    /// Whether the window has been fitted to the screen since the start.
    fitted: bool,
    /// The last thing that happened, and whether it went wrong.
    status: (String, bool),
    paste: String,
    /// The page was opened, so the next press expects a fresh code.
    waiting: bool,
    /// A code that looks like another character's. Reading it takes a second press.
    odd: String,
    /// Remove was pressed once.
    removing: bool,
    download: Option<(String, Receiver<Result<String, String>>)>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> App {
        let s = settings::load();
        // Before the skin, which looks for it
        crate::cap(s.fps);
        crate::cursor::start(handle(cc));
        let light = Light::new(&cc.egui_ctx, handle(cc));
        light.set(s.light && Skin::named(&s.skin).worn(), s.tune);
        light.set_looks(s.looks);
        if s.blur { light.set_frost(true, s.glass); }
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        cc.egui_ctx.set_zoom_factor(s.scale as f32 / 100.0);
        let lettered = skin::wear(&cc.egui_ctx, Skin::named(&s.skin), &s.font);
        shadow::start(handle(cc), s.shadow);
        let (ctx, l) = (cc.egui_ctx.clone(), light.clone());
        let (c, k) = (cc.egui_ctx.clone(), light.clone());
        crate::single::window(handle(cc), move || { k.catch(); c.request_repaint(); });
        crate::charm::start(handle(cc), move || { l.catch(); ctx.request_repaint(); });
        let ctx = cc.egui_ctx.clone();
        let keys = Keys::start(handle(cc), [&s.refresh_key, &s.hide_key, &s.shot_key], { let l = light.clone(); move || l.catch() }, move || ctx.request_repaint());
        let mut app = App {
            goal: read(&s.who.goal), me: read(&s.who.me), ask: Ask::new(s.who.id), written: Written::load(s.who.id), lore: Lore::new(&cc.egui_ctx, s.who.id), s, advice: None, tab: Tab::Ask, page: Page::Worn, used: Default::default(), ctx: cc.egui_ctx.clone(), shelf: Shelf::new(), rates: Keeper::new(), convert: String::new(), stash: Stash::new(), keys, window: handle(cc), light, scaling: 0, trimmed: None, fitted: false, status: Default::default(),
            paste: String::new(), waiting: false, odd: String::new(), removing: false, download: None,
        };
        app.scaling = app.s.scale;
        app.dress_widget();
        app.update_advice();
        // The guide that comes with the program may have changed since the last run
        app.reshelve();
        if !lettered { app.fail(format!("Couldn't use the font {}. It may have been moved or damaged.", skin::font_name(&app.s.font))); }
        let trouble = settings::trouble();
        if !trouble.is_empty() { app.fail(trouble.join(" ")); }
        app
    }

    pub fn say(&mut self, text: impl Into<String>) { self.status = (text.into(), false); }
    pub fn fail(&mut self, text: impl Into<String>) { self.status = (text.into(), true); }
    /// The widget looks like the skin.
    fn dress_widget(&self) { crate::charm::set(crate::charm::Kind::named(&self.s.widget), Skin::named(&self.s.skin) == Skin::Emerald, self.s.widget_scale); }
    pub fn save(&mut self) { if let Err(e) = settings::save(&self.s) { self.fail(e); } }
    fn update_advice(&mut self) {
        self.advice = match (&self.me, &self.goal) { (Some(m), Some(g)) => Some(compare::advise(m, g, self.s.who.pick)), _ => None };
    }

    /// What Claude is told about the game.
    pub fn state(&self) -> String {
        let goal = self.advice.as_ref().map(|a| (self.s.who.goal_name.as_str(), a));
        chat::state(self.me.as_ref(), goal, &self.s, &self.shelf.progress(&self.s))
    }

    /// First press: open the character's page. Next press: read the code copied from it.
    fn refresh(&mut self, clip: Option<String>) {
        let clip = clip.unwrap_or_default();
        let clip = clip.trim();
        let candidate = build::looks_like_build(clip) && clip != self.s.who.goal;
        // Left on the clipboard from before switching
        if candidate && let Some(c) = self.s.others.iter().find(|c| clip == c.me || clip == c.before || clip == c.goal) {
            if self.waiting { let t = c.title(None); return self.fail(format!("That's the code from {t}. Copy the one for {} instead.", self.title())); }
        } else if candidate && clip != self.s.who.me {
            if self.odd != clip && let Some(why) = self.me.as_ref().and_then(|m| unlike(m, &build::parse(clip).ok()?)) {
                self.odd = clip.to_string();
                return self.fail(format!("That code is for {why}, so it wasn't read into {}. Switch characters at the top first, or press {} again to use it here.", self.title(), self.s.refresh_key));
            }
            self.odd.clear();
            self.waiting = false;
            return self.set_me(clip.to_string());
        }
        if self.waiting && candidate {
            self.waiting = false;
            return self.say(format!("That's the same code as last time. If you just changed something, refresh and copy again, then press {}.", self.s.refresh_key));
        }
        if !settings::valid_profile(&self.s.who.profile) {
            self.tab = Tab::Setup;
            return self.fail("Add your poe.ninja character link first.");
        }
        if keys::open_page(&self.s.who.profile) {
            self.waiting = true;
            self.say(format!("Opened poe.ninja. Refresh your character, copy the Path of Building code, then press {} again.", self.s.refresh_key));
        } else { self.fail("Couldn't open your browser."); }
    }

    fn set_me(&mut self, text: String) {
        match build::parse(&text) {
            Ok(b) => {
                let level = if b.level > 0 { format!("level {} ", b.level) } else { String::new() };
                let fresh = self.s.who.me != text;
                let changed = if fresh { chat::changes(&self.s.who.me, &b).lines().count() } else { 0 };
                self.say(format!("Read your {level}{}. {}", if b.kind().is_empty() { "character" } else { b.kind() }, match changed {
                    _ if self.s.who.me.is_empty() || !fresh => String::new(),
                    0 => "No item changes since last time. If you changed one, poe.ninja may not have it yet: change areas in game, then refresh there again.".into(),
                    1 => "1 item change, listed under Build, My items.".into(),
                    n => format!("{n} item changes, listed under Build, My items."),
                }));
                self.me = Some(b);
                if self.s.who.me != text {
                    self.s.who.before = std::mem::replace(&mut self.s.who.me, text);
                    self.s.who.before_when = std::mem::take(&mut self.s.who.me_when);
                }
                self.s.who.me_when = now();
                self.save();
                self.update_advice();
            }
            Err(e) => self.fail(e),
        }
    }

    pub fn title(&self) -> String { self.s.who.title(self.me.as_ref()) }

    /// Everything on screen changes to the character now in use.
    fn arrive(&mut self) {
        let draft = std::mem::take(&mut self.ask.draft);
        self.goal = read(&self.s.who.goal);
        self.me = read(&self.s.who.me);
        self.ask = Ask::new(self.s.who.id);
        self.ask.draft = draft;
        self.written = Written::load(self.s.who.id);
        self.paste.clear();
        self.odd.clear();
        self.waiting = false;
        self.removing = false;
        self.download = None;
        self.update_advice();
        self.say(format!("Now on {}.", self.title()));
        self.arrive_lore();
        self.save();
    }

    fn remove(&mut self) {
        let Some(c) = self.s.remove() else { return };
        // Out of the list, but nothing is deleted
        let mut kept = settings::write(&settings::file("removed-character", c.id), &serde_json::to_vec_pretty(&c).unwrap_or_default());
        if kept.is_ok() { kept = settings::save(&self.s).map_err(std::io::Error::other); }
        if let Err(e) = kept {
            let id = c.id;
            self.s.others.push(c);
            self.s.switch(id);
            return self.fail(format!("Couldn't remove the character: {e}"));
        }
        self.arrive();
    }

    /// The character in use, and the way to another.
    fn switcher(&mut self, ui: &mut Ui) -> egui::Rect {
        let now = self.title();
        let mut to = None;
        let place = ui.add_enabled_ui(!self.ask.busy() && !self.lore.busy() && !self.stash.busy(), |ui| {
            ui.pick(egui::ComboBox::from_id_salt("character").width(ui.available_width().min(170.0)).truncate().selected_text(&now), |ui| {
                let mut all: Vec<(u32, String)> = self.s.others.iter().map(|c| (c.id, c.title(None))).collect();
                all.push((self.s.who.id, now.clone()));
                all.sort();
                for (id, t) in all { if ui.selectable_label(id == self.s.who.id, t).on_hover_ui(|ui| { ui.label(self.lore.place_of(id)); }).clicked() && id != self.s.who.id { to = Some(Some(id)); } }
                ui.separator();
                if ui.selectable_label(false, "New character").clicked() { to = Some(None); }
            }).on_disabled_hover_text("Wait for the answer, or press Stop, to switch characters").rect
        }).inner;
        if let Some(to) = to { self.go_to(to); }
        place
    }

    /// Changes to a character, or to a new one.
    pub fn go_to(&mut self, to: Option<u32>) {
        if let Some(id) = to { if self.s.switch(id) { self.arrive(); } return; }
        self.s.add();
        self.tab = Tab::Setup;
        self.arrive();
        self.say("New character added. Give it a name here, and its guide and link when you have them.");
    }

    fn set_goal(&mut self, text: String, name: String) {
        match build::parse(&text) {
            Ok(b) => {
                self.s.who.pick = b.active;
                self.s.who.goal_name = if !b.name.is_empty() { b.name.clone() } else { name };
                self.goal = Some(b);
                self.s.who.goal = text;
                self.paste.clear();
                self.say("Build loaded.");
                self.save();
                self.update_advice();
            }
            Err(e) => self.fail(e),
        }
    }

    fn load_goal(&mut self, ctx: &egui::Context) {
        let text = self.paste.trim().to_string();
        if let Some(url) = build::code_url(&text) {
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || { tx.send(download(&url)).ok(); ctx.request_repaint(); });
            self.download = Some((text, rx));
            self.say("Downloading the build…");
        } else if text.contains("mobalytics.gg") {
            self.fail("Mobalytics links can't be read directly. On the guide, use its Path of Building or Build Planner export and paste that here.");
        } else if text.starts_with("http") {
            self.fail("That link isn't one I can read. Paste the build's Path of Building code instead.");
        } else { self.set_goal(text, "Pasted build".into()); }
    }
}

fn read(t: &str) -> Option<Build> { if t.is_empty() { None } else { build::parse(t).ok() } }

/// What the new code is for, if it can't be the same character: classes don't change and levels don't go down.
pub fn unlike(old: &Build, new: &Build) -> Option<String> {
    let class = !old.class.is_empty() && !new.class.is_empty() && old.class != new.class;
    (class || new.level > 0 && new.level < old.level).then(|| format!("a level {} {}", new.level, new.kind()))
}

/// Where a window goes and how large it can be, so that all of it is on the screen. In pixels.
fn placed(at: [i32; 2], size: [f32; 2], screen: [i32; 4]) -> ([f32; 2], [f32; 2]) {
    let given = [0, 1].map(|i| size[i].min((screen[i + 2] - screen[i]) as f32).round());
    ([0, 1].map(|i| (at[i] as f32).min(screen[i + 2] as f32 - given[i]).max(screen[i] as f32)), given)
}

#[cfg(test)]
#[test]
fn a_scaled_window_stays_on_its_screen() {
    let screen = [0, 0, 1920, 1040];
    assert_eq!(placed([24, 90], [490.0, 700.0], screen), ([24.0, 90.0], [490.0, 700.0]));
    assert_eq!(placed([24, 90], [784.0, 1120.0], screen), ([24.0, 0.0], [784.0, 1040.0]));
    assert_eq!(placed([1500, 300], [784.0, 900.0], screen), ([1136.0, 140.0], [784.0, 900.0]));
    // A second screen, to the left of the first
    assert_eq!(placed([-1900, 50], [784.0, 900.0], [-1920, 0, 0, 1080]), ([-1900.0, 50.0], [784.0, 900.0]));
}

/// The computer's own date and time, for "read on".
pub fn now() -> String {
    #[cfg(windows)]
    {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        return format!("{}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute);
    }
    #[cfg(not(windows))]
    String::new()
}

fn download(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).user_agent("poe2-build-helper").build().into();
    let fail = |e: ureq::Error| match e {
        ureq::Error::StatusCode(404) => "That build link doesn't exist any more.".to_string(),
        e => format!("Couldn't download the build: {e}"),
    };
    agent.get(url).call().map_err(fail)?.body_mut().with_config().limit(8 << 20).read_to_string().map_err(fail)
}

#[cfg(windows)]
fn handle(cc: &eframe::CreationContext) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match cc.window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 }
}
#[cfg(not(windows))]
fn handle(_: &eframe::CreationContext) -> isize { 0 }

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !std::mem::replace(&mut self.fitted, true) && self.s.scale != 100 { self.fit(ctx, 1.0); }
        while let Ok(e) = self.keys.events.try_recv() {
            match e {
                Event::Refresh(clip) => self.refresh(clip),
                Event::Shot(s) => self.add_shot(s),
                Event::Tab(Ok(t)) => self.take_tab(t),
                Event::Tab(Err(e)) => self.fail(e),
                Event::Taken(key) => { self.tab = Tab::Setup; self.fail(format!("Another program already uses {key}. Choose a different key.")); }
            }
        }
        self.hear();
        self.hear_lore();
        self.hear_count();
        if let Some((name, result)) = self.download.as_ref().and_then(|(n, rx)| Some((n.clone(), rx.try_recv().ok()?))) {
            self.download = None;
            match result { Ok(code) => self.set_goal(code, name), Err(e) => self.fail(e) }
        }
        skin::back(ctx);
        let frame = egui::Frame::new().inner_margin(skin::margin(ctx));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            self.header(ui);
            if !self.status.0.is_empty() {
                ui.label(RichText::new(&self.status.0).color(if self.status.1 { WARN } else { GOLD }));
            }
            self.who_is_it(ui);
            ui.rule();
            if self.tab != Tab::Setup { crate::charm::preview(false); }
            match self.tab {
                Tab::Ask => self.ask_ui(ui),
                Tab::Guides => self.guides_ui(ui),
                Tab::Rates => self.rates_ui(ui),
                Tab::Build => self.build_ui(ui),
                Tab::Lore => self.lore_ui(ui),
                Tab::Setup => { egui::ScrollArea::vertical().id_salt(("setup", self.s.who.id)).auto_shrink(false).show(ui, |ui| { ui.push_id(self.s.who.id, |ui| self.setup(ui)); }); }
            }
        });
        keys::STASH.store(self.tab == Tab::Rates && self.stash.open, std::sync::atomic::Ordering::Relaxed);
        skin::front(ctx);
        resize_grip(ctx);
        crate::cursor::show(ctx, crate::cursor::Kind::named(&self.s.pointer), self.s.pointer_scale);
        // Links in answers open in the browser, and only web pages do
        ctx.output_mut(|o| o.commands.retain(|c| match c {
            egui::OutputCommand::OpenUrl(u) => { if u.url.starts_with("https://") || u.url.starts_with("http://") { keys::open_page(&u.url); } false }
            _ => true,
        }));
    }
}

fn resize_grip(ctx: &egui::Context) {
    egui::Area::new("grip".into()).anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0]).show(ctx, |ui| {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::drag());
        for d in [5.0_f32, 9.0] { ui.painter().line_segment([rect.right_bottom() - egui::vec2(d, 3.0), rect.right_bottom() - egui::vec2(3.0, d)], egui::Stroke::new(1.0_f32, DIM)); }
        if r.on_hover_cursor(egui::CursorIcon::ResizeNwSe).drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast)); }
    });
}

impl App {
    fn header(&mut self, ui: &mut Ui) {
        // The whole top of the window moves it, down to under the tabs, but for the buttons. Where those are is known
        // from the last frame
        let (id, window) = (ui.id().with("move"), ui.ctx().content_rect());
        let (bottom, buttons): (f32, Vec<egui::Rect>) = ui.ctx().data(|d| d.get_temp(id)).unwrap_or_default();
        let on_button = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| buttons.iter().any(|b| b.expand(2.0).contains(p)));
        let strip = egui::Rect::from_min_max(window.min, egui::pos2(window.right(), bottom));
        if bottom > 0.0 && !on_button && ui.interact(strip, id, egui::Sense::drag()).drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
        let (mut buttons, mut roomy) = (vec![], true);
        ui.horizontal(|ui| {
            skin::title(ui, "Build Helper");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let quit = ui.act("Quit");
                if quit.clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); }
                let hide = ui.act(format!("Hide ({})", self.s.hide_key));
                if hide.clicked() { self.keys.hide(); }
                buttons.extend([quit.rect, hide.rect]);
                roomy = ui.available_width() > 100.0;
                if roomy { ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| buttons.push(self.switcher(ui))); }
            });
        });
        // Too narrow to stand beside the name
        if !roomy { ui.horizontal(|ui| buttons.push(self.switcher(ui))); }
        let tabs = ui.horizontal_wrapped(|ui| {
            for (t, name) in [(Tab::Ask, "Ask"), (Tab::Guides, "Guides"), (Tab::Rates, "Rates"), (Tab::Build, "Build"), (Tab::Lore, "Lore"), (Tab::Setup, "Setup")] {
                buttons.push(ui.tab(&mut self.tab, t, name).rect);
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(id, (tabs.response.rect.bottom() + 3.0, buttons)));
    }

    fn build_ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| for (p, name) in [(Page::Worn, "My items"), (Page::Next, "Next"), (Page::Passives, "Passives"), (Page::Gems, "Gems"), (Page::Gear, "Gear")] { ui.tab(&mut self.page, p, name); });
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(self.page as u8).show(ui, |ui| {
            if self.page == Page::Worn { return self.worn(ui); }
            let Some(a) = &self.advice else {
                ui.label("To see what separates your character from a build, load the build and read your character. Setup has both.");
                return;
            };
            match self.page {
                Page::Worn => {}
                Page::Next => next(ui, a),
                Page::Passives => passives(ui, a),
                Page::Gems => gems(ui, a),
                Page::Gear => a.gear.iter().for_each(|t| gear(ui, t, true)),
            }
        });
    }

    /// Everything read about what is worn, so it can be checked against the game.
    fn worn(&self, ui: &mut Ui) {
        let Some(b) = &self.me else { ui.label(format!("Press {} to read your character.", self.s.refresh_key)); return; };
        ui.label(RichText::new(format!("This is what Claude sees{}. If something here is out of date, refresh on poe.ninja and copy the code again.", if self.s.who.me_when.is_empty() { String::new() } else { format!(", read {}", self.s.who.me_when) })).color(DIM));
        let changes = chat::changes(&self.s.who.before, b);
        if !changes.is_empty() { card(ui, |ui| { ui.label(RichText::new("Changed since the read before").color(GOLD)); ui.label(changes.trim_end()); }); }
        for (slot, i) in b.gear.get(b.active.2).iter().flat_map(|g| &g.slots) {
            card(ui, |ui| {
                ui.label(RichText::new(slot).color(DIM).small());
                ui.label(RichText::new(i.title()).color(GOLD));
                if !i.facts.is_empty() { ui.label(RichText::new(i.facts.join(", ")).color(DIM)); }
                for (n, m) in i.mods.iter().enumerate() { ui.label(match i.kinds.get(n) { Some(k) if !k.is_empty() => format!("{m} ({k})"), _ => m.clone() }); }
            });
        }
    }

    /// The mouse pointer and its size. True when there is something to save.
    fn setup_pointer(&mut self, ui: &mut Ui) -> bool {
        use crate::cursor::{Kind, SIZES};
        let mut done = false;
        ui.horizontal(|ui| {
            ui.label("Mouse pointer").on_hover_text("The pointer while it is over this window. The gold ones take the light from the game too, if that is on.");
            let was = self.s.pointer.clone();
            let name = Kind::ALL.iter().find(|k| k.1 == was).map_or("None", |k| k.2);
            ui.pick(egui::ComboBox::from_id_salt("pointer").width(150.0).selected_text(name), |ui| {
                ui.selectable_value(&mut self.s.pointer, String::new(), "None");
                for (_, id, name) in Kind::ALL { ui.selectable_value(&mut self.s.pointer, id.to_string(), name); }
            });
            done = self.s.pointer != was;
        });
        if Kind::named(&self.s.pointer).is_some() {
            ui.horizontal(|ui| {
                ui.label("Pointer size");
                let r = ui.add(egui::Slider::new(&mut self.s.pointer_scale, SIZES.0..=SIZES.1).suffix("%"));
                done |= r.drag_stopped() || (r.changed() && !r.dragged());
            });
        }
        done
    }

    /// How often the window draws, and how often its light and blur look at the screen. True when there is something to save.
    /// Gives the window the size it should have after its scale changed by `by`, as far as its screen has room.
    fn fit(&mut self, ctx: &egui::Context, by: f32) {
        let (scale, dpi) = (self.s.scale as f32 / 100.0, ctx.pixels_per_point());
        // The new scale counts from the next frame on, and these from the end of this one
        let least = LEAST.map(|x| x * scale / ctx.zoom_factor());
        let Some((now, screen)) = keys::place(self.window) else {
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(least.into()));
            return ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(ctx.content_rect().size() * by));
        };
        let size = [0, 1].map(|i| (now[i + 2] - now[i]) as f32);
        let whole = match self.trimmed { Some((given, whole)) if (0..2).all(|i| (given[i] - size[i]).abs() < 2.0) => whole, _ => size };
        let wanted = whole.map(|x| x * by);
        let (at, given) = placed([now[0], now[1]], wanted, screen);
        self.trimmed = (0..2).any(|i| given[i] < wanted[i] - 1.0).then_some((given, wanted));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize([0, 1].map(|i| least[i].min(given[i] / dpi)).into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(given.map(|x| x / dpi).into()));
        if at != [now[0], now[1]].map(|x| x as f32) { ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(at.map(|x| x / dpi).into())); }
    }

    fn setup_scale(&mut self, ui: &mut Ui) {
        let mut done = false;
        ui.horizontal(|ui| {
            const ABOUT: &str = "Makes everything in this window larger or smaller, but for the mouse pointer and the widget, which have their own sizes. It changes when you let go of the slider";
            ui.label("Interface scale").on_hover_text(ABOUT);
            let (least, most) = settings::SCALE;
            let r = ui.add(egui::Slider::new(&mut self.scaling, least..=most).step_by(5.0).suffix("%").update_while_editing(false)).on_hover_text(ABOUT);
            done = r.drag_stopped() || (r.changed() && !r.dragged());
            if ui.act_if(self.s.scale != 100, "100%").on_hover_text("Back to the usual size").clicked() { self.scaling = 100; done = true; }
        });
        if !done || self.scaling == self.s.scale { return; }
        let by = self.scaling as f32 / self.s.scale as f32;
        self.s.scale = self.scaling;
        self.fit(ui.ctx(), by);
        ui.ctx().set_zoom_factor(self.s.scale as f32 / 100.0);
        self.save();
    }

    fn setup_speed(&mut self, ui: &mut Ui) -> bool {
        let mut done = false;
        let seen = self.s.blur || (self.s.light && Skin::named(&self.s.skin).worn());
        egui::Grid::new("speed").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            use crate::settings::{FPS, LOOKS};
            let mut row = |name, about: &str, (least, most), unit, at: &mut u16| {
                ui.label(name).on_hover_text(about);
                let r = ui.add(egui::Slider::new(at, least..=most).suffix(unit)).on_hover_text(about);
                done |= r.drag_stopped() || (r.changed() && !r.dragged());
                ui.end_row();
            };
            if seen { row("Updates", "How many times a second the light and the blur look at the screen. They fade smoothly from one look to the next, so a few are enough", LOOKS, " a second", &mut self.s.looks); }
            row("Frame rate cap", "The most frames a second this window draws. Higher is smoother and uses more of the processor and graphics card. Nothing is drawn while nothing changes", FPS, " fps", &mut self.s.fps);
        });
        done
    }

    /// What stays on the screen while the window is hidden.
    fn setup_widget(&mut self, ui: &mut Ui) {
        use crate::charm::Kind;
        let was = self.s.widget.clone();
        ui.horizontal(|ui| {
            ui.label("Widget").on_hover_text("What stays on the screen while this window is hidden. Click it to open the window again, or drag it to where you want it.");
            let name = Kind::ALL.iter().find(|k| k.1 == was).map_or("None", |k| k.2);
            ui.pick(egui::ComboBox::from_id_salt("widget").width(150.0).selected_text(name), |ui| {
                ui.selectable_value(&mut self.s.widget, String::new(), "None");
                for (_, id, name) in Kind::ALL { ui.selectable_value(&mut self.s.widget, id.to_string(), name); }
            });
        });
        let mut done = self.s.widget != was;
        let mut trying = false;
        if Kind::named(&self.s.widget).is_some() {
            ui.horizontal(|ui| {
                const ABOUT: &str = "It shows while you are here, so you can see how large it is";
                ui.label("Widget size").on_hover_text(ABOUT);
                let (least, most) = crate::charm::SIZES;
                let r = ui.add(egui::Slider::new(&mut self.s.widget_scale, least..=most).step_by(5.0).suffix("%"));
                done |= r.drag_stopped() || (r.changed() && !r.dragged());
                trying = r.hovered() || r.dragged() || r.has_focus();
            });
        }
        if done { self.save(); }
        self.dress_widget();
        crate::charm::preview(trying);
    }

    fn setup_look(&mut self, ui: &mut Ui) {
        heading(ui, "Look");
        let skin = Skin::named(&self.s.skin);
        let mut chosen = skin;
        let mut shadow = self.s.shadow;
        ui.horizontal(|ui| {
            ui.label("Skin");
            let name = |s: Skin| Skin::ALL.iter().find(|x| x.0 == s).map_or("", |x| x.2);
            ui.pick(egui::ComboBox::from_id_salt("skin").width(120.0).selected_text(name(skin)), |ui| {
                for (s, _, name) in Skin::ALL { ui.selectable_value(&mut chosen, s, name); }
            });
            ui.checkbox(&mut shadow, "Drop shadow");
        });
        if chosen != skin {
            self.s.skin = Skin::ALL.iter().find(|x| x.0 == chosen).map_or("", |x| x.1).into();
            skin::wear(ui.ctx(), chosen, &self.s.font);
            self.save();
        }
        self.setup_scale(ui);
        self.setup_widget(ui);
        // The original look has no bumps for light to catch
        if chosen.worn() && ui.checkbox(&mut self.s.light, "Light from the game").on_hover_text("Lights the metal and stone with the colors on your screen just around this window, as they change, and a little with your mouse. While this window shows, it looks at the screen as often as Updates says. The game's policy for tools says once per key press, so turn it on at your own risk. Nothing is saved or sent.").changed() { self.save(); }
        if chosen.worn() && self.s.light && self.s.tune.controls(ui) { self.save(); }
        self.light.set(self.s.light && chosen.worn(), self.s.tune);
        if ui.checkbox(&mut self.s.blur, "Gaussian blur").on_hover_text("Makes this window like frosted glass, with a blurred view of the game behind it. While it is on, this window is missing from screenshots, recordings and screen sharing. While this window shows, it looks at the screen as often as Updates says. The game's policy for tools says once per key press, so turn it on at your own risk. Nothing is saved or sent.").changed() { self.save(); }
        if self.s.blur && self.s.glass.controls(ui) { self.save(); }
        if !self.light.set_frost(self.s.blur, self.s.glass) { self.s.blur = false; self.save(); self.fail("The blur needs Windows 10 version 2004 or later."); }
        if self.setup_pointer(ui) { self.save(); }
        if self.setup_speed(ui) { self.save(); }
        crate::cap(self.s.fps);
        self.light.set_looks(self.s.looks);
        let mut font = self.s.font.clone();
        ui.horizontal(|ui| {
            const OWN: &str = "The skin's own";
            ui.label("Font");
            ui.pick(egui::ComboBox::from_id_salt("font").width(150.0).selected_text(if font.is_empty() { OWN.into() } else { skin::font_name(&font) }), |ui| {
                ui.selectable_value(&mut font, String::new(), OWN);
                for (id, name, _) in skin::BUILT_IN { ui.selectable_value(&mut font, id.to_string(), name); }
                for (file, name) in skin::own_fonts() { ui.selectable_value(&mut font, file, name); }
            });
            if ui.act("Fonts folder").on_hover_text("Put .ttf or .otf files here and they are listed").clicked() {
                let p = skin::font_folder();
                if std::fs::create_dir_all(&p).is_err() || !keys::open_page(&p.to_string_lossy()) { self.fail("Couldn't open the fonts folder."); }
            }
        });
        if font != self.s.font {
            if skin::wear(ui.ctx(), chosen, &font) { self.s.font = font; self.save(); } else {
                skin::wear(ui.ctx(), chosen, &self.s.font);
                self.fail(format!("{} isn't a font this can use.", skin::font_name(&font)));
            }
        }
        if shadow != self.s.shadow {
            self.s.shadow = shadow;
            shadow::set(self.window, shadow);
            self.save();
        }
    }

    fn setup(&mut self, ui: &mut Ui) {
        self.setup_character(ui);
        self.setup_guide(ui);
        heading(ui, "Compare with a build (optional)");
        if self.goal.is_some() { ui.label(RichText::new(format!("Following: {}", self.s.who.goal_name)).color(GOOD)); }
        ui.label(RichText::new("Paste a Path of Building code, the contents of a Build Planner (.build) file, or a Maxroll, pobb.in or pob.codes link.").color(DIM));
        ui.field(egui::TextEdit::multiline(&mut self.paste).desired_rows(2).desired_width(f32::INFINITY).hint_text("Paste here"));
        ui.horizontal(|ui| {
            let ready = !self.paste.trim().is_empty() && self.download.is_none();
            if ui.act_if(ready, "Load build").clicked() { self.load_goal(&ui.ctx().clone()); }
            if ui.act("Load newest .build file").on_hover_text("From the game's Build Planner folder").clicked() { self.paste_newest_file(); }
        });
        if let Some(g) = &self.goal {
            let mut pick = self.s.who.pick;
            let titles = [
                ("Passives", g.trees.iter().map(|x| x.title.clone()).collect::<Vec<_>>(), &mut pick.0),
                ("Gems", g.skills.iter().map(|x| x.title.clone()).collect(), &mut pick.1),
                ("Gear", g.gear.iter().map(|x| x.title.clone()).collect(), &mut pick.2),
            ];
            for (what, titles, i) in titles {
                if titles.len() < 2 { continue; }
                ui.horizontal(|ui| {
                    ui.label(format!("{what} version"));
                    ui.pick(egui::ComboBox::from_id_salt(what).width(200.0).selected_text(titles.get(*i).cloned().unwrap_or_default()), |ui| {
                        for (n, t) in titles.iter().enumerate() { ui.selectable_value(i, n, t); }
                    });
                });
            }
            if pick != self.s.who.pick { self.s.who.pick = pick; self.save(); self.update_advice(); }
        }

        ui.add_space(8.0);
        self.setup_claude(ui);
        heading(ui, "Keys");
        let before = [self.s.refresh_key.clone(), self.s.hide_key.clone(), self.s.shot_key.clone()];
        for (what, key) in [("Refresh", &mut self.s.refresh_key), ("Show or hide", &mut self.s.hide_key), ("Add the copied screenshot", &mut self.s.shot_key)] {
            ui.horizontal(|ui| {
                ui.pick(egui::ComboBox::from_id_salt(what).width(90.0).selected_text(key.clone()), |ui| {
                    for k in keys::KEYS { ui.selectable_value(key, k.to_string(), k); }
                });
                ui.label(what);
            });
        }
        let after = [self.s.refresh_key.clone(), self.s.hide_key.clone(), self.s.shot_key.clone()];
        if before != after {
            if after[0] == after[1] || after[1] == after[2] || after[0] == after[2] {
                [self.s.refresh_key, self.s.hide_key, self.s.shot_key] = before;
                self.fail("Each key can only do one thing.");
            } else { self.status = Default::default(); self.keys.rebind([&after[0], &after[1], &after[2]]); self.save(); }
        }
        ui.add_space(8.0);
        self.setup_lore(ui);
        ui.add_space(8.0);
        self.setup_look(ui);
        ui.add_space(10.0);
        ui.label(RichText::new("The game must be in Windowed Fullscreen for this window to show over it.").color(DIM));
        ui.label(RichText::new(format!("Passive tree {}. This product isn't affiliated with or endorsed by Grinding Gear Games in any way.", tree().version)).color(DIM).small());
    }

    fn setup_character(&mut self, ui: &mut Ui) {
        heading(ui, "This character");
        ui.horizontal(|ui| {
            ui.label("Name");
            let hint = settings::Character { name: String::new(), ..self.s.who.clone() }.title(self.me.as_ref());
            if ui.field(egui::TextEdit::singleline(&mut self.s.who.name).desired_width(200.0).char_limit(40).hint_text(RichText::new(hint).color(DIM))).lost_focus() { self.save(); }
            if self.s.others.is_empty() || self.ask.busy() || self.lore.busy() { return; }
            if !self.removing { if ui.act("Remove").clicked() { self.removing = true; } }
            else if ui.act(RichText::new("Remove it?").color(WARN)).clicked() { self.remove(); }
        });
        ui.label(RichText::new("The address of your character's page on poe.ninja.").color(DIM));
        if ui.field(egui::TextEdit::singleline(&mut self.s.who.profile).desired_width(f32::INFINITY).hint_text("https://poe.ninja/poe2/profile/…/character/…")).lost_focus() {
            self.s.who.profile = self.s.who.profile.trim().split(['?', '#']).next().unwrap_or("").trim_end_matches("/passive-tree").to_string();
            if self.s.who.profile.is_empty() || settings::valid_profile(&self.s.who.profile) { self.save(); } else { self.fail("That isn't a poe.ninja Path of Exile 2 character link."); }
        }
        let key = &self.s.refresh_key;
        ui.label(format!("Press {key} to open that page. Refresh your character there, copy its Path of Building code, and press {key} again."));
        ui.label("Notes Claude should always know about this character");
        egui::ScrollArea::vertical().max_height(110.0).id_salt("notes").show(ui, |ui| {
            if ui.field(egui::TextEdit::multiline(&mut self.s.who.notes).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your goals, items to keep, what you're saving for…")).lost_focus() { self.save(); }
        });
        ui.add_space(8.0);
    }

    /// The most recently saved file in the game's Build Planner folder.
    fn paste_newest_file(&mut self) {
        let dir = std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default().join("Documents/My Games/Path of Exile 2/BuildPlanner");
        let newest = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "build"))
            .max_by_key(|f| f.metadata().and_then(|m| m.modified()).ok());
        match newest.map(|f| (f.path(), std::fs::read_to_string(f.path()))) {
            Some((p, Ok(t))) => self.set_goal(t, p.file_stem().unwrap_or_default().to_string_lossy().into_owned()),
            Some((_, Err(e))) => self.fail(format!("Couldn't read the newest .build file: {e}")),
            None => self.fail("There are no .build files in your Build Planner folder."),
        }
    }
}

pub use crate::skin::heading;
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    skin::card(ui, false, |ui| { ui.spacing_mut().item_spacing.y = 3.0; add(ui) });
}

fn next(ui: &mut Ui, a: &Advice) {
    for n in &a.notes { ui.label(RichText::new(n).color(WARN)); }
    heading(ui, "Passives");
    if a.passives.next.is_empty() && a.passives.ascendancy.is_empty() { ui.label(RichText::new("You have every passive in this build.").color(GOOD)); }
    if let Some(s) = a.passives.ascendancy.first() { step(ui, s, false); }
    for s in a.passives.next.iter().take(2) { step(ui, s, false); }
    ui.add_space(4.0);
    heading(ui, "Gems");
    if a.gems.is_empty() { ui.label(RichText::new("Your gems match this build.").color(GOOD)); }
    for t in a.gems.iter().take(3) { gem_tip(ui, t); }
    ui.add_space(4.0);
    heading(ui, "Gear");
    let mut wanted: Vec<_> = a.gear.iter().filter(|t| !t.lacking.is_empty() && !t.same).collect();
    if wanted.is_empty() { ui.label(RichText::new("Nothing to change that this build lists.").color(GOOD)); }
    // Empty slots first, then uniques the build relies on, then whatever is furthest off
    wanted.sort_by_key(|t| (t.have.is_some(), !t.want.unique, std::cmp::Reverse(t.lacking.len())));
    for t in wanted.into_iter().take(2) { gear(ui, t, false); }
}

fn passives(ui: &mut Ui, a: &Advice) {
    let p = &a.passives;
    ui.label(format!("{} of {} passives in this build taken.", p.done, p.total));
    if !p.ascendancy.is_empty() { heading(ui, "Ascendancy"); }
    for s in &p.ascendancy { step(ui, s, true); }
    if !p.next.is_empty() { heading(ui, "In this order"); }
    for s in &p.next { step(ui, s, true); }
    if !p.extra.is_empty() {
        heading(ui, "Not in this build");
        ui.label(RichText::new("You could refund these to follow it exactly.").color(DIM));
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for n in &p.extra {
            let name = tree().nodes[n].name.as_str();
            match counts.iter_mut().find(|c| c.0 == name) { Some(c) => c.1 += 1, None => counts.push((name, 1)) }
        }
        ui.label(counts.iter().map(|(n, c)| if *c > 1 { format!("{n} ×{c}") } else { n.to_string() }).collect::<Vec<_>>().join(", "));
    }
}

fn step(ui: &mut Ui, s: &Step, full: bool) {
    let t = tree();
    let goal = &t.nodes[s.path.last().expect("a path has an end")];
    card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&goal.name).strong().color(if goal.kind == Kind::Keystone { GOLD } else { TEXT }));
            let points = s.path.len();
            let set = match s.weapon_set { 0 => String::new(), n => format!(", weapon set {n}") };
            ui.label(RichText::new(format!("{points} {}{set}", if points == 1 { "point" } else { "points" })).color(DIM));
        });
        if s.path.len() > 1 {
            let way: Vec<_> = s.path[..s.path.len() - 1].iter().map(|n| t.nodes[n].name.as_str()).collect();
            ui.label(RichText::new(format!("Through {}", way.join(", "))).color(DIM));
        }
        for line in goal.stats.iter().flat_map(|l| l.lines()).take(if full { 20 } else { 4 }) { ui.label(line); }
        if s.detour { ui.label(RichText::new("Your tree doesn't connect the way the build's does, so check the route.").color(WARN)); }
    });
}

fn gems(ui: &mut Ui, a: &Advice) {
    if a.gems.is_empty() { ui.label(RichText::new("Your gems match this build.").color(GOOD)); }
    for t in &a.gems { gem_tip(ui, t); }
    if !a.extra_skills.is_empty() {
        heading(ui, "Not in this build");
        ui.label(a.extra_skills.join(", "));
    }
}

fn gem_tip(ui: &mut Ui, t: &GemTip) {
    card(ui, |ui| match t {
        GemTip::Skill(s) => {
            ui.label(RichText::new(format!("Add {}", s.name)).strong());
            if !s.supports.is_empty() { ui.label(format!("With {}", s.supports.join(", "))); }
        }
        GemTip::Supports { skill, add, remove } => {
            ui.label(RichText::new(skill).strong());
            ui.label(format!("Add {}", add.join(", ")));
            if !remove.is_empty() { ui.label(RichText::new(format!("The build doesn't use {}", remove.join(", "))).color(DIM)); }
        }
        GemTip::Level { skill, have, want } => {
            ui.label(RichText::new(skill).strong());
            ui.label(format!("Level {have} now, {want} in the build"));
        }
    });
}

fn gear(ui: &mut Ui, t: &GearTip, full: bool) {
    card(ui, |ui| {
        ui.label(RichText::new(&t.slot).strong().color(GOLD));
        ui.label(RichText::new(match &t.have { Some(h) => format!("Yours: {}", h.title()), None => "Yours: empty".into() }).color(DIM));
        ui.label(format!("Build: {}", t.want.title()));
        if t.same { ui.label(RichText::new("You have this unique.").color(GOOD)); return; }
        if t.lacking.is_empty() { ui.label(RichText::new("Yours has everything the build's does.").color(GOOD)); return; }
        for (want, have) in t.lacking.iter().take(if full { 20 } else { 4 }) {
            match have { Some(h) => ui.label(format!("• {want} (yours: {h})")), None => ui.label(format!("• {want}")) };
        }
    });
}
