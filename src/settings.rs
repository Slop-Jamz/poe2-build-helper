//! What is remembered between runs, in %APPDATA%\poe2-build-helper\settings.json.
use serde::{Deserialize, Serialize};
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
    pub refresh_key: String,
    pub hide_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { profile: String::new(), goal: String::new(), goal_name: String::new(), pick: (0, 0, 0), me: String::new(), refresh_key: "F7".into(), hide_key: "F8".into() }
    }
}

/// BUILDHELPER_DIR points a test at another folder.
fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("BUILDHELPER_DIR") { return d.into(); }
    let base = std::env::var_os("APPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).unwrap_or_else(|| ".".into());
    base.join("poe2-build-helper")
}

pub fn load() -> Settings {
    std::fs::read_to_string(dir().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<(), String> {
    let d = dir();
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&d)?;
        // Through a second file, so a crash can't leave half of one
        let tmp = d.join("settings.json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
        std::fs::rename(tmp, d.join("settings.json"))
    };
    write().map_err(|e| format!("Couldn't save your settings: {e}"))
}

/// Only a poe.ninja character page may be opened.
pub fn valid_profile(url: &str) -> bool {
    url.strip_prefix("https://poe.ninja/poe2/profile/").is_some_and(|r| r.contains("/character/") && !r.contains(char::is_whitespace) && !r.contains('"'))
}
