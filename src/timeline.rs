//! The timeline: what happened, from the oldest events to the player's own journey. It shows only what they have come across.
use crate::lore::{BOOK, Known};
use crate::quill::Quill;
use crate::skin;
use eframe::egui::{self, RichText, Ui, pos2, vec2};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

pub static LINE: LazyLock<Line> = LazyLock::new(|| serde_json::from_str(include_str!("../data/timeline.json")).expect("the timeline is checked by a test"));

#[derive(Deserialize)]
pub struct Line { eras: Vec<Era>, pub events: Vec<Event> }

#[derive(Deserialize)]
struct Era { id: String, name: String, note: String }

/// In the order in which they happened, within their era.
#[derive(Deserialize)]
pub struct Event {
    pub id: String,
    era: String,
    /// Any one of these areas opens it.
    at: Vec<String>,
    /// Only if somebody in the game says when.
    #[serde(default)]
    when: String,
    pub text: String,
    /// The journal entry that tells more.
    pub card: String,
    /// On the player's own journey: it happened before they reached the area, and not there.
    #[serde(default)]
    before: bool,
    /// The area it stands with, if the player hears of it only later.
    #[serde(default)]
    stands: Option<String>,
}

/// The era of the player's own journey. Its events stand with the areas.
const JOURNEY: &str = "journey";

impl Known {
    /// The events that may be shown, in the order they are written.
    pub fn happened(&self) -> impl Iterator<Item = &'static Event> { LINE.events.iter().filter(|e| e.at.iter().any(|a| self.may(a))) }

    /// The areas the player has been in and the events that go with them, in the order they were reached.
    fn journey(&self) -> Vec<Step> {
        // An area without a date stays after those that come before it in the story
        let (mut last, mut areas) = (String::new(), vec![]);
        for (code, name, _) in BOOK.areas.iter().filter(|a| self.may(&a.0)) {
            let day = self.days.get(code);
            if let Some(d) = day && *d > last { last = d.clone(); }
            areas.push((day.unwrap_or(&last).clone(), day, code, name));
        }
        areas.sort_by(|a, b| a.0.cmp(&b.0));
        let (mut steps, mut told) = (vec![], BTreeSet::new());
        for (_, day, code, name) in areas {
            let here: Vec<_> = self.happened().filter(|e| e.era == JOURNEY && e.stands.as_ref().map_or_else(|| e.at.contains(code), |s| s == code) && told.insert(&e.id)).collect();
            steps.extend(here.iter().filter(|e| e.before).map(|e| Step::Event(e)));
            // Later acts open what was passed by, and unlimited mode opens everything, but that isn't having been there
            if self.seen.contains(code) { steps.push(Step::Area(name, day.map(|d| written(d)))); }
            steps.extend(here.iter().filter(|e| !e.before).map(|e| Step::Event(e)));
        }
        steps
    }
}

enum Step { Event(&'static Event), Area(&'static str, Option<String>) }

/// 2026/12/30 01:10:14 as Dec 30, 2026.
fn written(day: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut n = day.split([' ', '/']).map(|p| p.parse::<usize>().unwrap_or(0));
    let (y, m, d) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    MONTHS.get(m.wrapping_sub(1)).map_or(day.into(), |m| format!("{m} {d}, {y}"))
}

/// How the page is being looked at.
#[derive(Default)]
pub struct View {
    /// New events that have been seen since the page was opened. They keep their red dot until it is left.
    new: BTreeMap<String, Quill>,
    /// The card whose events the page goes to in the next frame, and those it has marked.
    find: Option<String>,
    marked: Option<String>,
    open: bool,
}

/// How far the text stands from the edge, and where the line runs.
const INDENT: f32 = 24.0;
const INK_X: f32 = 8.0;

impl View {
    /// Shows a card's events the next time the page is drawn.
    pub fn find(&mut self, card: &str) { self.find = Some(card.into()); }
    /// Another page is shown.
    pub fn leave(&mut self) { if self.open { *self = View { find: self.find.take(), ..Default::default() }; } }

    /// Returns the card of an event that was clicked, and whether new events have been looked at.
    pub fn show(&mut self, ui: &mut Ui, known: &mut Known) -> (Option<String>, bool) {
        let mut go = None;
        let was = known.events.len();
        // Those that a step back in the story closed again
        let open: BTreeSet<&str> = known.happened().map(|e| e.id.as_str()).collect();
        known.events.retain(|e| open.contains(e.as_str()));
        if let Some(c) = &self.find { self.marked = Some(c.clone()); }
        // What is new is what the player came for
        let to = match self.find.take() {
            Some(c) => known.happened().find(|e| e.card == c).map(|e| e.id.clone()),
            None if !self.open => known.happened().find(|e| known.events.contains(&e.id)).map(|e| e.id.clone()),
            None => None,
        };
        self.open = true;
        let journey = known.journey();
        let area = egui::ScrollArea::vertical().auto_shrink(false).id_salt("timeline").show(ui, |ui| {
            if open.is_empty() && journey.is_empty() { ui.label("Nothing is written here."); return; }
            for era in &LINE.eras {
                let events: Vec<_> = known.happened().filter(|e| e.era == era.id && era.id != JOURNEY).collect();
                if events.is_empty() && (era.id != JOURNEY || journey.is_empty()) { continue; }
                skin::written(ui, &era.name, 18.0);
                if !era.note.is_empty() { ui.label(RichText::new(&era.note).color(skin::FADED).italics()); }
                skin::penned(ui);
                ui.add_space(2.0);
                let line = ui.painter().add(egui::Shape::Noop);
                let (mut top, mut bottom) = (None, 0.0);
                let mut dot = |ui: &Ui, y: f32, ring: bool, new: bool| {
                    let at = pos2(ui.max_rect().left() + INK_X, y);
                    top.get_or_insert(y);
                    bottom = y;
                    if ring { ui.painter().circle(at, 2.6, egui::Color32::from_rgb(206, 178, 134), egui::Stroke::new(1.2_f32, skin::FADED)); }
                    else { ui.painter().circle_filled(at, if new { 4.2 } else { 3.2 }, if new { skin::RED_INK } else { skin::INK }); }
                };
                for e in events { self.event(ui, known, e, to.as_deref() == Some(&e.id), &mut go, &mut dot); }
                if era.id == JOURNEY {
                    for s in &journey { match s {
                        Step::Event(e) => self.event(ui, known, e, to.as_deref() == Some(&e.id), &mut go, &mut dot),
                        Step::Area(name, on) => {
                            let r = row(ui, |ui| ui.horizontal(|ui| {
                                let r = ui.label(RichText::new(*name).color(skin::FADED));
                                if let Some(d) = on { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(d).color(skin::FADED).italics())); }
                                r
                            }).inner);
                            dot(ui, r.rect.center().y, true, false);
                        }
                    } }
                }
                if let Some(top) = top { ui.painter().set(line, stroke(ui.max_rect().left() + INK_X, top, bottom)); }
                ui.add_space(12.0);
            }
        });
        // A mark is for finding an event, so it goes once the player looks further
        if ui.ctx().input(|i| i.smooth_scroll_delta.y != 0.0) && ui.rect_contains_pointer(area.inner_rect) { self.marked = None; }
        (go, known.events.len() != was)
    }

    fn event(&mut self, ui: &mut Ui, known: &mut Known, e: &'static Event, to: bool, go: &mut Option<String>, dot: &mut impl FnMut(&Ui, f32, bool, bool)) {
        let from = ui.ctx().graphics_mut(|g| g.entry(ui.layer_id()).next_idx());
        let under = ui.painter().add(egui::Shape::Noop);
        let mut first = 0.0;
        let r = row(ui, |ui| {
            if !e.when.is_empty() { first = ui.label(RichText::new(capital(&e.when)).color(skin::FADED).italics()).rect.center().y; }
            let r = ui.add(egui::Label::new(RichText::new(&e.text).color(skin::INK)).sense(egui::Sense::click()).selectable(false));
            if e.when.is_empty() { first = r.rect.top() + ui.text_style_height(&egui::TextStyle::Body) / 2.0; }
            r
        });
        let all = r.rect;
        if to { ui.scroll_to_rect_animation(all, Some(egui::Align::Center), egui::style::ScrollAnimation::none()); }
        let shade = |a| egui::Shape::rect_filled(all.expand2(vec2(5.0, 1.5)), 2.0, egui::Color32::from_rgba_unmultiplied(120, 80, 40, a));
        if r.hovered() { ui.painter().set(under, shade(52)); } else if self.marked.as_deref() == Some(&e.card) { ui.painter().set(under, shade(36)); }
        // It has been looked at once all of it was on the page
        if ui.clip_rect().contains_rect(all.shrink(1.0)) && known.events.remove(&e.id) { self.new.insert(e.id.clone(), Quill::default()); }
        let new = self.new.contains_key(&e.id) || known.events.contains(&e.id);
        if let Some(q) = self.new.get_mut(&e.id) && !q.write(ui.ctx(), ui.layer_id(), from, None).0 { ui.ctx().request_repaint(); }
        dot(ui, first, false, new);
        let name = known.card(&e.card).map(|(c, _)| c.name.as_str());
        if let Some(n) = name && r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("Opens the entry on {}", crate::lore::mid(n))).clicked() { *go = Some(e.card.clone()); }
    }
}

/// One entry of the line: what is written, beside the place for its dot.
fn row(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> egui::Response) -> egui::Response {
    let r = egui::Frame::new().inner_margin(egui::Margin { left: INDENT as i8, right: 6, top: 2, bottom: 5 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui)
    });
    r.inner
}

fn capital(t: &str) -> String { t.get(..1).unwrap_or_default().to_uppercase() + t.get(1..).unwrap_or_default() }

/// The line that joins the dots, drawn by hand: thin at its ends, and not quite straight.
fn stroke(x: f32, top: f32, bottom: f32) -> egui::Shape {
    let (top, bottom) = (top - 7.0, bottom + 9.0);
    let n = ((bottom - top) / 12.0).ceil().max(2.0) as u32;
    let mut m = egui::Mesh::default();
    for i in 0..=n {
        let y = top + (bottom - top) * i as f32 / n as f32;
        let w = 0.75 * ((y - top).min(bottom - y) / 14.0).clamp(0.15, 1.0);
        let x = x + (i as f32 * 0.9).sin() * 0.35;
        for s in [-w, w] { m.colored_vertex(pos2(x + s, y), skin::FADED); }
        if i > 0 { let v = i * 2; m.add_triangle(v - 2, v - 1, v); m.add_triangle(v - 1, v, v + 1); }
    }
    m.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upto(n: usize) -> Known { let mut k = Known::default(); k.set(n); k }
    fn place(code: &str) -> usize { BOOK.areas.iter().position(|a| a.0 == code).unwrap_or_else(|| panic!("{code}")) }

    #[test]
    fn nothing_shows_before_its_area() {
        assert_eq!(Known::default().happened().count() + Known::default().journey().len(), 0);
        for n in 0..BOOK.areas.len() {
            let k = upto(n);
            let open: Vec<_> = k.happened().map(|e| &e.id).collect();
            for e in &LINE.events { assert_eq!(open.contains(&&e.id), e.at.iter().any(|a| place(a) <= n), "{} at {n}", e.id); }
            // Each leads to an open entry
            for e in k.happened() { assert!(k.card(&e.card).is_some(), "{} at {n}", e.id); }
            let eras = LINE.eras.iter().filter(|r| k.happened().any(|e| e.era == r.id)).map(|r| format!("{}. {}", r.name, r.note));
            let page: Vec<String> = k.happened().map(|e| format!("{}. {}", capital(&e.when), e.text)).chain(eras).collect();
            // It names nothing that is locked
            assert!(!k.leaks("", &page.join("\n")), "{:?} at {n}", page.iter().filter(|p| k.leaks("", p)).collect::<Vec<_>>());
            for s in k.journey() { if let Step::Area(name, _) = s { assert!(BOOK.areas[..=n].iter().any(|a| a.1 == name)); } }
        }
    }

    #[test]
    fn the_line_is_whole() {
        assert_eq!(LINE.events.iter().map(|e| &e.id).collect::<BTreeSet<_>>().len(), LINE.events.len());
        // The eras are in order, and each event is in one of them
        let era = |e: &Event| LINE.eras.iter().position(|r| r.id == e.era).unwrap();
        assert!(LINE.events.windows(2).all(|w| era(&w[0]) <= era(&w[1])));
        assert!(LINE.events.iter().all(|e| !e.at.is_empty() && !e.text.is_empty()));
        // At the end every event of the journey is there once
        let all = upto(BOOK.areas.len() - 1);
        let steps = all.journey();
        assert_eq!(steps.iter().filter(|s| matches!(s, Step::Event(_))).count(), LINE.events.iter().filter(|e| e.era == JOURNEY).count());
        assert_eq!(steps.len(), LINE.events.iter().filter(|e| e.era == JOURNEY).count() + BOOK.areas.len());
    }

    #[test]
    fn the_journey_goes_by_the_dates() {
        let names = |k: &Known| k.journey().into_iter().filter_map(|s| match s { Step::Area(n, d) => Some((n, d)), _ => None }).collect::<Vec<_>>();
        let mut k = upto(3);
        assert_eq!(names(&k).iter().map(|n| n.0).collect::<Vec<_>>(), BOOK.areas[..4].iter().map(|a| a.1.as_str()).collect::<Vec<_>>());
        for (a, d) in [(0, "2026/12/01 10:00:00"), (1, "2026/12/01 11:00:00"), (3, "2026/12/02 01:00:00"), (2, "2026/12/31 23:00:00")] { k.days.insert(BOOK.areas[a].0.clone(), d.into()); }
        let got = names(&k);
        assert_eq!(got.iter().map(|n| n.0).collect::<Vec<_>>(), [0, 1, 3, 2].map(|i: usize| BOOK.areas[i].1.as_str()));
        assert_eq!(got.last().unwrap().1.as_deref(), Some("Dec 31, 2026"));
        // A date alone opens nothing
        k.days.insert(BOOK.areas[9].0.clone(), "2026/12/01 10:00:00".into());
        assert_eq!(names(&k).len(), 4);
        // Everything open isn't having been everywhere
        k.unlimited = true;
        assert_eq!(names(&k).len(), 4);
        assert!(k.journey().len() > 20);
    }

    #[test]
    fn new_events_are_marked_until_they_are_seen() {
        let mut k = upto(0);
        assert!(k.events.is_empty());
        k.enter([BOOK.areas[1].0.clone()]);
        assert!(!k.events.is_empty() && k.events.iter().all(|e| LINE.events.iter().any(|l| l.id == *e && l.at.contains(&BOOK.areas[1].0))));
        k.enter([BOOK.areas[1].0.clone()]);
        k.back(0);
        assert!(k.events.is_empty());
    }
}
