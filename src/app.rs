//! The overlay window.
use crate::ask::{Ask, Shelf};
use crate::build::{self, Build};
use crate::chat;
use crate::compare::{self, Advice, GearTip, GemTip, Step};
use crate::data::{Kind, tree};
use crate::keys::{self, Event, Keys};
use crate::rates::Keeper;
use crate::settings::{self, Settings};
use crate::written::Written;
use eframe::egui::{self, Color32, RichText, Ui};
use std::sync::mpsc::{Receiver, channel};

pub const GOLD: Color32 = Color32::from_rgb(214, 178, 106);
pub const DIM: Color32 = Color32::from_rgb(158, 151, 138);
pub const TEXT: Color32 = Color32::from_rgb(232, 226, 214);
pub const GOOD: Color32 = Color32::from_rgb(140, 196, 126);
pub const WARN: Color32 = Color32::from_rgb(232, 142, 96);
const BACK: Color32 = Color32::from_rgba_premultiplied(18, 16, 14, 238);
pub const CARD: Color32 = Color32::from_rgb(33, 30, 26);

#[derive(PartialEq, Clone, Copy)]
pub enum Tab { Ask, Guides, Rates, Build, Setup }

#[derive(PartialEq, Clone, Copy)]
enum Page { Worn, Next, Passives, Gems, Gear }

pub struct App {
    pub s: Settings,
    goal: Option<Build>,
    me: Option<Build>,
    advice: Option<Advice>,
    pub tab: Tab,
    page: Page,
    pub ask: Ask,
    pub shelf: Shelf,
    pub rates: Keeper,
    /// What to convert under Rates.
    pub convert: String,
    pub written: Written,
    keys: Keys,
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
        style(&cc.egui_ctx);
        let s = settings::load();
        let ctx = cc.egui_ctx.clone();
        let keys = Keys::start(handle(cc), [&s.refresh_key, &s.hide_key, &s.shot_key], move || ctx.request_repaint());
        let mut app = App {
            goal: read(&s.who.goal), me: read(&s.who.me), ask: Ask::new(s.who.id), written: Written::load(s.who.id), s, advice: None, tab: Tab::Ask, page: Page::Worn, shelf: Shelf::new(), rates: Keeper::new(), convert: String::new(), keys, status: Default::default(),
            paste: String::new(), waiting: false, odd: String::new(), removing: false, download: None,
        };
        app.update_advice();
        // The guide that comes with the program may have changed since the last run
        app.reshelve();
        app
    }

    pub fn say(&mut self, text: impl Into<String>) { self.status = (text.into(), false); }
    pub fn fail(&mut self, text: impl Into<String>) { self.status = (text.into(), true); }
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
    fn switcher(&mut self, ui: &mut Ui) {
        let now = self.title();
        let mut to = None;
        ui.add_enabled_ui(!self.ask.busy(), |ui| {
            egui::ComboBox::from_id_salt("character").width((ui.available_width() - 160.0).clamp(60.0, 170.0)).truncate().selected_text(&now).show_ui(ui, |ui| {
                let mut all: Vec<(u32, String)> = self.s.others.iter().map(|c| (c.id, c.title(None))).collect();
                all.push((self.s.who.id, now.clone()));
                all.sort();
                for (id, t) in all { if ui.selectable_label(id == self.s.who.id, t).clicked() && id != self.s.who.id { to = Some(Some(id)); } }
                ui.separator();
                if ui.selectable_label(false, "New character").clicked() { to = Some(None); }
            }).response.on_disabled_hover_text("Wait for the answer, or press Stop, to switch characters");
        });
        match to {
            Some(Some(id)) => if self.s.switch(id) { self.arrive(); },
            Some(None) => {
                self.s.add();
                self.tab = Tab::Setup;
                self.arrive();
                self.say("New character added. Give it a name here, and its guide and link when you have them.");
            }
            None => {}
        }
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

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.panel_fill = Color32::TRANSPARENT;
        s.visuals.selection.bg_fill = Color32::from_rgb(92, 72, 34);
        s.visuals.selection.stroke.color = TEXT;
        s.visuals.extreme_bg_color = Color32::from_rgb(12, 11, 10);
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        for f in s.text_styles.values_mut() { f.size += 1.0; }
    });
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(e) = self.keys.events.try_recv() {
            match e {
                Event::Refresh(clip) => self.refresh(clip),
                Event::Shot(s) => self.add_shot(s),
                Event::Taken(key) => { self.tab = Tab::Setup; self.fail(format!("Another program already uses {key}. Choose a different key.")); }
            }
        }
        self.hear();
        if let Some((name, result)) = self.download.as_ref().and_then(|(n, rx)| Some((n.clone(), rx.try_recv().ok()?))) {
            self.download = None;
            match result { Ok(code) => self.set_goal(code, name), Err(e) => self.fail(e) }
        }
        let frame = egui::Frame::new().fill(BACK).stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(84, 68, 40))).corner_radius(6).inner_margin(12);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            self.header(ui);
            if !self.status.0.is_empty() {
                ui.label(RichText::new(&self.status.0).color(if self.status.1 { WARN } else { GOLD }));
            }
            ui.separator();
            match self.tab {
                Tab::Ask => self.ask_ui(ui),
                Tab::Guides => self.guides_ui(ui),
                Tab::Rates => self.rates_ui(ui),
                Tab::Build => self.build_ui(ui),
                Tab::Setup => { egui::ScrollArea::vertical().id_salt(("setup", self.s.who.id)).auto_shrink(false).show(ui, |ui| { ui.push_id(self.s.who.id, |ui| self.setup(ui)); }); }
            }
        });
        resize_grip(ctx);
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
        let mut title = 0.0;
        let bar = ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new("Build Helper").color(GOLD).strong().size(17.0)).selectable(false));
            title = ui.min_rect().right();
            self.switcher(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Quit").clicked() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); }
                if ui.button(format!("Hide ({})", self.s.hide_key)).clicked() { self.keys.hide(); }
            });
        });
        // The name moves the window
        let mut free = bar.response.rect;
        free.set_right(title);
        if ui.interact(free, ui.id().with("move"), egui::Sense::drag()).drag_started() { ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag); }
        ui.horizontal(|ui| {
            for (t, name) in [(Tab::Ask, "Ask"), (Tab::Guides, "Guides"), (Tab::Rates, "Rates"), (Tab::Build, "Build"), (Tab::Setup, "Setup")] {
                ui.selectable_value(&mut self.tab, t, name);
            }
        });
    }

    fn build_ui(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| for (p, name) in [(Page::Worn, "My items"), (Page::Next, "Next"), (Page::Passives, "Passives"), (Page::Gems, "Gems"), (Page::Gear, "Gear")] { ui.selectable_value(&mut self.page, p, name); });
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

    fn setup(&mut self, ui: &mut Ui) {
        self.setup_character(ui);
        self.setup_guide(ui);
        heading(ui, "Compare with a build (optional)");
        if self.goal.is_some() { ui.label(RichText::new(format!("Following: {}", self.s.who.goal_name)).color(GOOD)); }
        ui.label(RichText::new("Paste a Path of Building code, the contents of a Build Planner (.build) file, or a Maxroll, pobb.in or pob.codes link.").color(DIM));
        ui.add(egui::TextEdit::multiline(&mut self.paste).desired_rows(2).desired_width(f32::INFINITY).hint_text("Paste here"));
        ui.horizontal(|ui| {
            let ready = !self.paste.trim().is_empty() && self.download.is_none();
            if ui.add_enabled(ready, egui::Button::new("Load build")).clicked() { self.load_goal(&ui.ctx().clone()); }
            if ui.button("Load newest .build file").on_hover_text("From the game's Build Planner folder").clicked() { self.paste_newest_file(); }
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
                    egui::ComboBox::from_id_salt(what).width(200.0).selected_text(titles.get(*i).cloned().unwrap_or_default()).show_ui(ui, |ui| {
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
                egui::ComboBox::from_id_salt(what).width(90.0).selected_text(key.clone()).show_ui(ui, |ui| {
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
        ui.add_space(10.0);
        ui.label(RichText::new("The game must be in Windowed Fullscreen for this window to show over it.").color(DIM));
        ui.label(RichText::new(format!("Passive tree {}. This product isn't affiliated with or endorsed by Grinding Gear Games in any way.", tree().version)).color(DIM).small());
    }

    fn setup_character(&mut self, ui: &mut Ui) {
        heading(ui, "This character");
        ui.horizontal(|ui| {
            ui.label("Name");
            let hint = settings::Character { name: String::new(), ..self.s.who.clone() }.title(self.me.as_ref());
            if ui.add(egui::TextEdit::singleline(&mut self.s.who.name).desired_width(200.0).char_limit(40).hint_text(RichText::new(hint).color(DIM))).lost_focus() { self.save(); }
            if self.s.others.is_empty() || self.ask.busy() { return; }
            if !self.removing { if ui.button("Remove").clicked() { self.removing = true; } }
            else if ui.button(RichText::new("Remove it?").color(WARN)).clicked() { self.remove(); }
        });
        ui.label(RichText::new("The address of your character's page on poe.ninja.").color(DIM));
        if ui.add(egui::TextEdit::singleline(&mut self.s.who.profile).desired_width(f32::INFINITY).hint_text("https://poe.ninja/poe2/profile/…/character/…")).lost_focus() {
            self.s.who.profile = self.s.who.profile.trim().split(['?', '#']).next().unwrap_or("").trim_end_matches("/passive-tree").to_string();
            if self.s.who.profile.is_empty() || settings::valid_profile(&self.s.who.profile) { self.save(); } else { self.fail("That isn't a poe.ninja Path of Exile 2 character link."); }
        }
        let key = &self.s.refresh_key;
        ui.label(format!("Press {key} to open that page. Refresh your character there, copy its Path of Building code, and press {key} again."));
        ui.label("Notes Claude should always know about this character");
        egui::ScrollArea::vertical().max_height(110.0).id_salt("notes").show(ui, |ui| {
            if ui.add(egui::TextEdit::multiline(&mut self.s.who.notes).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your goals, items to keep, what you're saving for…")).lost_focus() { self.save(); }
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

pub fn heading(ui: &mut Ui, t: &str) { ui.label(RichText::new(t).color(GOLD).strong().size(16.0)); }
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(CARD).corner_radius(4).inner_margin(8).show(ui, |ui| { ui.set_width(ui.available_width()); ui.spacing_mut().item_spacing.y = 3.0; add(ui) });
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
