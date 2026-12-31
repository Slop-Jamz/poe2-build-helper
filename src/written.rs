//! The web page of the build guide, as text the player copied from it. Guides like Mobalytics' only
//! show one version at a time, and Claude can't click through them, so each can be added here.
use crate::settings;
use std::collections::HashSet;

/// Roughly 20,000 tokens, sent once in each chat.
const MAX: usize = 80_000;

pub struct Written { pub parts: Vec<String>, id: u32 }

impl Written {
    pub fn load(id: u32) -> Written { Written { id, parts: std::fs::read_to_string(settings::dir().join(settings::file("build-guide", id))).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() } }
    fn save(&self) -> Result<(), String> { settings::write(&settings::file("build-guide", self.id), &serde_json::to_vec(&self.parts).unwrap_or_default()).map_err(|e| format!("Couldn't save the guide: {e}")) }
    pub fn len(&self) -> usize { self.parts.iter().map(String::len).sum() }
    pub fn clear(&mut self) -> Result<(), String> { self.parts.clear(); self.save() }

    /// Keeps only what earlier parts don't already say. Returns how many words were new.
    pub fn add(&mut self, text: &str) -> Result<usize, String> {
        if text.trim().len() < 200 { return Err("That's too short to be a guide page. On the page press Ctrl+A, then Ctrl+C, and try again.".into()); }
        let seen: HashSet<&str> = self.parts.iter().flat_map(|p| p.lines()).filter(|l| l.len() > 40).collect();
        let new: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !seen.contains(l)).collect();
        // Short lines, such as item names, are kept even when repeated, so they alone don't make a page new
        if !self.parts.is_empty() && new == self.parts.last().map(|p| p.lines().filter(|l| l.len() <= 40).collect::<Vec<_>>()).unwrap_or_default() { return Err("That page is already added.".into()); }
        let new = new.join("\n");
        if self.len() + new.len() > MAX { return Err("That's more guide than Claude can take in for every chat. Clear it and add only the versions you need.".into()); }
        let words = new.split_whitespace().count();
        self.parts.push(new);
        self.save()?;
        Ok(words)
    }

    /// For Claude.
    pub fn describe(&self, url: &str) -> String {
        let mut o = String::new();
        if !url.is_empty() { o += &format!("Page: {url}\n"); }
        for (i, p) in self.parts.iter().enumerate() { o += &format!("\n--- Text the player copied from it, part {} ---\n{p}\n", i + 1); }
        o
    }
}
