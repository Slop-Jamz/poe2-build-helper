//! The chat with Claude, and the guides.
use crate::app::{App, DIM, GOLD, GOOD, TEXT, Tab, WARN, card, heading, now};
use crate::chat::{self, Chat, Event, Message, Page, Running};
use crate::guides::{self, Guide, Part};
use crate::keys;
use crate::rates;
use crate::settings::{self, Settings};
use crate::skin::{self, Worn};
use eframe::egui::{self, Key, RichText, Ui};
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
    pub draft: String,
    /// Put the keyboard in the question box, at its end.
    focus: bool,
    shots: Vec<Vec<u8>>,
    running: Option<Running>,
    /// What Claude has looked up for the answer so far.
    pages: Vec<Page>,
    /// The next message says what was wrong with the last answer.
    wrong: bool,
    /// The answer so far, and what Claude is doing.
    answer: String,
    doing: &'static str,
    md: CommonMarkCache,
}

impl Ask {
    pub fn busy(&self) -> bool { self.running.is_some() }
    pub fn new(id: u32) -> Ask { Ask { chat: Chat::load(&chat::ADVISER, id), draft: String::new(), focus: false, shots: vec![], running: None, pages: vec![], wrong: false, answer: String::new(), doing: "", md: CommonMarkCache::default() } }
}

/// The rule an answer ends with, if it does.
pub fn rule_in(text: &str) -> Option<&str> {
    text.lines().rev().find_map(|l| l.trim().trim_matches('*').strip_prefix("RULE:")).map(|t| t.trim().trim_matches('*').trim()).filter(|t| !t.is_empty() && t.len() < 300)
}

/// One answer in the log.
fn record(when: &str, asked: &str, pages: &[Page], answer: &str) -> String {
    let pages: String = pages.iter().map(|p| format!("  {}\r\n", p.line())).collect();
    format!("==== {when}\r\nASKED: {asked}\r\nPAGES:\r\n{}ANSWER:\r\n{}\r\n\r\n", if pages.is_empty() { "  none\r\n" } else { &pages }, answer.replace('\n', "\r\n"))
}

/// The guides, and which one is open.
pub struct Shelf { guides: Vec<Guide>, open: usize, section: usize, paste: Option<String>, removing: bool, /// The change to this section is to go
    dropping: bool }

impl Shelf {
    pub fn new() -> Shelf { Shelf { guides: guides::all(), open: 0, section: 0, paste: None, removing: false, dropping: false } }
    /// The guide of that name, or the one that comes with the program.
    fn at(&self, title: &str) -> &Guide { self.guides.iter().find(|g| g.title.eq_ignore_ascii_case(title.trim())).unwrap_or(&self.guides[0]) }
    /// A short section name for an answer, one the guide doesn't have yet.
    fn fresh(&self, g: &Guide, text: &str) -> String {
        let first = text.lines().map(|l| l.trim_start_matches(['#', '*', '-', ' ']).replace("**", "")).find(|l| !l.trim().is_empty()).unwrap_or_default();
        let mut name = String::new();
        for w in first.split_whitespace() { if !name.is_empty() && name.len() + w.len() > 24 { break; } if !name.is_empty() { name.push(' '); } name.extend(w.chars().take(24)); }
        let name = name.trim_end_matches(['.', ',', ':']).to_string();
        let name = if name.is_empty() { "Notes".to_string() } else { name };
        (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} {n}") }).find(|n| g.find(n).is_none()).unwrap_or(name)
    }
    /// Done and next steps, for Claude.
    pub fn progress(&self, s: &Settings) -> String {
        let mut o = String::new();
        for g in &self.guides {
            for x in &g.sections {
                let steps: Vec<&String> = x.steps().collect();
                if steps.is_empty() { continue; }
                let (done, left): (Vec<_>, Vec<_>) = steps.into_iter().partition(|t| s.ticked.contains(&guides::key(&g.title, &x.title, t)));
                let list = |v: &[&String]| v.iter().map(|t| t.as_str()).collect::<Vec<_>>().join(" | ");
                o += &format!("{} / {}: done: {}. Next: {}\n", g.title, x.title, if done.is_empty() { "nothing ticked".into() } else { list(&done) }, list(&left[..left.len().min(3)]));
            }
        }
        o
    }
}

/// 950, 12,400 or 1.3 million.
fn short(n: u64) -> String {
    match n { 0..=999 => n.to_string(), 1000..=999_949 => { let n = if n < 10_000 { n } else { (n + 50) / 100 * 100 }; format!("{},{:03}", n / 1000, n % 1000) } _ => format!("{:.1} million", n as f64 / 1e6) }
}

/// 45 min, 2 h 10 min or 5 days.
fn wait(s: u64) -> String {
    match s { 0..=3599 => format!("{} min", (s / 60).max(1)), 3600..=86399 => format!("{} h {} min", s / 3600, s % 3600 / 60), 86400..=172799 => format!("1 day {} h", s % 86400 / 3600), _ => format!("{} days", s / 86400) }
}

#[cfg(test)]
#[test]
fn usage_in_words() {
    assert_eq!([950, 1448, 12_449, 999_949, 1_300_000].map(short), ["950", "1,448", "12,400", "999,900", "1.3 million"]);
    assert_eq!([20, 2700, 7800, 90_000, 440_000].map(wait), ["1 min", "45 min", "2 h 10 min", "1 day 1 h", "5 days"]);
}

impl App {
    /// Takes in whatever Claude has said since the last frame.
    pub fn hear(&mut self) {
        while let Some(e) = self.ask.running.as_ref().and_then(|r| r.events.try_recv().ok()) {
            match e {
                Event::Session(id) => self.ask.chat.set_session(id),
                Event::Used(t, all) => { self.used.asked[0] += 1; let t = self.ask.chat.count(t, all); self.used.add(0, t); }
                Event::Limits(l) => self.used.limits = l,
                Event::Text(t) => { self.ask.answer.push_str(&t); self.ask.doing = ""; }
                Event::Working(w) => self.ask.doing = w,
                Event::Looked(p) => self.ask.pages.push(p),
                Event::Failed(id) => if let Some(p) = self.ask.pages.iter_mut().find(|p| p.id == id) { p.failed = true; },
                Event::Done(r) => {
                    self.ask.running = None;
                    let so_far = std::mem::take(&mut self.ask.answer);
                    let pages = std::mem::take(&mut self.ask.pages);
                    match r {
                        Ok(t) => {
                            let text = if t.trim().is_empty() { so_far } else { t };
                            let asked = self.ask.chat.messages.last().map_or("", |m| &m.text);
                            settings::log(&record(&now(), asked, &pages, &text));
                            self.ask.chat.messages.push(Message { mine: false, text, shots: 0, pages });
                        }
                        Err(e) => {
                            // Put the question back, so nothing has to be typed again
                            if let Some(m) = self.ask.chat.messages.pop() { if self.ask.draft.is_empty() { self.ask.draft = m.text; } }
                            self.ask.chat.failed();
                            self.fail(e);
                        }
                    }
                    if let Err(e) = self.ask.chat.save(&chat::ADVISER, self.s.who.id) { self.fail(e); }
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
        let aside = match self.ask.chat.messages.iter().rev().find(|m| !m.mine) {
            Some(m) if self.ask.wrong => format!("\n\n(This is about your last answer, which was wrong. For it you used:\n{})", if m.pages.is_empty() { "nothing, so it came from memory or the game state".into() } else { m.pages.iter().map(Page::line).collect::<Vec<_>>().join("\n") }),
            _ => String::new(),
        };
        let about = [("game_state", self.state()), ("build_guide", self.written.describe(&self.s.who.guide_url)), ("exchange_rates", self.rates.rates.describe()), ("guides", guides::describe(&self.shelf.guides))];
        // A few frames a second are plenty, and every one costs the game a little
        let wake = { let ctx = ctx.clone(); move || ctx.request_repaint_after(std::time::Duration::from_millis(200)) };
        match self.ask.chat.ask(&chat::ADVISER, &text, &aside, &about, &self.ask.shots, &self.s.model, wake) {
            Ok(r) => {
                self.ask.running = Some(r);
                self.ask.draft.clear();
                self.ask.shots.clear();
                self.ask.answer.clear();
                self.ask.pages.clear();
                self.ask.wrong = false;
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
            // A very low window has no room for them
            if !busy && ctx.content_rect().height() >= 480.0 {
                ui.horizontal_wrapped(|ui| for (name, q) in QUICK { if ui.act_small(name).on_hover_text(q).clicked() { self.send(&ctx, q.into()); } });
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("Currency").color(DIM));
                if ui.field(egui::TextEdit::singleline(&mut self.s.currency).desired_width(f32::INFINITY).hint_text("For example 1 div, 139 chaos, 212 ex")).lost_focus() { self.save(); }
            });
            self.rates.freshen(&self.s.who.profile, { let ctx = ctx.clone(); move || ctx.request_repaint() });
            if let Some(h) = self.rates.rates.headline() {
                let mine = self.rates.rates.total(&self.s.currency).map(|(ex, unknown)| format!("You have about {}{}. ", self.rates.rates.worth(ex), if unknown.is_empty() { String::new() } else { format!(", without {}", unknown.join(", ")) })).unwrap_or_default();
                if ui.add(egui::Label::new(RichText::new(format!("{mine}{h}")).color(DIM).small()).sense(egui::Sense::click())).on_hover_text("Show all rates").clicked() { self.tab = Tab::Rates; self.stash.open = false; }
            }
            if !self.ask.shots.is_empty() {
                ui.horizontal(|ui| {
                    let n = self.ask.shots.len();
                    ui.label(RichText::new(format!("{n} screenshot{} ready to send", if n == 1 { "" } else { "s" })).color(GOOD));
                    if !busy && ui.act_small("Which is best?").on_hover_text(COMPARE).clicked() { self.send(&ctx, COMPARE.into()); }
                    if ui.act_small("Clear").clicked() { self.ask.shots.clear(); }
                });
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
            let hint = if self.ask.wrong { "What was wrong with it? Enter sends." } else { "Ask anything. Enter sends." };
            let edit = ui.field(egui::TextEdit::multiline(&mut self.ask.draft).id_salt("question").desired_rows(2).desired_width(f32::INFINITY).hint_text(hint)
                .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, Key::Enter)));
            if std::mem::take(&mut self.ask.focus) {
                edit.request_focus();
                let mut state = egui::TextEdit::load_state(ui.ctx(), edit.id).unwrap_or_default();
                state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(self.ask.draft.chars().count()))));
                state.store(ui.ctx(), edit.id);
            }
            if enter && edit.has_focus() { let t = std::mem::take(&mut self.ask.draft); self.send(&ctx, t); }
            ui.horizontal(|ui| {
                if busy {
                    if ui.act("Stop").clicked() {
                        self.ask.running = None;
                        let t = std::mem::take(&mut self.ask.answer);
                        self.ask.chat.messages.push(Message { mine: false, text: format!("{}\n\n*Stopped.*", t.trim()), shots: 0, pages: std::mem::take(&mut self.ask.pages) });
                        self.ask.chat.failed();
                    }
                } else if ui.act("Send").clicked() { let t = std::mem::take(&mut self.ask.draft); self.send(&ctx, t); }
                if ui.act("Add screenshot").on_hover_text(format!("Copy one with Win+Shift+S first. {} does the same.", self.s.shot_key)).clicked() { let s = keys::picture(); self.add_shot(s); }
                if ui.act_if(!busy && !self.ask.chat.messages.is_empty(), "New chat").clicked() {
                    self.ask.chat = Chat::default();
                    self.ask.wrong = false;
                    if let Err(e) = self.ask.chat.save(&chat::ADVISER, self.s.who.id) { self.fail(e); }
                }
            });
        });
        let (mut keep, mut put, mut wrong, mut rule) = (None, None, false, None);
        let last = self.ask.chat.messages.len().saturating_sub(1);
        egui::ScrollArea::vertical().auto_shrink(false).id_salt("chat").stick_to_bottom(true).show(ui, |ui| {
            if self.ask.chat.messages.is_empty() && !busy {
                heading(ui, "Ask about your character");
                ui.label(match &self.s.who.me_when { _ if self.s.who.me.is_empty() => format!("Press {} to let Claude see your character.", self.s.refresh_key), w if !w.is_empty() => format!("Claude can see your character as of {w}. Press {} to update it.", self.s.refresh_key), _ => format!("Claude can see your character as last read. Press {} to update it.", self.s.refresh_key) });
                ui.add_space(4.0);
                if self.s.who.me.is_empty() { ui.label("For a new character you can also just ask, for example which build to start with. Its guide, link and notes go in Setup."); }
                ui.label("To compare items, copy each one with Win+Shift+S and press the screenshot key. Then press Send.");
            }
            for (i, m) in self.ask.chat.messages.iter().enumerate() {
                if m.mine {
                    skin::card(ui, true, |ui| {
                        ui.label(&m.text);
                        if m.shots > 0 { ui.label(RichText::new(format!("{} screenshot{}", m.shots, if m.shots == 1 { "" } else { "s" })).color(DIM)); }
                    });
                } else {
                    ui.push_id(i, |ui| {
                        CommonMarkViewer::new().show(ui, &mut self.ask.md, &guides::shown(&m.text));
                        ui.horizontal_wrapped(|ui| {
                            let offers = guides::offers(&m.text);
                            for o in &offers {
                                let g = self.shelf.at(&o.guide);
                                let (now, new) = (g.find(&o.section).map(|s| s.steps().count()), o.text.lines().filter(|l| l.trim_start().starts_with("- [")).count());
                                let (name, hover) = match now {
                                    Some(n) => (format!("Update {} in {}", o.section, g.title), format!("Replaces that section: {n} steps now, {new} after. Ticks carry over, and Guides can undo it.")),
                                    None => (format!("Add {} to {}", o.section, g.title), format!("A new section with {new} steps")),
                                };
                                if ui.act_small(RichText::new(name).color(GOOD)).on_hover_text(hover).clicked() { put = Some(o.clone()); }
                            }
                            if offers.is_empty() {
                                egui::containers::menu::MenuButton::from_button(egui::Button::new("Save to guides").small()).ui(ui, |ui| {
                                    for g in &self.shelf.guides { if ui.button(format!("Add to {}", g.title)).clicked() { put = Some(guides::Offer { guide: g.title.clone(), section: self.shelf.fresh(g, &m.text), text: m.text.clone() }); ui.close(); } }
                                    ui.separator();
                                    if ui.button("As a new guide").clicked() { keep = Some(m.text.clone()); ui.close(); }
                                });
                            }
                            if i == last && !busy && ui.act_small("This is wrong").on_hover_text("Say what's wrong, and Claude checks its pages again").clicked() { wrong = true; }
                            if let Some(t) = rule_in(&m.text).filter(|t| !self.s.who.notes.contains(t)) && ui.act_small("Remember the rule").on_hover_text(format!("Adds to the notes Claude always sees:\n{t}")).clicked() { rule = Some(t.to_string()); }
                        });
                        if !m.pages.is_empty() {
                            egui::CollapsingHeader::new(RichText::new(format!("Pages used ({})", m.pages.len())).color(DIM).small()).id_salt("pages").show(ui, |ui| for p in &m.pages {
                                if p.search { ui.label(RichText::new(p.line()).color(DIM)); }
                                else if ui.link(p.line()).clicked() && settings::valid_page(&p.what) { keys::open_page(&p.what); }
                            });
                        }
                    });
                }
                ui.add_space(6.0);
            }
            if busy {
                if !self.ask.answer.is_empty() { CommonMarkViewer::new().show(ui, &mut self.ask.md, &guides::shown(&self.ask.answer)); }
                if !self.ask.doing.is_empty() { ui.label(RichText::new(self.ask.doing).color(GOLD)); }
            }
        });
        if let Some(t) = keep { self.keep(&t); }
        if let Some(o) = put { self.put(&o); }
        if wrong { self.ask.wrong = true; self.say("Type what was wrong below. Claude will check the pages it used again."); }
        if let Some(t) = rule {
            if !self.s.who.notes.is_empty() && !self.s.who.notes.ends_with('\n') { self.s.who.notes.push('\n'); }
            self.s.who.notes += &format!("- {t}");
            self.say("Added to your notes. You can change them in Setup.");
            self.save();
        }
    }

    pub fn rates_ui(&mut self, ui: &mut Ui) {
        self.rates.freshen(&self.s.who.profile, { let ctx = ui.ctx().clone(); move || ctx.request_repaint() });
        ui.horizontal(|ui| { ui.tab(&mut self.stash.open, false, "Prices"); ui.tab(&mut self.stash.open, true, "Stash value"); });
        if self.stash.open { return self.stash_ui(ui); }
        let r = &self.rates.rates;
        if !self.rates.error.is_empty() { ui.label(RichText::new(&self.rates.error).color(WARN)); }
        if r.prices.is_empty() { if self.rates.busy() { ui.label("Getting prices…"); } return; }
        ui.label(RichText::new(r.headline().unwrap_or_default()).color(GOLD).strong());
        ui.horizontal(|ui| {
            ui.label("Worth of");
            ui.field(egui::TextEdit::singleline(&mut self.convert).desired_width(f32::INFINITY).hint_text("For example 33 chaos, 115 ex"));
        });
        if let Some((ex, unknown)) = r.total(&self.convert) {
            let each = [("divine", "Divine"), ("chaos", "Chaos"), ("exalted", "Exalted")].iter().filter_map(|(id, n)| Some(format!("{} {n}", rates::num(ex / r.ex(id)?)))).collect::<Vec<_>>().join(" = ");
            ui.label(RichText::new(each).color(GOOD));
            if !unknown.is_empty() { ui.label(RichText::new(format!("No price for {}", unknown.join(", "))).color(WARN)); }
        }
        ui.rule();
        egui::TopBottomPanel::bottom("source").frame(egui::Frame::new()).show_separator_line(false).show_inside(ui, |ui| {
            ui.label(RichText::new(format!("{}, {} minutes ago, from poe2scout.com", r.league, r.minutes_old())).color(DIM).small());
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("rates").num_columns(3).min_row_height(18.0).striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
                for h in ["Currency", "Worth", "In Exalted"] { ui.label(RichText::new(h).color(DIM)); }
                ui.end_row();
                for p in &r.prices {
                    ui.label(&p.name);
                    ui.label(r.worth(p.ex));
                    ui.label(rates::num(p.ex));
                    ui.end_row();
                }
            });
        });
    }

    pub fn setup_guide(&mut self, ui: &mut Ui) {
        heading(ui, "Build guide");
        ui.label(RichText::new("The web page of the build you follow. Claude uses it for gear, gem and passive advice.").color(DIM));
        ui.horizontal(|ui| {
            let open = settings::valid_page(&self.s.who.guide_url);
            let w = ui.available_width() - 86.0;
            if ui.field(egui::TextEdit::singleline(&mut self.s.who.guide_url).desired_width(w).hint_text("https://mobalytics.gg/poe-2/builds/…")).lost_focus() {
                self.s.who.guide_url = self.s.who.guide_url.trim().to_string();
                if self.s.who.guide_url.is_empty() || settings::valid_page(&self.s.who.guide_url) { self.save(); } else { self.fail("That isn't a web address."); }
            }
            if ui.act_if(open, "Open").clicked() { keys::open_page(&self.s.who.guide_url); }
        });
        ui.label("Claude can't click through a guide's versions, so copy them in. On the page choose a version, press Ctrl+A and Ctrl+C, then press Add. Repeat for each version you need.");
        ui.horizontal(|ui| {
            if ui.act("Add copied page").clicked() {
                match keys::text().ok_or_else(|| "There's no text on the clipboard.".to_string()).and_then(|t| self.written.add(&t)) {
                    Ok(n) => self.say(format!("Added {n} words of the guide.")),
                    Err(e) => self.fail(e),
                }
            }
            if !self.written.parts.is_empty() {
                ui.label(RichText::new(format!("{} added", self.written.parts.len())).color(GOOD));
                if ui.act("Clear").clicked() && let Err(e) = self.written.clear() { self.fail(e); }
            }
        });
        ui.add_space(8.0);
    }

    /// Puts a section into a guide and shows it there.
    fn put(&mut self, o: &guides::Offer) {
        let g = self.shelf.at(&o.guide);
        let (title, new) = (g.title.clone(), g.find(&o.section).is_none());
        if let Err(e) = g.update(&o.section, &o.text) { return self.fail(e); }
        self.reshelve();
        self.shelf.open = self.shelf.guides.iter().position(|g| g.title == title).unwrap_or(0);
        self.shelf.section = self.shelf.guides[self.shelf.open].sections.iter().position(|s| s.title.eq_ignore_ascii_case(&o.section)).unwrap_or(0);
        self.tab = Tab::Guides;
        self.say(if new { format!("Added {} to {title}.", o.section) } else { format!("Updated {} in {title}. Your ticks carried over where the steps still match.", o.section) });
    }

    /// After a guide changed on disk.
    pub fn reshelve(&mut self) {
        self.shelf.guides = guides::all();
        self.shelf.dropping = false;
        if guides::carry(&self.shelf.guides, &mut self.s.ticked) { self.save(); }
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
            ui.pick(egui::ComboBox::from_id_salt("guide").width(220.0).selected_text(titles.get(before).cloned().unwrap_or_default()), |ui| {
                for (i, t) in titles.iter().enumerate() { ui.selectable_value(&mut self.shelf.open, i, t); }
            });
            if before != self.shelf.open { self.shelf.section = 0; self.shelf.removing = false; self.shelf.dropping = false; }
            if ui.act("Add").on_hover_text("Paste a guide of your own").clicked() { self.shelf.paste = if self.shelf.paste.is_some() { None } else { Some(String::new()) }; }
            if self.shelf.guides.get(self.shelf.open).is_some_and(|g| g.file.is_some()) {
                if self.shelf.removing {
                    if ui.act(RichText::new("Remove it?").color(WARN)).clicked() {
                        let r = guides::remove(&self.shelf.guides[self.shelf.open]);
                        self.shelf = Shelf::new();
                        if let Err(e) = r { self.fail(e); }
                    }
                } else if ui.act("Remove").clicked() { self.shelf.removing = true; }
            }
        });
        if let Some(mut t) = self.shelf.paste.take() {
            ui.label(RichText::new("Paste text or Markdown. “## ” starts a section and “- [ ] ” makes a step you can tick.").color(DIM));
            egui::ScrollArea::vertical().max_height(140.0).id_salt("paste").show(ui, |ui| ui.field(egui::TextEdit::multiline(&mut t).desired_rows(4).desired_width(f32::INFINITY)));
            if ui.act_if(!t.trim().is_empty(), "Save guide").clicked() { self.keep(&t); } else { self.shelf.paste = Some(t); }
        }
        let Some(g) = self.shelf.guides.get(self.shelf.open) else { return };
        if g.sections.len() > 1 {
            ui.horizontal_wrapped(|ui| for (i, s) in g.sections.iter().enumerate() { let was = self.shelf.section; ui.tab(&mut self.shelf.section, i, &s.title); if was != self.shelf.section { self.shelf.dropping = false; } });
            ui.rule();
        }
        let Some(s) = g.sections.get(self.shelf.section) else { return };
        // Changing it is a question for Claude, which the player finishes and sends
        let (mut ask, mut act) = (None, None);
        ui.horizontal_wrapped(|ui| {
            if ui.act_small(format!("Update {}", s.title)).on_hover_text("Ask Claude to change this section").clicked() { ask = Some(format!("Update the {} section of my {} guide: ", s.title, g.title)); }
            if ui.act_small("Add a section").on_hover_text("Ask Claude for another tree or farm, such as Abyss").clicked() { ask = Some(format!("Add a section to my {} guide for ", g.title)); }
            if g.changed.contains(&s.title) {
                let name = if Guide::original(&s.title) { "Back to the original" } else { "Remove section" };
                if !self.shelf.dropping { if ui.act_small(name).clicked() { self.shelf.dropping = true; } }
                else if ui.act_small(RichText::new(format!("{name}?")).color(WARN)).clicked() { act = Some(g.drop_change(&s.title)); }
            }
            if g.can_undo() && ui.act_small("Undo last change").on_hover_text("Press again to bring it back").clicked() { act = Some(g.undo()); }
        });
        egui::ScrollArea::vertical().auto_shrink(false).id_salt((self.shelf.open, self.shelf.section)).show(ui, |ui| {
            let mut next = true;
            for (i, p) in s.parts.iter().enumerate() {
                match p {
                    Part::Text(t) => { ui.push_id(i, |ui| CommonMarkViewer::new().show(ui, &mut self.ask.md, t)); }
                    Part::Step(t) => {
                        let k = guides::key(&g.title, &s.title, t);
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
        if let Some(t) = ask { self.ask.draft = t; self.ask.focus = true; self.tab = Tab::Ask; self.say("Finish the question below and press Enter."); }
        if let Some(r) = act {
            self.reshelve();
            self.shelf.section = self.shelf.section.min(self.shelf.guides[self.shelf.open].sections.len().saturating_sub(1));
            match r { Ok(()) => self.say("Guide changed."), Err(e) => self.fail(e) }
        }
    }

    /// What the questions have taken since the program was opened.
    fn usage(&self, ui: &mut Ui) {
        let u = &self.used;
        ui.add_space(4.0);
        ui.label(RichText::new("Usage since you opened Build Helper").color(GOLD));
        let all = u.all();
        let (asked, sum) = (all[0].0 + all[1].0, all[0].1.and(all[1].1));
        if asked == 0 { ui.label(RichText::new("Nothing yet. Ask a question and it shows here.").color(DIM)); } else {
            let line = |ui: &mut Ui, who: &str, n: u32, t: chat::Tokens, dim: bool| {
                let l = RichText::new(format!("{who}: {n} {}, {} tokens", if n == 1 { "question" } else { "questions" }, short(t.read + t.wrote)));
                ui.label(if dim { l.color(DIM) } else { l }).on_hover_text(format!("Claude read {} and wrote {}. It rereads the chat for every question, so a new chat uses less. Searching the web counts too. A question you stop counts with what it had taken by then.", short(t.read), short(t.wrote)));
            };
            line(ui, "All together", asked, sum, false);
            for (who, (n, t)) in ["Build helper, in Ask", "Loremaster"].into_iter().zip(all) { line(ui, who, n, t, true); }
        }
        if u.limits.is_empty() { ui.add_space(4.0); return; }
        ui.add_space(4.0);
        ui.label(RichText::new("Your Claude plan, as of the last answer").color(GOLD)).on_hover_text("Everything on your plan counts here, not only this program");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        for l in &u.limits {
            if l.resets <= now { ui.label(format!("{}: has reset since then", l.name)); continue; }
            ui.label(format!("{}: {:.0}% used, resets in {}", l.name, l.used * 100.0, wait(l.resets - now)));
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(260.0), 6.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 2, egui::Color32::from_black_alpha(140));
            let mut full = r;
            full.set_width(r.width() * l.used.clamp(0.0, 1.0));
            ui.painter().rect_filled(full, 2, if l.used >= 0.8 { WARN } else { GOLD });
            ui.painter().rect_stroke(r, 2, egui::Stroke::new(1.0_f32, GOLD.gamma_multiply(0.4)), egui::StrokeKind::Outside);
            ui.add_space(3.0);
        }
        ui.add_space(4.0);
    }

    pub fn setup_claude(&mut self, ui: &mut Ui) {
        heading(ui, "Claude");
        match chat::find() {
            Some(_) => {
                ui.label("Questions go through Claude Code on this computer and use your Claude plan's limits.");
                if ui.act("Open Claude Code to sign in").clicked() && !chat::open_terminal() { self.fail("Couldn't open Claude Code."); }
            }
            None => card(ui, |ui| {
                ui.label(RichText::new("Claude Code isn't installed on this computer.").color(WARN));
                ui.label("The Ask tab needs it. In PowerShell, run:");
                ui.horizontal(|ui| {
                    const INSTALL: &str = "irm https://claude.ai/install.ps1 | iex";
                    ui.monospace(INSTALL);
                    if ui.act_small("Copy").clicked() { ui.ctx().copy_text(INSTALL.into()); }
                });
                ui.label("Then run claude once and sign in with your Claude account.");
            }),
        }
        ui.horizontal(|ui| {
            ui.label("Model");
            let before = self.s.model.clone();
            ui.pick(egui::ComboBox::from_id_salt("model").selected_text(if before.is_empty() { "Claude Code's default" } else { &before }), |ui| {
                for (v, name) in [("", "Claude Code's default"), ("opus", "opus"), ("sonnet", "sonnet"), ("haiku", "haiku (fastest)")] { ui.selectable_value(&mut self.s.model, v.to_string(), name); }
            });
            if before != self.s.model { self.save(); }
        });
        self.usage(ui);
        ui.horizontal_wrapped(|ui| {
            if ui.act_small("Open log").on_hover_text("Every answer, with the pages it used").clicked() {
                let p = settings::dir().join("log.txt");
                if !p.is_file() { self.fail("There's nothing in the log yet."); } else if !keys::open_page(&p.to_string_lossy()) { self.fail("Couldn't open the log."); }
            }
        });
        ui.add_space(8.0);
    }
}
