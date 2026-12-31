//! What the loremaster may know: the cards of the lore book, how far the player has come, and the lock between
//! the two. Nothing here talks to Claude.
use crate::settings;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, LazyLock};

pub static BOOK: LazyLock<Book> = LazyLock::new(|| {
    let mut b: Book = serde_json::from_str(include_str!("../data/lore.json")).expect("the lore book is checked by a test");
    // Kept from being read by accident by whoever opens the file
    use base64::Engine;
    for l in String::from_utf8(base64::engine::general_purpose::STANDARD.decode(&b.later).unwrap_or_default()).unwrap_or_default().lines() {
        let Some((how, name)) = l.split_once(' ') else { continue };
        if how.chars().all(char::is_uppercase) { b.hidden.push(name.into()); }
        b.how.insert(name.into(), match how { "a" | "A" => How::Any, "m" | "M" => How::Inside, "-" => How::Never, _ => How::Capital });
    }
    b
});

#[derive(Deserialize)]
pub struct Book {
    /// The game's own code for each area, its name and its act, in the order of the story.
    pub areas: Vec<(String, String, u32)>,
    pub cards: Vec<Card>,
    later: String,
    /// Names from the story that have no card, and telling parts of names.
    #[serde(skip)]
    hidden: Vec<String>,
    #[serde(skip)]
    how: HashMap<String, How>,
}

/// How a name is told from everyday words when an answer is checked for it.
#[derive(Clone, Copy, PartialEq)]
enum How {
    /// It is nothing but a name, so small letters count too.
    Any,
    /// Its words are everyday ones, so it needs its capitals.
    Capital,
    /// One everyday word. It needs its capital, and not from the start of a sentence.
    Inside,
    /// Too common to look for, such as "the sickness".
    Never,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Person, Place, Event, Thing }

#[derive(Deserialize)]
pub struct Card { pub id: String, pub name: String, pub kind: Kind, also: Vec<String>, stages: Vec<Stage> }

/// What a card says from some point on. Any one of the areas in `at` opens it.
#[derive(Deserialize)]
pub struct Stage { at: Vec<String>, pub about: String, pub text: String, #[serde(default)] also: Vec<String> }

/// How far a character has come, in lore.json in the settings folder, or lore-2.json for the second that was added.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Known {
    /// Whose it is, as in settings::Character.
    #[serde(skip)]
    pub who: u32,
    /// Every area of the story the player has entered, by its code.
    pub seen: BTreeSet<String>,
    /// Whether the game's log may be read, and whether the player has chosen yet.
    pub log: bool,
    pub asked: bool,
    /// Everything is open, however far the player is. Their progress is kept beside it.
    pub unlimited: bool,
    /// The game's folder, if it isn't found by itself.
    pub folder: String,
    /// How much of the log has been read, and how that log began. Another beginning means that it was cleared.
    at: u64,
    head: String,
    /// Where the log was when this character was last picked, and the parts of it from the times before. The rest
    /// belongs to other characters. `from_head` is how that log began.
    from: u64,
    from_head: String,
    parts: Vec<(u64, u64)>,
    /// Parts to be read once more, after a reset.
    again: Vec<(u64, u64)>,
    /// The numbers of the maps this character's first area had. Another one is another character.
    starts: BTreeSet<u64>,
    /// Cards that have opened or grown and not been looked at.
    pub fresh: BTreeSet<String>,
    /// The same for the events of the timeline.
    pub events: BTreeSet<String>,
    /// When each area was first entered, as the log writes it: 2026/12/30 01:10:14.
    pub days: BTreeMap<String, String>,
    /// Whether the parts of the log that were read before the program kept those have been searched for them.
    dated: bool,
}

/// What the player wrote on the cards for one character, by card, in lore-notes.json. It is apart from their progress, so a reset leaves
/// it alone, and Claude is never sent any of it.
#[derive(Default)]
pub struct Notes {
    who: u32,
    all: BTreeMap<String, String>,
    /// The cards whose notes aren't in the file yet.
    unsaved: BTreeSet<String>,
}

impl Notes {
    fn file(who: u32) -> String { settings::file("lore-notes", who) }
    fn saved(who: u32) -> BTreeMap<String, String> { settings::open(&Self::file(who), |t| serde_json::from_slice(t).ok()).unwrap_or_default() }
    pub fn load(who: u32) -> Notes { Notes { who, all: Self::saved(who), unsaved: Default::default() } }
    pub fn of(&self, card: &str) -> &str { self.all.get(card).map_or("", String::as_str) }
    pub fn write(&mut self, card: &str, text: String) -> Result<(), String> {
        if text.trim().is_empty() { self.all.remove(card); } else { self.all.insert(card.into(), text); }
        self.unsaved.insert(card.into());
        // Only what was changed here goes into the file, in case a second window of this program wrote in it too
        let mut file = Self::saved(self.who);
        for c in &self.unsaved { match self.all.get(c) { Some(t) => { file.insert(c.clone(), t.clone()); } None => { file.remove(c); } } }
        settings::write(&Self::file(self.who), &serde_json::to_vec_pretty(&file).unwrap_or_default()).map_err(|e| format!("Couldn't save your note: {e}"))?;
        self.unsaved.clear();
        Ok(())
    }
}

/// For comparing: small letters, and one kind of apostrophe.
/// Where the game goes once the story is over, by its own code. The book calls it END and puts it after LAST.
const AFTER: &str = "G_Endgame_Town";
const END: &str = "G6_end";
const LAST: &str = "G6_6_2";

fn flat(t: &str) -> String { t.to_lowercase().replace('’', "'") }

/// The book's code for an area. The game splits some into parts, as in G2_12_1 and G2_12_2.
fn whole(code: String) -> String {
    let part = |a: &str| code.strip_prefix(a).is_some_and(|r| r.is_empty() || r.starts_with('_') || r.starts_with(|c: char| c.is_ascii_lowercase()));
    BOOK.areas.iter().map(|a| &a.0).filter(|a| part(a)).max_by_key(|a| a.len()).cloned().unwrap_or(code)
}

/// The act of an area's code, as in G2_town.
fn act(code: &str) -> Option<u32> { code.strip_prefix('G')?.split_once('_')?.0.parse().ok() }

impl Known {
    fn saved(who: u32) -> Option<Known> {
        let mut k: Known = settings::open(&settings::file("lore", who), |t| serde_json::from_slice(t).ok())?;
        k.who = who;
        // The book may have learned since that some of them are parts of one area
        k.seen = std::mem::take(&mut k.seen).into_iter().map(whole).collect();
        Some(k)
    }
    pub fn load(who: u32) -> Known {
        // One that was added before characters had a journal of their own starts now
        Known::saved(who).unwrap_or_else(|| if who == 0 { Known::default() } else { Known::default().hand_over(who) })
    }
    /// The furthest area of a character that isn't in use.
    pub fn place_of(who: u32) -> Option<usize> { Known::saved(who).map_or((who != 0).then_some(0), |k| k.furthest()) }

    /// Takes in what the log says up to now, and gives the progress of the character that is played from here on. Only
    /// the reading of the log goes along: where it was left, and whether and where it may be read.
    pub fn hand_over(&mut self, who: u32) -> Known {
        let log = log_file(&self.folder);
        self.hand_over_at(who, log.as_deref(), Known::saved(who), || Known::saved(0).unwrap_or_default())
    }
    fn hand_over_at(&mut self, who: u32, log: Option<&Path>, next: Option<Known>, first: impl Fn() -> Known) -> Known {
        // Nobody was being played yet, as when the program starts with a character that has no journal
        if self.who == 0 && !self.asked && next.is_none() { let f = first(); (self.log, self.asked, self.folder) = (f.log, f.asked, f.folder); }
        let news = log.filter(|_| self.log).and_then(|p| self.look(p).ok());
        // The one who started there is the one who is picked now
        let start = news.as_ref().and_then(|n| n.start);
        if let Some(n) = news { self.take(n); }
        else if let Some(m) = log.and_then(|p| std::fs::metadata(p).ok()) { (self.at, self.head) = (m.len(), String::new()); }
        let mut next = next.unwrap_or_else(|| { let mut k = Known::default(); k.set(0); k });
        if self.at > self.from { self.parts.push((self.from, self.at)); }
        self.from = self.at;
        // The log was cleared while others were played
        if !self.head.is_empty() && !self.head.starts_with(&next.from_head) { next.parts.clear(); next.again.clear(); }
        if !self.head.is_empty() { next.from_head = self.head.clone(); }
        next.from = self.at;
        next.starts.extend(start);
        (next.who, next.log, next.asked, next.folder, next.at, next.head) = (who, self.log, self.asked, self.folder.clone(), self.at, self.head.clone());
        next
    }
    pub fn save(&self) -> Result<(), String> { settings::write(&settings::file("lore", self.who), &serde_json::to_vec_pretty(self).unwrap_or_default()).map_err(|e| format!("Couldn't save how far you are: {e}")) }

    /// Whether what an area opens may be shown.
    pub fn may(&self, code: &str) -> bool { self.unlimited || self.been(code) }

    /// Later acts open all of the earlier ones.
    fn been(&self, code: &str) -> bool { self.seen.contains(code) || self.seen.iter().filter_map(|c| act(c)).max() > act(code) }

    /// The furthest area of the story, as its place in the book.
    pub fn furthest(&self) -> Option<usize> { BOOK.areas.iter().rposition(|a| self.been(&a.0)) }

    /// Sets it by hand, to everything up to an area.
    pub fn set(&mut self, to: usize) { self.seen = BOOK.areas.iter().take(to + 1).map(|a| a.0.clone()).collect(); self.looked(); }

    /// Nothing is new any more.
    pub fn looked(&mut self) { self.fresh.clear(); self.events.clear(); }

    /// Goes back to an area. What was entered before it stays open, and nothing else.
    pub fn back(&mut self, to: usize) { self.seen = BOOK.areas.iter().take(to + 1).filter(|a| self.been(&a.0)).map(|a| a.0.clone()).collect(); self.looked(); }

    /// The areas the player has been in, as their places in the book.
    pub fn areas(&self) -> Vec<usize> { (0..BOOK.areas.len()).filter(|&i| self.been(&BOOK.areas[i].0)).collect() }

    /// What the card says so far, or nothing while it is closed.
    pub fn stage(&self, c: &'static Card) -> Option<&'static Stage> { c.stages.iter().rev().find(|s| s.at.iter().any(|a| self.may(a))) }

    pub fn open(&self) -> Vec<(&'static Card, &'static Stage)> { BOOK.cards.iter().filter_map(|c| Some((c, self.stage(c)?))).collect() }
    pub fn card(&self, id: &str) -> Option<(&'static Card, &'static Stage)> { let c = BOOK.cards.iter().find(|c| c.id == id)?; Some((c, self.stage(c)?)) }

    /// The open cards that have every one of these words, or the start of it, in what can be read on them. Those with it in their name
    /// come first. A name that is locked finds as little as one that doesn't exist.
    pub fn search(&self, notes: &Notes, words: &str) -> Vec<(&'static Card, &'static Stage)> {
        let words = flat(words);
        let mut found: Vec<_> = self.open().into_iter().filter_map(|(c, s)| {
            let name = flat(&c.name);
            let all = [name.as_str(), &flat(&c.also.join(" ")), &flat(&s.about), &flat(&s.text), &flat(notes.of(&c.id))].join("\n");
            words.split_whitespace().all(|w| all.contains(w)).then(|| (!name.contains(words.trim()), flat(bare(&c.name)), (c, s)))
        }).collect();
        found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        found.into_iter().map(|f| f.2).collect()
    }

    /// Adds areas and returns the names of the cards that opened or grew.
    pub fn enter(&mut self, codes: impl IntoIterator<Item = String>) -> Vec<&'static str> {
        let codes: Vec<String> = codes.into_iter().collect();
        let end = codes.iter().any(|c| c == END);
        let before: Vec<Option<&Stage>> = BOOK.cards.iter().map(|c| self.stage(c)).collect();
        let told: BTreeSet<String> = self.happened().map(|e| e.id.clone()).collect();
        self.seen.extend(codes.into_iter().filter(|c| act(c).is_some() && c != END).map(whole));
        // Only from the last area does it mean that the story is over
        if end && self.seen.contains(LAST) { self.seen.insert(END.into()); }
        let grown: Vec<&'static Card> = BOOK.cards.iter().zip(before).filter(|(c, was)| self.stage(c).map(std::ptr::from_ref) != was.map(std::ptr::from_ref)).map(|(c, _)| c).collect();
        self.fresh.extend(grown.iter().map(|c| c.id.clone()));
        let new: Vec<String> = self.happened().filter(|e| !told.contains(&e.id)).map(|e| e.id.clone()).collect();
        self.events.extend(new);
        grown.iter().map(|c| c.name.as_str()).collect()
    }

    /// The open cards, for Claude.
    pub fn book(&self) -> String { self.open().iter().map(|(c, s)| format!("{} ({}): {}\n", mid(&c.name), s.about, s.text)).collect() }

    /// Everything the player may have read: the open cards, with what they said before, and the areas entered.
    fn told(&self) -> String {
        let cards = self.open().into_iter().map(|(c, _)| {
            let past = c.stages.iter().filter(|s| s.at.iter().any(|a| self.may(a))).map(|s| format!("{}: {} {}", s.about, s.text, s.also.join(", "))).collect::<Vec<_>>();
            format!("On {}, {}: {}\n", mid(&c.name), c.also.join(", "), past.join(" "))
        }).collect::<String>();
        cards + &BOOK.areas.iter().filter(|a| self.may(&a.0)).map(|a| format!("In {}.\n", a.1)).collect::<String>()
    }

    /// Names the player hasn't come across. What an open card says is known, wherever else it belongs.
    pub fn locked(&self) -> Vec<&'static str> {
        if self.unlimited { return vec![]; }
        let told = Said::new(&self.told());
        let mut all: Vec<&'static str> = vec![];
        for c in &BOOK.cards {
            let now = self.stage(c);
            if now.is_none() { all.push(&c.name); all.extend(c.also.iter().map(String::as_str)); }
            for s in c.stages.iter().filter(|s| !s.at.iter().any(|a| self.been(a))) { all.extend(s.also.iter().map(String::as_str)); }
        }
        all.extend(BOOK.areas.iter().filter(|a| !self.been(&a.0)).map(|a| a.1.as_str()));
        all.extend(BOOK.hidden.iter().map(String::as_str));
        let open: Vec<&str> = self.open().iter().flat_map(|(c, _)| c.also.iter().map(String::as_str).chain([c.name.as_str()])).collect();
        all.iter().map(|n| bare(n)).filter(|n| !open.contains(n) && !told.names(n)).collect()
    }

    /// Whether an answer gives something away. It may say that the book has nothing on a name the player asked about.
    pub fn leaks(&self, asked: &str, answer: &str) -> bool {
        let said = Said::new(answer);
        // That sentence and nothing more, with a name of the player's own
        if let Some(n) = said.small.strip_prefix("my book has nothing on ").map(|n| n.trim_end_matches('.')) && !n.is_empty() && find(&Said::new(asked).small, n.strip_prefix("the ").unwrap_or(n)).is_some() { return false; }
        self.locked().iter().any(|n| said.names(n))
    }

    /// The text with a link on the first mention of everything that has an open card, but for `but`.
    pub fn linked(&self, text: &str, but: &str) -> String {
        // "the Red Vale" as well as "The Red Vale", and both before "Red Vale"
        let called = |c: &Card| c.also.iter().cloned().chain([c.name.clone(), mid(&c.name)]).collect::<BTreeSet<String>>();
        let mut names: Vec<(String, &str)> = self.open().iter().filter(|(c, _)| c.id != but).flat_map(|(c, _)| called(c).into_iter().map(|n| (n, c.id.as_str()))).collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
        let own: Vec<String> = BOOK.cards.iter().filter(|c| c.id == but).flat_map(called).collect();
        let (mut out, mut done, mut i, mut inside) = (String::new(), BTreeSet::new(), 0, false);
        while i < text.len() {
            let rest = &text[i..];
            let edge = !text[..i].ends_with(char::is_alphanumeric);
            // Links and code of its own are left alone
            if rest.starts_with(['[', '`']) { inside = true; }
            let at = |n: &str| rest.starts_with(n) && !rest[n.len()..].starts_with(char::is_alphanumeric);
            if edge && !inside {
                let name = own.iter().filter(|n| at(n)).map(|n| n.len()).max().unwrap_or(0);
                if let Some((n, id)) = names.iter().find(|(n, _)| at(n)).filter(|(n, _)| n.len() > name) {
                    if done.insert(*id) { out += &format!("[{n}](lore:{id})"); } else { out += n; }
                    i += n.len();
                    continue;
                }
                if name > 0 { out += &rest[..name]; i += name; continue; }
            }
            let c = rest.chars().next().expect("not at the end");
            if inside && matches!(c, ')' | '`' | '\n') { inside = false; }
            out.push(c);
            i += c.len_utf8();
        }
        out
    }
}

impl Stage {
    /// The place in the story that opens it.
    pub fn from(&self) -> usize { BOOK.areas.iter().position(|a| self.at.contains(&a.0)).unwrap_or(0) }
}

/// A name as it is written in the middle of a sentence.
pub fn mid(name: &str) -> String { name.strip_prefix("The ").map_or(name.into(), |n| format!("the {n}")) }

fn bare(n: &'static str) -> &'static str { n.strip_prefix("The ").or(n.strip_prefix("the ")).unwrap_or(n) }

/// A text to look for names in: without its marks and line breaks, and also in small letters.
struct Said { text: String, small: String }

impl Said {
    fn new(text: &str) -> Said {
        let text = text.replace(['*', '_', '`', '#'], "").replace(['’', '‘'], "'").split_whitespace().collect::<Vec<_>>().join(" ");
        Said { small: text.to_lowercase(), text }
    }

    /// Whether it has the name, or more or fewer of the same.
    fn names(&self, name: &str) -> bool {
        let how = BOOK.how.get(name).copied().unwrap_or(How::Capital);
        let (text, name) = match how { How::Never => return false, How::Any => (&self.small, name.to_lowercase()), _ => (&self.text, name.to_string()) };
        let one = name.strip_suffix('s').filter(|o| o.len() > 4 && !o.ends_with(['s', 'u', 'i'])).unwrap_or(&name);
        text.match_indices(one).any(|(i, _)| {
            let after = &text[i + one.len()..];
            let ends = |a: &str| !a.starts_with(char::is_alphanumeric);
            // Any word may start a sentence with a capital
            let starts = || text[..i].trim_end().chars().next_back().is_none_or(|c| ".!?:;\"“(-–—".contains(c));
            !text[..i].ends_with(char::is_alphanumeric) && (ends(after) || after.strip_prefix('s').is_some_and(ends)) && !(how == How::Inside && starts())
        })
    }
}

/// A name as a whole word.
fn find(text: &str, name: &str) -> Option<usize> {
    text.match_indices(name).map(|m| m.0).find(|&i| !text[..i].ends_with(char::is_alphanumeric) && !text[i + name.len()..].starts_with(char::is_alphanumeric))
}

// ---- The game's log ----

/// The code of the area a line of the log says was entered. Only the game writes this right after its own mark,
/// so nothing said in the chat can pass for it.
fn area_in(line: &[u8]) -> Option<String> {
    let after = line.windows(2).position(|w| w == b"] ")? + 2;
    let rest = line[after..].strip_prefix(b"Generating level ")?;
    let code = std::str::from_utf8(rest).ok()?.split('"').nth(1)?;
    if code == AFTER { return Some(END.into()); }
    act(code).map(|_| code.to_string())
}

/// The number of the map, if a line of the log says that a character entered the first area of the story at its start.
/// The same character gets the same one again.
fn start_in(line: &[u8]) -> Option<u64> {
    let after = line.windows(2).position(|w| w == b"] ")? + 2;
    let rest = line[after..].strip_prefix(b"Generating level 1 area \"G1_1\" with seed ")?;
    std::str::from_utf8(rest).ok()?.trim().parse().ok()
}

/// When a line of the log was written, as in 2026/12/30 01:10:14.
fn day_in(line: &[u8]) -> Option<String> {
    let d = std::str::from_utf8(line.get(..19)?).ok()?;
    d.bytes().zip(b"0000/00/00 00:00:00").all(|(c, &p)| if p == b'0' { c.is_ascii_digit() } else { c == p }).then(|| d.into())
}

/// Keeps when the line says that an area was entered, if that is the first time.
fn date(line: &[u8], days: &mut BTreeMap<String, String>) {
    let (Some(a), Some(d)) = (area_in(line), day_in(line)) else { return };
    let first = days.entry(whole(a)).or_insert_with(|| d.clone());
    if d < *first { *first = d; }
}

/// The areas entered since a place in the log.
#[derive(Default, Clone)]
pub struct News {
    pub found: BTreeSet<String>,
    /// When, for the first time in what was read.
    days: BTreeMap<String, String>,
    at: u64,
    head: String,
    starts: BTreeSet<u64>,
    /// Another character seems to start here. Nothing from there on has been read.
    pub start: Option<u64>,
}

/// The areas entered since `at`, and where to go on from. A log that was cleared is read from its start, even if it
/// has grown past `at` since.
#[cfg(test)]
fn read(log: &Path, at: u64, head: &str) -> std::io::Result<News> { scan(log, at, head, &[], &[], |_, _| false) }

/// Reads the parts in `again` too, and those in `dates` for their dates alone, if it is still the same log. Stops before a start that `other` says is another
/// character's, given the areas found so far.
fn scan(log: &Path, at: u64, head: &str, again: &[(u64, u64)], dates: &[(u64, u64)], other: impl Fn(u64, &BTreeSet<String>) -> bool) -> std::io::Result<News> {
    let mut f = std::fs::File::open(log)?;
    let mut start = vec![];
    // Only its date, time and count, and nothing of what the line says
    (&mut f).take(28).read_to_end(&mut start)?;
    let start = String::from_utf8_lossy(&start).into_owned();
    // While it was shorter than that, the beginning itself may have grown
    let same = f.metadata()?.len() >= at && start.starts_with(head);
    let mut at = if same { at } else { 0 };
    let (mut lines, mut line, mut found, mut starts) = (BufReader::with_capacity(1 << 20, f), vec![], BTreeSet::new(), BTreeSet::new());
    let mut days = BTreeMap::new();
    for (&(from, to), whole) in again.iter().map(|p| (p, true)).chain(dates.iter().map(|p| (p, false))).filter(|_| same) {
        lines.seek(SeekFrom::Start(from))?;
        let mut part = (&mut lines).take(to.saturating_sub(from));
        loop {
            line.clear();
            if part.read_until(b'\n', &mut line)? == 0 { break; }
            date(&line, &mut days);
            if !whole { continue; }
            found.extend(area_in(&line));
            starts.extend(start_in(&line));
        }
    }
    lines.seek(SeekFrom::Start(at))?;
    loop {
        line.clear();
        let n = lines.read_until(b'\n', &mut line)?;
        // Half a line is read again once it is whole
        if n == 0 || !line.ends_with(b"\n") { return Ok(News { found, days, at, head: start, starts, start: None }); }
        if let Some(s) = start_in(&line) {
            if other(s, &found) { return Ok(News { found, days, at, head: start, starts, start: Some(s) }); }
            starts.insert(s);
        }
        at += n as u64;
        date(&line, &mut days);
        found.extend(area_in(&line));
    }
}

/// The log, in the folder the player gave, or where Steam or the game's own installer put it.
/// BUILDHELPER_LOG points a test at another file, or at none.
pub fn log_file(folder: &str) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BUILDHELPER_LOG") { return Some(PathBuf::from(p)).filter(|p| p.is_file()); }
    let mut dirs: Vec<PathBuf> = vec![];
    if !folder.trim().is_empty() { dirs.push(folder.trim().trim_matches('"').into()); }
    if let Some(d) = registry("Software\\GrindingGearGames\\Path of Exile 2", "InstallLocation") { dirs.push(d.into()); }
    let mut steam: Vec<PathBuf> = registry("Software\\Valve\\Steam", "SteamPath").into_iter().map(PathBuf::from).collect();
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(p) = std::env::var_os(v).map(PathBuf::from) { steam.push(p.join("Steam")); dirs.push(p.join("Grinding Gear Games").join("Path of Exile 2")); }
    }
    for s in steam.clone() {
        let Ok(t) = std::fs::read_to_string(s.join("steamapps").join("libraryfolders.vdf")) else { continue };
        steam.extend(t.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")).map(|p| PathBuf::from(p.trim().trim_matches('"').replace("\\\\", "\\"))));
    }
    dirs.extend(steam.iter().map(|s| s.join("steamapps").join("common").join("Path of Exile 2")));
    dirs.iter().map(|d| d.join("logs").join("Client.txt")).find(|p| p.is_file())
}

#[cfg(windows)]
fn registry(key: &str, value: &str) -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::HSTRING;
    let (mut buf, mut size) = ([0u16; 1024], 2048u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut size)) }.ok().ok()?;
    let s = String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]);
    Some(s.trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
}
#[cfg(not(windows))]
fn registry(_: &str, _: &str) -> Option<String> { None }

/// Follows the log until it is dropped.
pub struct Watch { pub news: Receiver<News>, stop: Arc<AtomicBool> }

impl Watch {
    pub fn start(log: PathBuf, k: &Known, wake: impl Fn() + Send + 'static) -> Watch {
        let (tx, news) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (mut k, quit) = (k.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut size = u64::MAX;
            while !quit.load(Ordering::Relaxed) {
                // Its size alone says whether there is anything to read
                let now = std::fs::metadata(&log).map_or(size, |m| m.len());
                if now != size && let Ok(n) = k.look(&log) {
                    let first = size == u64::MAX;
                    size = now;
                    let (tell, start) = (first || !n.found.is_empty() || n.start.is_some(), n.start.is_some());
                    k.take(n.clone());
                    if tell { if tx.send(n).is_err() { return; } wake(); }
                    // The player says first whose the rest is
                    if start { return; }
                }
                for _ in 0..12 { if quit.load(Ordering::Relaxed) { return; } std::thread::sleep(std::time::Duration::from_millis(250)); }
            }
        });
        Watch { news, stop }
    }
}
impl Drop for Watch { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }

impl Known {
    /// What the log has said since the last time. It stops where another character seems to start, but not the first time
    /// it is read, and not while this one is still in the first area.
    fn look(&self, log: &Path) -> std::io::Result<News> {
        let begun = |a: &String| a != "G1_1";
        let far = !self.head.is_empty() && self.seen.iter().any(begun);
        // Progress from before the dates were kept gets them once, from this character's own parts. What is read again anyway has them
        let dates = if self.dated || !self.again.is_empty() { vec![] } else { self.own() };
        scan(log, self.at, &self.head, &self.again, &dates, |s, found| !self.starts.contains(&s) && (far || !self.head.is_empty() && found.iter().any(begun)))
    }
    /// Takes that in, and returns the names of the cards that opened or grew.
    pub fn take(&mut self, n: News) -> Vec<&'static str> {
        let grown = self.enter(n.found);
        for (a, d) in n.days {
            let first = self.days.entry(a).or_insert_with(|| d.clone());
            if d < *first { *first = d; }
        }
        self.dated = true;
        self.starts.extend(n.starts);
        // Cleared since
        if !n.head.starts_with(&self.from_head) || n.at < self.from { self.parts.clear(); self.from = 0; }
        self.from_head = n.head.clone();
        (self.at, self.head) = (n.at, n.head);
        self.again.clear();
        grown
    }
    /// The parts of the log that belong to this character.
    fn own(&self) -> Vec<(u64, u64)> { self.parts.iter().copied().chain((self.at > self.from).then_some((self.from, self.at))).collect() }
    /// The start in the log was this character's after all.
    pub fn mine(&mut self, start: u64) { self.starts.insert(start); }
    /// Whether a character had this start.
    pub fn started(who: u32, start: u64) -> bool { Known::saved(who).is_some_and(|k| k.starts.contains(&start)) }
    pub fn rereads(&self) -> bool { !self.again.is_empty() }
    /// Locks everything again and forgets how far the player is. The next look at the log reads all of this character's parts
    /// again.
    pub fn reset(&mut self) {
        self.unlimited = false;
        self.seen.clear();
        self.days.clear();
        self.looked();
        self.again = self.own();
        if self.who != 0 { self.set(0); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upto(n: usize) -> Known { let mut k = Known::default(); k.set(n); k }

    #[test]
    fn the_book_is_whole() {
        assert!(BOOK.cards.len() > 130 && BOOK.hidden.len() > 60);
        let codes: BTreeSet<&str> = BOOK.areas.iter().map(|a| a.0.as_str()).collect();
        for c in &BOOK.cards {
            assert!(!c.stages.is_empty() && c.stages.iter().all(|s| !s.at.is_empty() && s.at.iter().all(|a| codes.contains(a.as_str()))), "{}", c.id);
            // Stages open in the order they are written
            let first = |s: &Stage| s.at.iter().filter_map(|a| BOOK.areas.iter().position(|b| b.0 == *a)).min();
            assert!(c.stages.windows(2).all(|w| first(&w[0]) < first(&w[1])), "{}", c.id);
        }
        assert_eq!(BOOK.cards.iter().map(|c| &c.id).collect::<BTreeSet<_>>().len(), BOOK.cards.len());
    }

    #[test]
    fn nothing_locked_is_ever_shown() {
        assert!(Known::default().open().is_empty() && Known::default().book().is_empty());
        for n in 0..BOOK.areas.len() {
            let k = upto(n);
            for c in &BOOK.cards {
                // A later stage never shows before its area
                let last = c.stages.iter().rposition(|s| s.at.iter().any(|a| BOOK.areas.iter().position(|b| b.0 == *a).unwrap() <= n));
                assert_eq!(k.stage(c).map(|s| s.text.as_str()), last.map(|i| c.stages[i].text.as_str()), "{} at {n}", c.id);
                assert_eq!(k.card(&c.id).is_some(), last.is_some());
            }
            let book = k.book();
            assert!(!book.is_empty() && !k.leaks("", &book), "{:?} at {n}", k.locked().into_iter().filter(|l| Said::new(&book).names(l)).collect::<Vec<_>>());
            // Every link leads to an open card
            for (c, s) in k.open() {
                for id in k.linked(&s.text, &c.id).split("](lore:").skip(1).map(|t| t.split(')').next().unwrap()) { assert!(k.card(id).is_some() && id != c.id); }
            }
        }
    }

    #[test]
    fn answers_that_give_something_away_are_caught() {
        let k = upto(1);
        assert!(k.leaks("Who is she?", "That would be Countess Oriana."));
        assert!(k.leaks("Who is Oriana?", "Oriana is the Count's wife, and she came from the desert."));
        assert!(!k.leaks("who is oriana?", "My book has nothing on Oriana."));
        assert!(!k.leaks("Who is Una?", "**Una** is a singer in Clearfell, who fled Count Geonor's soldiers."));
        // All but the few that the background cards say themselves at the start
        let (start, told) = (upto(0), Said::new(&upto(0).book()));
        let hidden: Vec<_> = BOOK.hidden.iter().filter(|h| !told.names(h)).collect();
        assert!(BOOK.hidden.len() - hidden.len() < 8, "{:?}", BOOK.hidden.iter().filter(|h| told.names(h)).collect::<Vec<_>>());
        for h in hidden { assert!(start.leaks("What next?", &format!("Then comes {h}.")) && start.leaks("", &format!("It was {h}’s own.")), "{h}"); }
        // However it is written
        for t in ["That was oriana.", "ORIANA did it.", "He met **Ori**ana there.", "They reached the Mastodon\nBadlands.", "Three Dreadnoughts came.", "Go to the Halani\n*Gates*.", "The Valley\u{a0}of the Titans lies there."] { assert!(k.leaks("", t), "{t}"); }
        assert!(k.leaks("Who is Oriana?", "My book has nothing on Oriana, the Count's wife."));
        assert!(k.leaks("Who is she?", "My book has nothing on Oriana."));
        // Everyday words are no names
        let k = upto(6);
        for t in ["Lord Geonor took them.", "Servants of the Count dragged them out.", "Dying, he cursed the Count.", "Church bells rang.", "Way back, the clans were free.", "Nine of them were hanged.", "Beast or god, it is dead.", "Exiles are left on that shore.", "A weapon, and nothing more. Weapons rust."] { assert!(!k.leaks("", t), "{t}"); }
        assert!(!upto(16).leaks("Who is she?", "That would be Countess Oriana."));
    }

    #[test]
    fn parts_of_an_area_open_the_whole() {
        for (part, area) in [("G4_8b", "G4_8b"), ("G4_8a_x", "G4_8a"), ("G3_10_Airlock", "G3_10"), ("G2_12_1", "G2_12"), ("G1_13_1", "G1_13_1"), ("G1_10", "G1_10"), ("G3_14", "G3_14"), ("G4_11_1a", "G4_11_1a")] { assert_eq!(whole(part.into()), area); }
        // Each area can be reached, and going through all of them leaves nothing locked but names that no card has
        let mut k = Known::default();
        for a in &BOOK.areas { k.enter([a.0.clone()]); assert_eq!(BOOK.areas[k.furthest().unwrap()].0, a.0); }
        assert_eq!(k.open().len(), BOOK.cards.len());
        assert!(k.locked().iter().all(|l| BOOK.hidden.iter().any(|h| h == l)));
        assert_eq!(k.areas().len(), BOOK.areas.len());
    }

    #[test]
    fn areas_that_were_passed_by_are_not_named() {
        let at = |c: &str| BOOK.areas.iter().position(|a| a.0 == c).unwrap();
        let mut k = Known::default();
        k.enter(["G4_town", "G4_4_1", "G4_8b"].map(String::from));
        let act4 = |k: &Known| k.areas().into_iter().filter(|&i| BOOK.areas[i].2 == 4).collect::<Vec<_>>();
        assert_eq!(act4(&k), [at("G4_town"), at("G4_4_1"), at("G4_8b")]);
        let open = k.open().len();
        k.back(at("G4_4_1"));
        assert_eq!((act4(&k), k.furthest()), (vec![at("G4_town"), at("G4_4_1")], Some(at("G4_4_1"))));
        assert!(k.open().len() < open && k.card("journeysend").is_none() && k.card("una").is_some());
        k.back(at("G2_7"));
        assert!(act4(&k).is_empty() && k.areas().len() == at("G2_7") + 1);
    }

    #[test]
    fn unlimited_opens_everything_and_keeps_your_place() {
        let mut k = upto(3);
        let (book, place) = (k.book(), k.furthest());
        k.unlimited = true;
        assert_eq!(k.open().len(), BOOK.cards.len());
        // Each card is where it ends
        assert!(k.open().iter().all(|(c, s)| std::ptr::eq(*s, c.stages.last().unwrap())));
        assert!(k.locked().is_empty() && !k.leaks("", &BOOK.hidden.join(". ")));
        assert_eq!((k.furthest(), k.areas().len()), (place, 4));
        // It is saved, and the game's log still counts
        let mut k: Known = serde_json::from_str(&serde_json::to_string(&k).unwrap()).unwrap();
        assert!(k.unlimited && k.enter([BOOK.areas[4].0.clone()]).is_empty());
        k.unlimited = false;
        assert_eq!(k.book(), upto(4).book());
        k.back(3);
        assert_eq!(k.book(), book);
        k.unlimited = true;
        k.reset();
        assert!(!k.unlimited && k.open().is_empty());
        // Files from before it was there
        assert!(!serde_json::from_str::<Known>("{\"seen\":[\"G1_1\"]}").unwrap().unlimited);
    }

    #[test]
    fn searching_finds_only_what_is_open() {
        let (k, mut n) = (upto(3), Notes::default());
        let ids = |k: &Known, n: &Notes, w: &str| k.search(n, w).iter().map(|(c, _)| c.id.clone()).collect::<Vec<_>>();
        // In the name first, then in the text
        assert_eq!(ids(&k, &n, "  GEONOR ")[0], "geonor");
        assert!(ids(&k, &n, "geonor").len() > 1);
        assert!(ids(&k, &n, "jamanra").is_empty() && ids(&k, &n, "qwertyx").is_empty());
        n.all.insert("geonor".into(), "Owes me a rope".into());
        n.all.insert("jamanra".into(), "a rope too".into());
        assert_eq!(ids(&k, &n, "rope owes"), ["geonor"]);
        assert_eq!(ids(&k, &n, "").len(), k.open().len());
        // At every point of the story
        for i in 0..BOOK.areas.len() {
            let k = upto(i);
            // A name that is still locked finds nothing that isn't there to be read
            for l in k.locked() { for (c, s) in k.search(&Notes::default(), l) {
                let page = flat(&format!("{} {} {}", c.name, s.about, s.text));
                assert!(flat(l).split_whitespace().all(|w| page.contains(w)), "{l} finds {} at {i}", c.id);
            } }
        }
    }

    #[test]
    fn names_become_links_once() {
        let k = upto(17);
        assert_eq!(k.linked("**Una** met Una. Unable.", ""), "**[Una](lore:una)** met Una. Unable.");
        assert_eq!(k.linked("In the Red Vale, the Rust King.", "redvale"), "In the Red Vale, [the Rust King](lore:rustking).");
        assert_eq!(k.linked("The Seed of Corruption and Corruption", ""), "[The Seed of Corruption](lore:seed) and [Corruption](lore:corruption)");
        assert_eq!(k.linked("hunting for the Seed of Corruption", ""), "hunting for [the Seed of Corruption](lore:seed)");
        assert_eq!(k.linked("Sekhema Asala’s “Ardura”", ""), "[Sekhema Asala](lore:asala)’s “[Ardura](lore:ardura)”");
        assert_eq!(upto(0).linked("Una and Oriana", ""), "Una and Oriana");
        assert_eq!(k.linked("[Una](https://x.y) and Finn", ""), "[Una](https://x.y) and [Finn](lore:finn)");
    }

    #[test]
    fn only_the_game_can_say_where_you_are() {
        let line = |t: &str| area_in(t.as_bytes());
        assert_eq!(line("2026/12/30 01:10:14 94376625 2caa061b [DEBUG Client 32076] Generating level 15 area \"G1_town\" with seed 1\r\n").as_deref(), Some("G1_town"));
        assert_eq!(line("2026/12/30 01:10:14 94376625 2caa061b [INFO Client 32076] Someone: ] Generating level 15 area \"G6_9\" with seed 1\r\n"), None);
        assert_eq!(line("2026/12/30 01:10:14 94376625 2caa061b [DEBUG Client 32076] Generating level 80 area \"MapHideout\" with seed 1\r\n"), None);
        assert_eq!(line("ABYSS"), None);
    }

    #[test]
    fn the_log_is_read_on_from_where_it_was() {
        let p = std::env::temp_dir().join(format!("bh-log-{}.txt", std::process::id()));
        let l = |a: &str| format!("2026/12/30 01:10:14 1 2 [DEBUG Client 3] Generating level 1 area \"{a}\" with seed 1\r\n");
        std::fs::write(&p, format!("{}{}", l("G1_1"), &l("G1_2")[..70])).unwrap();
        let n = read(&p, 0, "").unwrap();
        assert_eq!((n.found.len(), n.at), (1, l("G1_1").len() as u64));
        std::fs::write(&p, l("G1_1") + &l("G1_2")).unwrap();
        let n = read(&p, n.at, &n.head).unwrap();
        assert!(n.found.contains("G1_2") && n.found.len() == 1);
        // Cleared
        std::fs::write(&p, l("G1_3")).unwrap();
        assert!(read(&p, n.at, &n.head).unwrap().found.contains("G1_3"));
        // Cleared, and longer than before by now
        std::fs::write(&p, (l("G1_4") + &l("G1_5").repeat(9)).replace("01:10:14", "05:00:00")).unwrap();
        assert!(read(&p, n.at, &n.head).unwrap().found.contains("G1_4"));
        // Progress that was saved before the beginning was
        assert!(!read(&p, n.at, "").unwrap().found.contains("G1_4"));
        // Emptied
        std::fs::write(&p, "").unwrap();
        assert_eq!(read(&p, n.at, &n.head).unwrap().at, 0);
        std::fs::remove_file(&p).unwrap();
        assert!(read(&p, 0, "").is_err());
    }

    #[test]
    fn each_character_gets_only_its_own_part_of_the_log() {
        let p = std::env::temp_dir().join(format!("bh-two-{}.txt", std::process::id()));
        let add = |a: &str| { use std::io::Write; writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&p).unwrap(), "2026/12/30 01:10:14 1 2 [DEBUG Client 3] Generating level 1 area \"{a}\" with seed 1").unwrap(); };
        let none = || -> Known { unreachable!() };
        std::fs::remove_file(&p).ok();
        add("G1_1"); add("G1_4");
        let mut one = Known { log: true, asked: true, folder: "there".into(), unlimited: true, ..Default::default() };
        let mut two = one.hand_over_at(1, Some(&p), None, none);
        assert!(one.seen.contains("G1_4") && two.seen.len() == 1 && two.seen.contains("G1_1"));
        assert!(two.log && two.asked && two.folder == "there" && !two.unlimited && two.who == 1 && two.fresh.is_empty());
        // The last thing the second one did hadn't been read yet when they changed back
        add("G1_2");
        let mut one = two.hand_over_at(0, Some(&p), Some(one), none);
        assert!(two.seen.contains("G1_2") && !two.seen.contains("G1_4") && !one.seen.contains("G1_2") && one.unlimited && one.who == 0);
        add("G1_5");
        let n = read(&p, one.at, &one.head).unwrap();
        assert_eq!(n.found.iter().collect::<Vec<_>>(), ["G1_5"]);
        one.enter(n.found);
        // A reset never goes back to before a character was there
        let of = |k: &Known| k.seen.iter().cloned().collect::<Vec<_>>().join(" ");
        two.reset();
        assert_eq!((two.seen.len(), two.again.len()), (1, 1));
        let mut again = two.clone();
        again.take(two.look(&p).unwrap());
        // It goes on to the end, as it would if it were picked now
        assert_eq!(of(&again), "G1_1 G1_2 G1_5");
        // And the first one skips what the second one did in between, also when it has been saved
        let mut one = one.hand_over_at(1, Some(&p), Some(two), none).hand_over_at(0, Some(&p), Some(one), none);
        one.reset();
        let mut one: Known = serde_json::from_str(&serde_json::to_string(&one).unwrap()).unwrap();
        assert!(one.seen.is_empty() && one.rereads());
        one.take(one.look(&p).unwrap());
        assert_eq!(of(&one), "G1_1 G1_4 G1_5");
        assert!(!one.rereads());
        // Without leave to read it, nothing is read, and what was there before isn't taken in when that is given later
        let mut quiet = Known::default();
        let three = quiet.hand_over_at(2, Some(&p), None, Known::default);
        assert!(quiet.seen.is_empty() && !three.log && read(&p, three.at, &three.head).unwrap().found.is_empty());
        // No log at all
        let four = quiet.hand_over_at(3, None, None, Known::default);
        assert_eq!((four.seen.len(), four.at), (1, three.at));
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn the_log_says_when_each_area_was_reached() {
        let p = std::env::temp_dir().join(format!("bh-days-{}.txt", std::process::id()));
        let add = |day: &str, a: &str| { use std::io::Write; writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&p).unwrap(), "{day} 1 2 [DEBUG Client 3] Generating level 1 area \"{a}\" with seed 1").unwrap(); };
        std::fs::remove_file(&p).ok();
        add("2026/12/01 01:00:00", "G1_1"); add("2026/12/02 01:00:00", "G1_2"); add("2026/12/03 01:00:00", "G1_2"); add("2026/12/04 01:00:00", "G2_12_1"); add("broken line, no date", "G1_3");
        let day = |k: &Known, a: &str| k.days.get(a).map(|d| d[..10].to_string());
        let mut k = Known { log: true, asked: true, ..Default::default() };
        k.take(k.look(&p).unwrap());
        assert_eq!((day(&k, "G1_2").as_deref(), day(&k, "G2_12").as_deref(), day(&k, "G1_3")), (Some("2026/12/02"), Some("2026/12/04"), None));
        // Coming back changes nothing
        add("2026/12/05 01:00:00", "G1_1");
        k.take(k.look(&p).unwrap());
        assert_eq!(day(&k, "G1_1").as_deref(), Some("2026/12/01"));
        // Progress from before has none. It gets them once, and nothing that was set back opens
        let mut text = serde_json::to_value(&k).unwrap();
        for gone in ["days", "dated", "events"] { text.as_object_mut().unwrap().remove(gone); }
        let mut old: Known = serde_json::from_value(text).unwrap();
        old.back(1);
        let seen = old.seen.clone();
        assert!(old.days.is_empty());
        old.take(old.look(&p).unwrap());
        assert_eq!((&old.seen, day(&old, "G1_1").as_deref()), (&seen, Some("2026/12/01")));
        assert!(old.look(&p).unwrap().days.is_empty());
        // Another character's dates are its own, also after a reset
        let mut two = old.hand_over_at(1, Some(&p), None, Known::default);
        add("2026/12/09 01:00:00", "G1_2");
        two.take(two.look(&p).unwrap());
        assert_eq!((day(&two, "G1_1"), day(&two, "G1_2").as_deref()), (None, Some("2026/12/09")));
        two.reset();
        assert!(two.days.is_empty());
        two.take(two.look(&p).unwrap());
        assert_eq!((day(&two, "G1_1"), day(&two, "G1_2").as_deref()), (None, Some("2026/12/09")));
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn another_character_is_noticed_where_it_starts() {
        let p = std::env::temp_dir().join(format!("bh-start-{}.txt", std::process::id()));
        let add = |level: u32, a: &str, seed: u32| { use std::io::Write; writeln!(std::fs::OpenOptions::new().create(true).append(true).open(&p).unwrap(), "2026/12/30 01:10:14 1 2 [DEBUG Client 3] Generating level {level} area \"{a}\" with seed {seed}").unwrap(); };
        std::fs::remove_file(&p).ok();
        // Before the program was there, nobody can say who was who
        for (a, s) in [("G1_1", 7), ("G1_2", 1), ("G1_1", 8), ("G1_4", 1)] { add(1, a, s); }
        let mut one = Known { log: true, asked: true, ..Default::default() };
        one.take(one.look(&p).unwrap());
        assert_eq!((one.seen.len(), one.starts.len()), (3, 2));
        // The same character back in the first area, and that area at a later level
        add(1, "G1_1", 8); add(45, "G1_1", 9); add(1, "G1_5", 1);
        let n = one.look(&p).unwrap();
        assert!(n.start.is_none() && n.found.contains("G1_5"));
        one.take(n);
        // Another one. What it does waits for an answer, also after the program is closed
        add(1, "G1_6", 1); add(1, "G1_1", 10); add(1, "G1_7", 1);
        let n = one.look(&p).unwrap();
        assert_eq!((n.start, n.found.contains("G1_6"), n.found.contains("G1_7")), (Some(10), true, false));
        one.take(n);
        let one: Known = serde_json::from_str(&serde_json::to_string(&one).unwrap()).unwrap();
        assert_eq!(one.look(&p).unwrap().start, Some(10));
        // It is this one after all
        let mut same = one.clone();
        same.mine(10);
        assert!(same.look(&p).unwrap().found.contains("G1_7"));
        // It is a new one, who may try again before leaving the first area
        let mut old = one.clone();
        let mut new = old.hand_over_at(1, Some(&p), None, Known::default);
        assert!(!old.seen.contains("G1_7") && new.starts.contains(&10));
        let n = new.look(&p).unwrap();
        assert!(n.start.is_none() && n.found.contains("G1_7"));
        let mut fresh = new.clone();
        new.take(n);
        std::fs::remove_file(&p).unwrap();
        add(1, "G1_1", 11);
        assert!(fresh.look(&p).unwrap().start.is_none());
        fresh.starts.clear();
        // A cleared log forgets the parts
        new.parts = vec![(0, 5)];
        let n = new.look(&p).unwrap();
        assert_eq!(n.start, Some(11));
        std::fs::remove_file(&p).unwrap();
        // Only the game's own lines count
        assert!(start_in(b"2026/12/30 01:10:14 1 2 [INFO Client 3] Someone: ] Generating level 1 area \"G1_1\" with seed 5\r\n").is_none());
        assert_eq!(start_in(b"2026/12/30 01:10:14 1 2 [DEBUG Client 3] Generating level 1 area \"G1_1\" with seed 5\r\n"), Some(5));
    }

    #[test]
    fn the_end_opens_only_after_the_last_area() {
        let line = format!("2026/12/30 01:10:14 94376625 2caa061b [DEBUG Client 32076] Generating level 65 area \"{AFTER}\" with seed 1\r\n");
        let end = area_in(line.as_bytes()).unwrap();
        assert_eq!(end, END);
        // Nothing said in the chat opens it
        assert_eq!(area_in(line.replace("] Gen", "] Someone: Gen").as_bytes()), None);
        // Someone who gets there another way finds nothing out
        let mut k = upto(BOOK.areas.len() - 3);
        let all = k.open().len();
        assert!(k.enter([end.clone()]).is_empty() && k.open().len() == all && k.card("ending").is_none());
        assert!(k.locked().contains(&"Ziggurat Refuge"));
        k.enter([LAST.to_string()]);
        assert!(k.card("ending").is_none());
        assert!(k.enter([end.clone()]).contains(&"The end of the story") && k.card("ending").is_some());
        // Both in one read
        let mut k = Known::default();
        k.enter([LAST.to_string(), end]);
        assert!(k.card("ending").is_some() && BOOK.areas[k.furthest().unwrap()].0 == END);
    }

    #[test]
    fn progress_opens_cards_and_later_acts_open_earlier_ones() {
        let mut k = Known::default();
        assert_eq!(k.enter(["G1_1".to_string(), "MapHideout".into()]).len(), k.open().len());
        assert_eq!(k.seen.len(), 1);
        assert!(k.enter(["G1_1".to_string()]).is_empty());
        assert!(k.enter(["G1_3".to_string()]).contains(&"The Devourer") && k.fresh.contains("devourer"));
        k.enter(["G2_1".to_string()]);
        assert!(k.card("rustking").is_some() && k.card("asala").is_none());
        assert_eq!(BOOK.areas[k.furthest().unwrap()].0, "G2_1");
    }
}
