//! Lets an answer appear as if it is being written. The whole text is laid out from the start and only the ink of
//! each word is faded in, so nothing moves once it is there.
use eframe::egui::{self, Color32, Pos2, Shape, epaint::TextShape, layers::ShapeIdx};
use std::sync::Arc;
use std::time::Instant;

/// Words a second, unless that would take longer than `MOST`.
const PACE: f32 = 40.0;
/// The seconds it takes a word to come in, and the most for all of them.
const FADE: f32 = 0.22;
const MOST: f32 = 4.0;

#[derive(Default)]
pub struct Quill {
    /// When the first word was drawn.
    began: Option<Instant>,
    /// The most words seen so far. Those below the window's edge aren't drawn, so they don't count.
    words: usize,
    /// Where the chat was scrolled to, once the answer was in its place.
    pub scrolled: Option<f32>,
}

/// How much of the ink of word `i` of `n` is there after `t` seconds, from 0 to 1.
fn ink(i: usize, n: usize, t: f32) -> f32 {
    let each = (1.0 / PACE).min((MOST - FADE) / n.max(1) as f32);
    ((t - i as f32 * each) / FADE).clamp(0.0, 1.0)
}

impl Quill {
    /// Fades everything drawn in this layer since `from`, which has to be the answer. Returns whether all of it is
    /// there now, and whether the word under `at` can be seen.
    pub fn write(&mut self, ctx: &egui::Context, layer: egui::LayerId, from: ShapeIdx, at: Option<Pos2>) -> (bool, bool) {
        let t = self.began.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        self.at(ctx, layer, from, at, t)
    }

    fn at(&mut self, ctx: &egui::Context, layer: egui::LayerId, from: ShapeIdx, at: Option<Pos2>, t: f32) -> (bool, bool) {
        ctx.graphics_mut(|g| {
            let list = g.entry(layer);
            let to = list.next_idx().0;
            let mut words = 0;
            for i in from.0..to { list.mutate_shape(ShapeIdx(i), |s| count(&s.shape, &mut words)); }
            self.words = self.words.max(words);
            let (n, mut word, mut seen) = (self.words, 0, true);
            if n > 0 && ink(n - 1, n, t) >= 1.0 { return (true, true); }
            for i in from.0..to { list.mutate_shape(ShapeIdx(i), |s| fade(&mut s.shape, &mut word, &|w| ink(w, n, t), at, &mut seen)); }
            (false, seen)
        })
    }
}

/// Every letter with whether it begins a word. A row begins one too.
fn begins(row: &egui::epaint::text::Row) -> impl Iterator<Item = bool> + '_ {
    let mut gap = true;
    row.glyphs.iter().map(move |g| {
        if g.chr.is_whitespace() { gap = true; return false; }
        std::mem::replace(&mut gap, false)
    })
}

fn count(s: &Shape, words: &mut usize) {
    match s {
        Shape::Vec(v) => v.iter().for_each(|s| count(s, words)),
        Shape::Text(t) => *words += t.galley.rows.iter().map(|r| begins(&r.row).filter(|b| *b).count()).sum::<usize>(),
        _ => {}
    }
}

/// `word` is how many words came before.
fn fade(s: &mut Shape, word: &mut usize, ink: &impl Fn(usize) -> f32, at: Option<Pos2>, seen: &mut bool) {
    match s {
        Shape::Noop => {}
        Shape::Vec(v) => v.iter_mut().for_each(|s| fade(s, word, ink, at, seen)),
        Shape::Text(t) => letters(t, word, ink, at, seen),
        // The dot of a list, or the line under a word, comes with the next word
        _ => if ink(*word) < 1.0 { *s = Shape::Noop; },
    }
}

fn letters(t: &mut TextShape, word: &mut usize, ink: &impl Fn(usize) -> f32, at: Option<Pos2>, seen: &mut bool) {
    let mut galley = (*t.galley).clone();
    let (own, usual) = (t.override_text_color.take(), t.fallback_color);
    // A color that is left open is filled in when the text is drawn, which would undo the fading
    let paint = |c: &mut Color32, a: f32| *c = own.unwrap_or(if *c == Color32::PLACEHOLDER { usual } else { *c }).gamma_multiply(a);
    let mut whole = true;
    for placed in &mut galley.rows {
        let (corner, row) = (t.pos + placed.pos.to_vec2(), Arc::make_mut(&mut placed.row));
        let starts: Vec<bool> = begins(row).collect();
        let letters = row.visuals.glyph_vertex_range.clone();
        let mut last = 1.0;
        for (g, start) in row.glyphs.iter().zip(starts) {
            *word += start as usize;
            // The word that this letter is in
            let a = ink(word.saturating_sub(1));
            last = a;
            whole &= a >= 1.0;
            if at.is_some_and(|p| egui::Rect::from_min_size(corner + g.pos.to_vec2() - egui::vec2(0.0, g.font_ascent), egui::vec2(g.advance_width, row.size.y)).contains(p)) { *seen = a > 0.5; }
            if g.uv_rect.is_nothing() { continue; }
            for v in row.visuals.mesh.vertices.iter_mut().skip(g.first_vertex as usize).take(4) { paint(&mut v.color, a); }
        }
        // Lines drawn under or through the letters
        for (i, v) in row.visuals.mesh.vertices.iter_mut().enumerate() { if !letters.contains(&i) { paint(&mut v.color, last); } }
    }
    if !whole { t.underline = egui::Stroke::NONE; }
    t.galley = Arc::new(galley);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// When the last of `n` words is all there.
    fn done(n: usize) -> f32 { (0..1000).map(|i| i as f32 / 100.0).find(|t| ink(n - 1, n, *t) >= 1.0).unwrap() }

    #[test]
    fn it_never_holds_up_the_reader() {
        assert!(done(1) < 0.3 && done(6) < 0.4);
        // A usual answer, and long ones
        assert!((2.0..3.0).contains(&done(90)), "{}", done(90));
        assert!(done(170) <= 4.05 && done(2000) <= 4.05);
        // In order, softly
        assert!(ink(0, 90, 0.1) > ink(2, 90, 0.1) && ink(20, 90, 0.1) == 0.0);
    }

    #[test]
    fn words_come_in_order_and_stay_where_they_are() {
        let ctx = egui::Context::default();
        let run = |t: Option<f32>| {
            let mut got = vec![];
            let mut result = (true, true);
            // The first frame only loads the lettering
            for _ in 0..2 {
                let _ = ctx.run(Default::default(), |ctx| { egui::CentralPanel::default().show(ctx, |ui| {
                    ui.set_width(200.0);
                    let from = ctx.graphics_mut(|g| g.entry(ui.layer_id()).next_idx());
                    ui.horizontal_wrapped(|ui| { ui.label("One two three, "); let _ = ui.link("four five"); ui.label(" six seven eight nine ten eleven twelve."); });
                    if let Some(t) = t { result = Quill::default().at(ctx, ui.layer_id(), from, None, t); }
                    got = ctx.graphics(|g| g.get(ui.layer_id()).unwrap().all_entries().skip(from.0).filter_map(|s| match &s.shape { Shape::Text(t) => Some(t.clone()), _ => None }).collect());
                }); });
            }
            let mut letters = vec![];
            for t in &got { for r in &t.galley.rows { for g in r.row.glyphs.iter().filter(|g| !g.uv_rect.is_nothing()) {
                let v = r.row.visuals.mesh.vertices[g.first_vertex as usize];
                letters.push((g.chr, t.pos + r.pos.to_vec2() + v.pos.to_vec2(), v.color.a()));
            } } }
            (letters, result.0)
        };
        let (whole, _) = run(None);
        let (part, done) = run(Some(0.2));
        assert!(!done && part.len() == whole.len() && part.len() > 40);
        // Each letter is in its final place from the start
        assert!(part.iter().zip(&whole).all(|(a, b)| (a.0, a.1) == (b.0, b.1)));
        assert!(part[0].2 > 200 && part.last().unwrap().2 == 0);
        assert!(part.windows(2).all(|w| w[0].2 >= w[1].2));
        assert!(run(Some(5.0)).1);
        // Nothing at all shows at first
        assert!(run(Some(0.0)).0.iter().all(|l| l.2 == 0));
    }
}
