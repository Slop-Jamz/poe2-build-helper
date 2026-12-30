//! Guides to keep open in game: Markdown, with "- [ ]" lines that can be ticked off.
use crate::settings;
use std::path::PathBuf;

pub struct Guide {
    pub title: String,
    pub sections: Vec<Section>,
    /// None for the one that comes with the program.
    pub file: Option<PathBuf>,
}

pub struct Section { pub title: String, pub parts: Vec<Part> }

#[derive(Debug, PartialEq)]
pub enum Part { Text(String), Step(String) }

pub fn read(text: &str, fallback: &str, file: Option<PathBuf>) -> Guide {
    let mut g = Guide { title: String::new(), sections: vec![], file };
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

pub fn all() -> Vec<Guide> {
    let mut out = vec![read(include_str!("../guides/endgame-trees.md"), "Endgame trees", None)];
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "md")).collect();
    files.sort();
    for p in files {
        if let Ok(t) = std::fs::read_to_string(&p) { out.push(read(&t, &p.file_stem().unwrap_or_default().to_string_lossy(), Some(p.clone()))); }
    }
    out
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
