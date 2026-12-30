//! The chat with Claude, and the guides.
use crate::app::{App, DIM, GOLD, GOOD, TEXT, Tab, WARN, card, heading};
use crate::chat::{self, Chat, Event, Message, Running};
use crate::guides::{self, Guide, Part};
use crate::keys;
use crate::settings::Settings;
use eframe::egui::{self, Color32, Key, RichText, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

const MAX_SHOTS: usize = 6;
const QUICK: [(&str, &str); 5] = [
    ("What next?", "Look at my character as it is now. What should I do next, in order? Give me the top three things."),
    ("How do I look?", "I updated my character. How does it look now, what changed, and what should I fix next?"),
    ("Spend my currency", "What should I buy with the currency I have? Check for free upgrades first, then give me the exact trade filters."),
    ("What to farm?", "What should I farm next with this character, and how should I set up the maps?"),
    ("Next tree points", "Which endgame tree points should I take next, going by my guide progress?"),
];

/// What a screenshot with no question asks.
const COMPARE: &str = "Which of these is best for my character, and is it worth buying over what I have?";

pub struct Ask {
    pub chat: Chat,
    draft: String,
    shots: Vec<Vec<u8>>,
    running: Option<Running>,
    /// The answer so far, and what Claude is doing.
    answer: String,
    doing: &'static str,
    md: CommonMarkCache,
}

impl Ask {
    pub fn new() -> Ask { Ask { chat: Chat::load(), draft: String::new(), shots: vec![], running: None, answer: String::new(), doing: "", md: CommonMarkCache::default() } }
}

/// The guides, and which one is open.
pub struct Shelf { guides: Vec<Guide>, open: usize, section: usize, paste: Option<String>, removing: bool }

impl Shelf {
    pub fn new() -> Shelf { Shelf { guides: guides::all(), open: 0, section: 0, paste: None, removing: false } }
    /// Done and next steps, for Claude.
    pub fn progress(&self, s: &Settings) -> String {
        let mut o = String::new();
        for g in &self.guides {
            for x in &g.sections {
                let steps: Vec<&String> = x.parts.iter().filter_map(|p| match p { Part::Step(t) => Some(t), _ => None }).collect();
                if steps.is_empty() { continue; }
                let (done, left): (Vec<_>, Vec<_>) = steps.into_iter().partition(|t| s.ticked.contains(&key(g, &x.title, t)));
                let list = |v: &[&String]| v.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(" | ");
                o += &format!("{} / {}: done: {}. Next: {}\n", g.title, x.title, if done.is_empty() { "nothing ticked".into() } else { list(&done) }, list(&left[..left.len().min(3)]));
            }
        }
        o
    }
}

fn key(g: &Guide, section: &str, step: &str) -> String { format!("{} / {section} / {step}", g.title) }

impl App {
    /// Takes in whatever Claude has said since the last frame.
    pub fn hear(&mut self) {
        while let Some(e) = self.ask.running.as_ref().and_then(|r| r.events.try_recv().ok()) {
            match e {
                Event::Session(id) => self.ask.chat.set_session(id),
                Event::Text(t) => { self.ask.answer.push_str(&t); self.ask.doing = ""; }
                Event::Working(w) => self.ask.doing = w,
                Event::Done(r) => {
                    self.ask.running = None;
                    let so_far = std::mem::take(&mut self.ask.answer);
                    match r {
                        Ok(t) => self.ask.chat.messages.push(Message { mine: false, text: if t.trim().is_empty() { so_far } else { t }, shots: 0 }),
                        Err(e) => {
                            // Put the question back, so nothing has to be typed again
                            if let Some(m) = self.ask.chat.messages.pop() { if self.ask.draft.is_empty() { self.ask.draft = m.text; } }
                            self.ask.chat.failed();
                            self.fail(e);
                        }
                    }
                    if let Err(e) = self.ask.chat.save() { self.fail(e); }
                }
            }
        }
    }

    pub fn add_shot(&mut self, s: Option<Vec<u8>>) {
        self.tab = Tab::Ask;
        match s {
            None => self.fail(format!("There's no picture on the clipboard. Copy one with Win+Shift+S, then press {}.", self.s.shot_key)),
            Some(s) if self.ask.shots.contains(&s) => self.say("That screenshot is already added."),
            Some(_) if self.ask.shots.len() >= MAX_SHOTS => self.fail(format!("That's the most screenshots for one question ({MAX_SHOTS}).")),
            Some(s) => { self.ask.shots.push(s); self.say(format!("Screenshot {} added.", self.ask.shots.len())); }
        }
    }

    fn send(&mut self, ctx: &egui::Context, text: String) {
        if self.ask.running.is_some() { return; }
        let text = match text.trim() {
            "" if self.ask.shots.is_empty() => return,
            "" => COMPARE.to_string(),
            t => t.to_string(),
        };
        let state = self.state();
        let wake = { let ctx = ctx.clone(); move || ctx.request_repaint() };
        match self.ask.chat.ask(&text, &state, &self.ask.shots, &self.s.model, wake) {
            Ok(r) => {
                self.ask.running = Some(r);
                self.ask.draft.clear();
                self.ask.shots.clear();
                self.ask.answer.clear();
                self.ask.doing = "Thinking…";
                self.say("");
            }
            Err(e) => { self.ask.draft = text; self.fail(e); }
        }
    }

    pub fn ask_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let busy = self.ask.running.is_some();
        egui::TopBottomPanel::bottom("compose").frame(egui::Frame::new()).show_separator_line(false).show_inside(ui, |ui| {
            ui.add_space(4.0);
            if !busy {
                ui.horizontal_wrapped(|ui| for (name, q) in QUICK { if ui.small_button(name).on_hover_text(q).clicked() { self.send(&ctx, q.into()); } });
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Currency").color(DIM));
                if ui.add(egui::TextEdit::singleline(&mut self.s.currency).desired_width(f32::INFINITY).hint_text("For example 1 div, 139 chaos, 212 ex")).lost_focus() { self.save(); }
            });
            if !self.ask.shots.is_empty() {
                ui.horizontal(|ui| {
                    let n = self.ask.shots.len();
                    ui.label(RichText::new(format!("{n} screenshot{} ready to send", if n == 1 { "" } else { "s" })).color(GOOD));
                    if !busy && ui.small_button("Which is best?").on_hover_text(COMPARE).clicked() { self.send(&ctx, COMPARE.into()); }
                    if ui.small_button("Clear").clicked() { self.ask.shots.clear(); }
                });
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
            let hint = "Ask anything. Enter sends.";
            let edit = ui.add(egui::TextEdit::multiline(&mut self.ask.draft).desired_rows(2).desired_width(f32::INFINITY).hint_text(hint)
                .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)));
            if enter && edit.has_focus() { let t = std::mem::take(&mut self.ask.draft); self.send(&ctx, t); }
            ui.horizontal(|ui| {
                if busy {
                    if ui.button("Stop").clicked() {
                        self.ask.running = None;
                        let t = std::mem::take(&mut self.ask.answer);
                        self.ask.chat.messages.push(Message { mine: false, text: format!("{}\n\n*Stopped.*", t.trim()), shots: 0 });
                        self.ask.chat.failed();
                    }
                } else if ui.button("Send").clicked() { let t = std::mem::take(&mut self.ask.draft); self.send(&ctx, t); }
                if ui.button("Add screenshot").on_hover_text(format!("Copy one with Win+Shift+S first. {} does the same.", self.s.shot_key)).clicked() { let s = keys::picture(); self.add_shot(s); }
                if ui.add_enabled(!busy && !self.ask.chat.messages.is_empty(), egui::Button::new("New chat")).clicked() {
                    self.ask.chat = Chat::default();
                    if let Err(e) = self.ask.chat.save() { self.fail(e); }
                }
            });
        });
        let mut keep = None;
        egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            if self.ask.chat.messages.is_empty() && !busy {
                heading(ui, "Ask about your character");
                ui.label(match &self.s.me_when { _ if self.s.me.is_empty() => format!("Press {} to let Claude see your character.", self.s.refresh_key), w if !w.is_empty() => format!("Claude can see your character as of {w}. Press {} to update it.", self.s.refresh_key), _ => format!("Claude can see your character as last read. Press {} to update it.", self.s.refresh_key) });
                ui.add_space(4.0);
                ui.label("To compare items, copy each one with Win+Shift+S and press the screenshot key. Then press Send.");
            }
            for (i, m) in self.ask.chat.messages.iter().enumerate() {
                if m.mine {
                    egui::Frame::new().fill(Color32::from_rgb(58, 46, 24)).corner_radius(4).inner_margin(8).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(&m.text);
                        if m.shots > 0 { ui.label(RichText::new(format!("{} screenshot{}", m.shots, if m.shots == 1 { "" } else { "s" })).color(DIM)); }
                    });
                } else {
                    ui.push_id(i, |ui| {
                        CommonMarkViewer::new().show(ui, &mut self.ask.md, &m.text);
                        if ui.small_button("Save as guide").on_hover_text("Keeps this answer under Guides").clicked() { keep = Some(m.text.clone()); }
                    });
                }
                ui.add_space(6.0);
            }
            if busy {
                if !self.ask.answer.is_empty() { CommonMarkViewer::new().show(ui, &mut self.ask.md, &self.ask.answer); }
                if !self.ask.doing.is_empty() { ui.horizontal(|ui| { ui.spinner(); ui.label(RichText::new(self.ask.doing).color(DIM)); }); }
            }
        });
        if let Some(t) = keep { self.keep(&t); }
    }

    fn keep(&mut self, text: &str) {
        match guides::add(text) {
            Ok(title) => { self.shelf.guides = guides::all(); self.say(format!("Saved to Guides as “{title}”.")); }
            Err(e) => self.fail(e),
        }
    }

    pub fn guides_ui(&mut self, ui: &mut Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            let titles: Vec<String> = self.shelf.guides.iter().map(|g| g.title.clone()).collect();
            let before = self.shelf.open;
            egui::ComboBox::from_id_salt("guide").width(220.0).selected_text(titles.get(before).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                for (i, t) in titles.iter().enumerate() { ui.selectable_value(&mut self.shelf.open, i, t); }
            });
            if before != self.shelf.open { self.shelf.section = 0; self.shelf.removing = false; }
            if ui.button("Add").on_hover_text("Paste a guide of your own").clicked() { self.shelf.paste = if self.shelf.paste.is_some() { None } else { Some(String::new()) }; }
            if self.shelf.guides.get(self.shelf.open).is_some_and(|g| g.file.is_some()) {
                if self.shelf.removing {
                    if ui.button(RichText::new("Remove it?").color(WARN)).clicked() {
                        let r = guides::remove(&self.shelf.guides[self.shelf.open]);
                        self.shelf = Shelf::new();
                        if let Err(e) = r { self.fail(e); }
                    }
                } else if ui.button("Remove").clicked() { self.shelf.removing = true; }
            }
        });
        if let Some(mut t) = self.shelf.paste.take() {
            ui.label(RichText::new("Paste text or Markdown. “## ” starts a section and “- [ ] ” makes a step you can tick.").color(DIM));
            egui::ScrollArea::vertical().max_height(140.0).id_salt("paste").show(ui, |ui| ui.add(egui::TextEdit::multiline(&mut t).desired_rows(4).desired_width(f32::INFINITY)));
            if ui.add_enabled(!t.trim().is_empty(), egui::Button::new("Save guide")).clicked() { self.keep(&t); } else { self.shelf.paste = Some(t); }
        }
        let Some(g) = self.shelf.guides.get(self.shelf.open) else { return };
        if g.sections.len() > 1 {
            ui.horizontal_wrapped(|ui| for (i, s) in g.sections.iter().enumerate() { ui.selectable_value(&mut self.shelf.section, i, &s.title); });
            ui.separator();
        }
        let Some(s) = g.sections.get(self.shelf.section) else { return };
        egui::ScrollArea::vertical().auto_shrink(false).id_salt((self.shelf.open, self.shelf.section)).show(ui, |ui| {
            let mut next = true;
            for (i, p) in s.parts.iter().enumerate() {
                match p {
                    Part::Text(t) => { ui.push_id(i, |ui| CommonMarkViewer::new().show(ui, &mut self.ask.md, t)); }
                    Part::Step(t) => {
                        let k = key(g, &s.title, t);
                        let mut on = self.s.ticked.contains(&k);
                        // The first open step is the one to do now
                        let colour = if on { DIM } else if std::mem::take(&mut next) { GOLD } else { TEXT };
                        let text = RichText::new(t.replace("**", "")).color(colour);
                        if { let label = if on { text.strikethrough() } else { text }; ui.checkbox(&mut on, label).changed() } {
                            if on { self.s.ticked.insert(k); } else { self.s.ticked.remove(&k); }
                            changed = true;
                        }
                    }
                }
            }
        });
        if changed { self.save(); }
    }

    pub fn setup_claude(&mut self, ui: &mut Ui) {
        heading(ui, "Claude");
        match chat::find() {
            Some(_) => {
                ui.label("Questions go through Claude Code on this computer and use your Claude plan's limits.");
                if ui.button("Open Claude Code to sign in").clicked() && !chat::open_terminal() { self.fail("Couldn't open Claude Code."); }
            }
            None => card(ui, |ui| {
                ui.label(RichText::new("Claude Code isn't installed on this computer.").color(WARN));
                ui.label("The Ask tab needs it. In PowerShell, run:");
                ui.horizontal(|ui| {
                    const INSTALL: &str = "irm https://claude.ai/install.ps1 | iex";
                    ui.monospace(INSTALL);
                    if ui.small_button("Copy").clicked() { ui.ctx().copy_text(INSTALL.into()); }
                });
                ui.label("Then run claude once and sign in with your Claude account.");
            }),
        }
        ui.horizontal(|ui| {
            ui.label("Model");
            let before = self.s.model.clone();
            egui::ComboBox::from_id_salt("model").selected_text(if before.is_empty() { "Claude Code's default" } else { &before }).show_ui(ui, |ui| {
                for (v, name) in [("", "Claude Code's default"), ("opus", "opus"), ("sonnet", "sonnet"), ("haiku", "haiku (fastest)")] { ui.selectable_value(&mut self.s.model, v.to_string(), name); }
            });
            if before != self.s.model { self.save(); }
        });
        ui.label("Notes Claude should always know");
        egui::ScrollArea::vertical().max_height(110.0).id_salt("notes").show(ui, |ui| {
            if ui.add(egui::TextEdit::multiline(&mut self.s.notes).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your goals, items to keep, what you're saving for…")).lost_focus() { self.save(); }
        });
        ui.add_space(8.0);
    }
}
