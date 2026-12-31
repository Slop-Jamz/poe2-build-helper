//! What is remembered between runs, in %APPDATA%\poe2-build-helper\settings.json.
use crate::build::Build;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// What belongs to one character. Its chat and copied guide are in files of their own.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Character {
    /// Never used again, even after the character is removed.
    pub id: u32,
    /// What the player calls it. Empty is the name in its link.
    pub name: String,
    pub profile: String,
    /// The build to follow, as it was pasted or downloaded.
    pub goal: String,
    pub goal_name: String,
    /// Chosen passive, gem and gear set of that build.
    pub pick: (usize, usize, usize),
    /// The character, as last copied from poe.ninja.
    pub me: String,
    /// When that was read.
    pub me_when: String,
    /// The character before that, so Claude can say what changed.
    pub before: String,
    pub before_when: String,
    /// The web page of the build they follow.
    pub guide_url: String,
    /// What Claude should always know.
    pub notes: String,
}

impl Character {
    pub fn title(&self, me: Option<&Build>) -> String {
        if !self.name.trim().is_empty() { return self.name.trim().into(); }
        match (self.profile.split_once("/character/").map(|p| p.1.split('/').next().unwrap_or("")).filter(|n| !n.is_empty()), me.map(Build::kind).filter(|k| !k.is_empty())) {
            (Some(n), _) => n.into(),
            (None, Some(k)) => k.into(),
            _ if self.id == 0 => "My character".into(),
            _ => format!("New character {}", self.id),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The character in use. Its fields sit beside the others, as they did when there was only one.
    #[serde(flatten)]
    pub who: Character,
    pub others: Vec<Character>,
    /// The newest character's number.
    pub made: u32,
    pub refresh_key: String,
    pub hide_key: String,
    pub shot_key: String,
    /// What the player has to spend, in their own words.
    pub currency: String,
    /// Empty is Claude Code's own choice.
    pub model: String,
    /// Ticked guide steps, as "guide / section / step".
    pub ticked: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { who: Default::default(), others: vec![], made: 0, refresh_key: "F7".into(), hide_key: "F8".into(), shot_key: "F9".into(), currency: String::new(), model: String::new(), ticked: BTreeSet::new() }
    }
}

impl Settings {
    /// Makes another character the one in use. The rest keep their order.
    pub fn switch(&mut self, id: u32) -> bool {
        let Some(i) = self.others.iter().position(|c| c.id == id) else { return false };
        std::mem::swap(&mut self.who, &mut self.others[i]);
        self.others.sort_by_key(|c| c.id);
        true
    }
    pub fn add(&mut self) {
        self.made += 1;
        self.others.push(std::mem::replace(&mut self.who, Character { id: self.made, ..Default::default() }));
        self.others.sort_by_key(|c| c.id);
    }
    /// Takes the one in use off the list, and goes to the first that is left.
    pub fn remove(&mut self) -> Option<Character> {
        if self.others.is_empty() { return None; }
        let next = self.others.remove(0);
        Some(std::mem::replace(&mut self.who, next))
    }
}

/// The first character's files have the plain names from before there could be more.
pub fn file(what: &str, id: u32) -> String { if id == 0 { format!("{what}.json") } else { format!("{what}-{id}.json") } }

/// BUILDHELPER_DIR points a test at another folder.
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("BUILDHELPER_DIR") { return d.into(); }
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).unwrap_or_else(|| ".".into());
    base.join("poe2-build-helper")
}

pub fn load() -> Settings {
    let p = dir().join("settings.json");
    let Ok(t) = std::fs::read_to_string(&p) else { return Settings::default() };
    // Saving would write over whatever can't be read, so it is kept
    serde_json::from_str(&t).unwrap_or_else(|_| { let _ = std::fs::rename(&p, dir().join("settings-unreadable.json")); Settings::default() })
}

pub fn save(s: &Settings) -> Result<(), String> {
    write("settings.json", &serde_json::to_vec_pretty(s).unwrap_or_default()).map_err(|e| format!("Couldn't save your settings: {e}"))
}

/// Through a second file, so a crash can't leave half of one.
pub fn write(name: &str, data: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir())?;
    let tmp = dir().join(format!("{name}.new"));
    std::fs::write(&tmp, data)?;
    std::fs::rename(tmp, dir().join(name))
}

/// Adds to the record of questions, answers and the pages behind them. Starts over at a megabyte.
pub fn log(text: &str) {
    use std::io::Write;
    let p = dir().join("log.txt");
    let big = std::fs::metadata(&p).is_ok_and(|m| m.len() > 1 << 20);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!big).truncate(big).open(p) { let _ = f.write_all(text.as_bytes()); }
}

/// A web address that is safe to open and to pass on.
pub fn valid_page(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://")) && url.len() < 500 && !url.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>".contains(c))
}

/// Only a poe.ninja character page may be opened.
pub fn valid_profile(url: &str) -> bool {
    url.strip_prefix("https://poe.ninja/poe2/profile/").is_some_and(|r| r.contains("/character/") && !r.contains(char::is_whitespace) && !r.contains('"'))
}
