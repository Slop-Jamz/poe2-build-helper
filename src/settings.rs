//! What is remembered between runs, in %APPDATA%\poe2-build-helper\settings.json.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub profile: String,
    /// The build to follow, as it was pasted or downloaded.
    pub goal: String,
    pub goal_name: String,
    /// Chosen passive, gem and gear set of that build.
    pub pick: (usize, usize, usize),
    /// The character, as last copied from poe.ninja.
    pub me: String,
    /// The character before that, so Claude can say what changed.
    pub before: String,
    pub before_when: String,
    pub refresh_key: String,
    pub hide_key: String,
    pub shot_key: String,
    /// When the character was read.
    pub me_when: String,
    /// What the player has to spend, in their own words.
    pub currency: String,
    /// The web page of the build they follow.
    pub guide_url: String,
    /// What Claude should always know.
    pub notes: String,
    /// Empty is Claude Code's own choice.
    pub model: String,
    /// Ticked guide steps, as "guide / section / step".
    pub ticked: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { profile: String::new(), goal: String::new(), goal_name: String::new(), pick: (0, 0, 0), me: String::new(), before: String::new(), before_when: String::new(), refresh_key: "F7".into(), hide_key: "F8".into(), shot_key: "F9".into(), me_when: String::new(), currency: String::new(), guide_url: String::new(), notes: String::new(), model: String::new(), ticked: BTreeSet::new() }
    }
}

/// BUILDHELPER_DIR points a test at another folder.
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("BUILDHELPER_DIR") { return d.into(); }
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).unwrap_or_else(|| ".".into());
    base.join("poe2-build-helper")
}

pub fn load() -> Settings {
    std::fs::read_to_string(dir().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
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
