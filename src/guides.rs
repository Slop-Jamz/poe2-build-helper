//! Guides to keep open in game: Markdown, with "- [ ]" lines that can be ticked off.
use crate::settings;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub struct Guide {
    pub title: String,
    pub sections: Vec<Section>,
    /// None for the one that comes with the program.
    pub file: Option<PathBuf>,
    /// Sections of the one that comes with the program which were changed or added here.
    pub changed: Vec<String>,
}

pub struct Section { pub title: String, pub parts: Vec<Part> }

#[derive(Debug, PartialEq)]
pub enum Part { Text(String), Step(String) }

pub fn read(text: &str, fallback: &str, file: Option<PathBuf>) -> Guide {
    let mut g = Guide { title: String::new(), sections: vec![], file, changed: vec![] };
    let mut parts: Vec<Part> = Vec::new();
    let mut section = String::new();
    let flush = |g: &mut Guide, title: &str, parts: &mut Vec<Part>| {
        parts.retain(|p| !matches!(p, Part::Text(t) if t.trim().is_empty()));
        if !parts.is_empty() { g.sections.push(Section { title: if title.is_empty() { "Start".into() } else { title.into() }, parts: std::mem::take(parts) }); }
    };
    for line in text.lines() {
        if let Some(t) = line.strip_prefix("# ").filter(|_| g.title.is_empty()) { g.title = t.trim().into(); continue; }
        if let Some(t) = line.strip_prefix("## ") { flush(&mut g, &section, &mut parts); section = t.trim().into(); continue; }
        let step = ["- [ ] ", "- [x] ", "* [ ] "].iter().find_map(|p| line.trim_start().strip_prefix(p));
        match (step, parts.last_mut()) {
            (Some(s), _) => parts.push(Part::Step(s.trim().into())),
            (None, Some(Part::Text(t))) => { t.push('\n'); t.push_str(line); }
            _ => parts.push(Part::Text(line.into())),
        }
    }
    flush(&mut g, &section, &mut parts);
    if g.title.is_empty() { g.title = fallback.into(); }
    g
}

fn folder() -> PathBuf { settings::dir().join("guides") }

/// Changes to the guide that comes with the program. They are kept beside it, by section, so the other
/// sections still improve when the program is updated.
fn changes() -> PathBuf { folder().join("endgame-trees.mine") }
fn bundled() -> Guide { read(include_str!("../guides/endgame-trees.md"), "Endgame trees", None) }

pub fn all() -> Vec<Guide> {
    let mut first = bundled();
    if let Ok(t) = std::fs::read_to_string(changes()) { for s in read(&t, "", None).sections { first.changed.push(s.title.clone()); first.put(s); } }
    let mut out = vec![first];
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
    files.sort();
    for p in files {
        if let Ok(t) = std::fs::read_to_string(&p) { out.push(read(&t, &p.file_stem().unwrap_or_default().to_string_lossy(), Some(p.clone()))); }
    }
    out
}

impl Section {
    fn text(&self) -> String { self.parts.iter().map(|p| match p { Part::Text(t) => t.trim_matches('\n').to_string() + "\n", Part::Step(t) => format!("- [ ] {t}") }).collect::<Vec<_>>().join("\n") }
    pub fn steps(&self) -> impl Iterator<Item = &String> { self.parts.iter().filter_map(|p| match p { Part::Step(t) => Some(t), _ => None }) }
}

impl Guide {
    pub fn find(&self, section: &str) -> Option<&Section> { self.sections.iter().find(|s| same(&s.title, section)) }
    /// In place of the section with that name, or as a new one. The sources stay last.
    fn put(&mut self, s: Section) {
        match self.sections.iter().position(|x| same(&x.title, &s.title)) {
            Some(i) => self.sections[i] = s,
            None => { let end = self.sections.iter().position(|x| x.title == "Sources").unwrap_or(self.sections.len()); self.sections.insert(end, s); }
        }
    }
    pub fn text(&self) -> String { format!("# {}\n", self.title) + &self.sections.iter().map(|s| format!("\n## {}\n\n{}\n", s.title, s.text().trim_end())).collect::<String>() }
    fn path(&self) -> PathBuf { self.file.clone().unwrap_or_else(changes) }
    fn old(&self) -> PathBuf { let mut p = self.path().into_os_string(); p.push(".before"); p.into() }
    pub fn can_undo(&self) -> bool { self.old().is_file() }

    /// Writes the file, after putting what it held aside for undo.
    fn write(&self, text: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(folder())?;
        let p = self.path();
        std::fs::write(self.old(), std::fs::read(&p).unwrap_or_default())?;
        let mut new = p.clone().into_os_string();
        new.push(".new");
        std::fs::write(&new, text)?;
        std::fs::rename(new, p)
    }

    /// Changes one section, or adds it.
    pub fn update(&self, section: &str, text: &str) -> Result<(), String> {
        let title = self.find(section).map_or(section, |s| &s.title).to_string();
        // A heading inside would start another section
        let text: String = text.lines().map(|l| if l.starts_with('#') { format!("**{}**\n", l.trim_start_matches('#').trim().trim_matches('*')) } else { format!("{l}\n") }).collect();
        let new = read(&format!("# x\n## {title}\n{text}"), "", None).sections.pop().ok_or("There is nothing to save.")?;
        let mut all = if self.file.is_some() { read(&std::fs::read_to_string(self.path()).map_err(|e| format!("Couldn't read the guide: {e}"))?, &self.title, None) }
            else { let t = std::fs::read_to_string(changes()).unwrap_or_default(); read(&t, &self.title, None) };
        all.title = self.title.clone();
        all.put(new);
        self.write(&all.text()).map_err(|e| format!("Couldn't save the guide: {e}"))
    }

    /// Drops a change to the guide that comes with the program: back to the original, or gone if there was none.
    pub fn drop_change(&self, section: &str) -> Result<(), String> {
        let mut all = read(&std::fs::read_to_string(changes()).map_err(|e| format!("Couldn't read the guide: {e}"))?, &self.title, None);
        all.sections.retain(|s| !same(&s.title, section));
        self.write(&all.text()).map_err(|e| format!("Couldn't save the guide: {e}"))
    }
    /// Whether the program came with that section.
    pub fn original(section: &str) -> bool { bundled().find(section).is_some() }

    /// Swaps with what was there before the last change, so a second press brings it back.
    pub fn undo(&self) -> Result<(), String> {
        std::fs::read_to_string(self.old()).and_then(|t| self.write(&t)).map_err(|e| format!("Couldn't undo: {e}"))
    }
}

fn same(a: &str, b: &str) -> bool { a.trim().eq_ignore_ascii_case(b.trim()) }

/// A change to a guide that an answer holds.
#[derive(Debug, PartialEq, Clone)]
pub struct Offer { pub guide: String, pub section: String, pub text: String }

/// Written as "GUIDE: Endgame trees / Atlas", the whole section, then "END GUIDE". One that is cut short is ignored.
pub fn offers(answer: &str) -> Vec<Offer> {
    let (mut out, mut open) = (vec![], None::<Offer>);
    for l in answer.lines() {
        let bare = l.trim().trim_matches(['*', '#', '`', ' ']);
        if let Some(t) = bare.strip_prefix("GUIDE:") {
            open = t.rsplit_once(" / ").map(|(g, s)| Offer { guide: g.trim().into(), section: s.trim().chars().take(40).collect(), text: String::new() }).filter(|o| !o.section.is_empty());
        } else if bare == "END GUIDE" { out.extend(open.take().filter(|o| !o.text.trim().is_empty())); }
        // Its own title again says nothing new
        else if let Some(o) = &mut open && !(o.text.is_empty() && (l.trim().is_empty() || l.starts_with('#') && same(bare, &o.section))) { o.text += l; o.text.push('\n'); }
    }
    out
}

/// The answer as shown, with those markers made readable.
pub fn shown(answer: &str) -> String {
    answer.lines().filter_map(|l| {
        let bare = l.trim().trim_matches(['*', '#', '`', ' ']);
        if bare == "END GUIDE" { return None; }
        Some(match bare.strip_prefix("GUIDE:") { Some(t) => format!("**For your guide: {}**\n", t.trim()), None => l.to_string() })
    }).collect::<Vec<_>>().join("\n")
}

pub fn key(guide: &str, section: &str, step: &str) -> String { format!("{guide} / {section} / {step}") }

/// What a step is about, without its notes: "Late: Water Adept (more maps)" is "wateradept". A step can name several.
fn names(step: &str) -> Vec<String> {
    let step = ["First: ", "Then: ", "Later: ", "Late: ", "Last: "].iter().find_map(|p| step.strip_prefix(p)).unwrap_or(step);
    let step = step.split(" (").next().unwrap_or("").split(": ").next().unwrap_or("");
    step.split(", ").map(|n| n.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()).filter(|n| n.len() > 3).collect()
}

/// When a section was rewritten, its ticks move to the steps that are about the same thing.
pub fn carry(guides: &[Guide], ticked: &mut BTreeSet<String>) -> bool {
    let mut changed = false;
    for g in guides {
        for s in &g.sections {
            let start = key(&g.title, &s.title, "");
            let now: BTreeSet<String> = s.steps().map(|t| key(&g.title, &s.title, t)).collect();
            let lost: Vec<String> = ticked.iter().filter(|k| k.starts_with(&start) && !now.contains(*k)).cloned().collect();
            let done: BTreeSet<String> = lost.iter().flat_map(|k| names(&k[start.len()..])).collect();
            let mut found = BTreeSet::new();
            for t in s.steps() {
                let n = names(t);
                if !n.is_empty() && n.iter().all(|n| done.contains(n)) { changed |= ticked.insert(key(&g.title, &s.title, t)); found.extend(n); }
            }
            // One that fits nothing now is kept, in case the change is undone
            for k in lost { if names(&k[start.len()..]).iter().any(|n| found.contains(n)) { ticked.remove(&k); changed = true; } }
        }
    }
    changed
}

/// Every guide in full, for Claude.
pub fn describe(guides: &[Guide]) -> String {
    let mut o = String::new();
    for g in guides {
        let t = g.text();
        if o.len() + t.len() > 60_000 { o += &format!("# {} (too long to include)\n\n", g.title); } else { o += &t; o.push('\n'); }
    }
    o
}

/// Keeps some Markdown as a guide. Gives back its title.
pub fn add(text: &str) -> Result<String, String> {
    let text = text.trim();
    let first = text.lines().find(|l| !l.trim().is_empty()).ok_or("There is nothing to save.")?;
    let title: String = first.trim_start_matches(['#', '*', '-', ' ']).replace("**", "").chars().take(48).collect::<String>().trim().into();
    let title = if title.is_empty() { "Guide".to_string() } else { title };
    let name: String = title.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let name = name.trim_matches('-');
    let name = if name.is_empty() { "guide" } else { name };
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(folder())?;
        let mut path = folder().join(format!("{name}.md"));
        let mut n = 2;
        while path.exists() { path = folder().join(format!("{name}-{n}.md")); n += 1; }
        let body = if first.starts_with("# ") { text.to_string() } else { format!("# {title}\n\n{text}\n") };
        std::fs::write(path, body)
    };
    write().map_err(|e| format!("Couldn't save the guide: {e}"))?;
    Ok(title)
}

/// Takes a guide off the list but leaves its file, renamed.
pub fn remove(g: &Guide) -> Result<(), String> {
    let Some(p) = &g.file else { return Ok(()) };
    std::fs::rename(p, p.with_extension("removed")).map_err(|e| format!("Couldn't remove the guide: {e}"))
}
