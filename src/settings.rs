//! What is remembered between runs, in %APPDATA%\poe2-build-helper\settings.json.
use crate::build::Build;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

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
    /// One of skin::Skin::ALL. A name, so a skin this version doesn't have can't spoil the rest of the file.
    pub skin: String,
    /// A file in the fonts folder. Empty is the skin's own lettering.
    pub font: String,
    /// How large everything in the window is, in percent.
    pub scale: u16,
    /// A shadow around the window.
    pub shadow: bool,
    /// What stands in for the window while it is hidden, one of charm::Kind::ALL. Empty is nothing.
    #[serde(deserialize_with = "widget")]
    pub widget: String,
    /// How large that is, in percent.
    pub widget_scale: u16,
    /// Whether the worn skin is lit by the colours on the screen around the window, and by the mouse.
    pub light: bool,
    /// How that light looks.
    pub tune: crate::light::Tune,
    /// Whether a blurred picture of what is behind the window shows through it, in any skin.
    pub blur: bool,
    pub glass: crate::frost::Glass,
    /// The most frames a second the window draws.
    pub fps: u16,
    /// The mouse pointer over the window, empty for the usual one, and its size in percent.
    pub pointer: String,
    pub pointer_scale: u16,
    /// That size as it used to be saved, when 100% was twice as large. Only read.
    #[serde(rename = "pointer_size", skip_serializing)]
    pub old_pointer_size: Option<u16>,
    /// How many times a second the light and the blur look at the screen.
    pub looks: u16,
    /// Ticked guide steps, as "guide / section / step".
    pub ticked: BTreeSet<String>,
}

/// For a day this only said whether there was one, which was the medallion.
fn widget<'a, D: serde::Deserializer<'a>>(d: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Was { On(bool), Named(String) }
    Ok(match Was::deserialize(d)? { Was::On(true) => "medallion".into(), Was::On(false) => String::new(), Was::Named(s) => s })
}

impl Default for Settings {
    fn default() -> Self {
        Settings { who: Default::default(), others: vec![], made: 0, refresh_key: "F7".into(), hide_key: "F8".into(), shot_key: "F9".into(), currency: String::new(), model: String::new(), skin: "exile".into(), font: String::new(), scale: 100, shadow: true, widget: String::new(), widget_scale: 100, light: false, tune: Default::default(), blur: false, glass: Default::default(), fps: 60, pointer: String::new(), pointer_scale: 100, old_pointer_size: None, looks: 10, ticked: BTreeSet::new() }
    }
}

/// The least and most of `scale`.
pub const SCALE: (u16, u16) = (70, 160);
/// The least and most of `fps` and of `looks`.
pub const FPS: (u16, u16) = (15, 240);
pub const LOOKS: (u16, u16) = (1, 30);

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
    open("settings.json", |t| read(&String::from_utf8_lossy(t))).unwrap_or_default()
}

/// What went wrong with files, for the player, and the files that couldn't be read, which `write` leaves alone.
static TROUBLE: Mutex<(Vec<String>, BTreeSet<String>)> = Mutex::new((vec![], BTreeSet::new()));
pub fn trouble() -> Vec<String> { std::mem::take(&mut TROUBLE.lock().unwrap_or_else(|e| e.into_inner()).0) }

/// Reads one of our files. A damaged one is kept under another name, and one that can't be opened isn't written over later.
pub fn open<T>(name: &str, read: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let p = dir().join(name);
    let mut tries = 0;
    let data = loop {
        match std::fs::read(&p) {
            Ok(d) => break d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            // Another program may be looking at it for a moment
            Err(_) if tries < 10 => { tries += 1; std::thread::sleep(std::time::Duration::from_millis(50)); }
            Err(e) => { tell(format!("Couldn't open {name}: {e} It is left as it is, and nothing new is saved in it until you start this program again."), Some(name)); return None; }
        }
    };
    if let Some(t) = read(&data) { return Some(t); }
    let kept = (1..).map(|i| p.with_extension(if i == 1 { "damaged.json".into() } else { format!("damaged-{i}.json") })).find(|k| std::fs::read(k).map_or(true, |d| d == data)).expect("one of them is free");
    let kept_as = kept.file_name().unwrap_or_default().to_string_lossy().into_owned();
    match std::fs::write(&kept, &data) {
        Ok(()) => tell(format!("{name} was damaged, so this starts without it. The old file is kept as {kept_as}."), None),
        Err(e) => tell(format!("{name} is damaged and couldn't be copied: {e} It is left as it is, and nothing new is saved in it."), Some(name)),
    }
    None
}

fn tell(text: String, shut: Option<&str>) {
    let mut t = TROUBLE.lock().unwrap_or_else(|e| e.into_inner());
    if !t.0.contains(&text) { t.0.push(text); }
    t.1.extend(shut.map(String::from));
}

fn read(text: &str) -> Option<Settings> {
    let mut s: Settings = serde_json::from_str(text).ok()?;
    // The pointer stays as large as it was. The old size isn't saved again, so this is done once
    if let Some(old) = s.old_pointer_size.take() { s.pointer_scale = old.saturating_mul(2).clamp(crate::cursor::SIZES.0, crate::cursor::SIZES.1); }
    s.scale = s.scale.clamp(SCALE.0, SCALE.1);
    Some(s)
}

pub fn save(s: &Settings) -> Result<(), String> {
    write("settings.json", &serde_json::to_vec_pretty(s).unwrap_or_default()).map_err(|e| format!("Couldn't save your settings: {e}"))
}

/// Through a second file, so a crash can't leave half of one.
pub fn write(name: &str, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if TROUBLE.lock().unwrap_or_else(|e| e.into_inner()).1.contains(name) { return Err(std::io::Error::other("the old file couldn't be opened, so it isn't written over. Start this program again.")); }
    std::fs::create_dir_all(dir())?;
    let tmp = dir().join(format!("{name}.new"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(data)?;
    // On the disk before it takes the old one's place, in case the power goes
    f.sync_all()?;
    drop(f);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_pointer_keeps_its_size() {
        let s = read(r#"{"pointer":"shell","pointer_size":50}"#).unwrap();
        assert_eq!(s.pointer_scale, 100);
        let again = serde_json::to_string(&s).unwrap();
        assert!(!again.contains("pointer_size"));
        assert_eq!(read(&again).unwrap().pointer_scale, 100);
        assert_eq!(read(r#"{"pointer_size":200}"#).unwrap().pointer_scale, 400);
        assert_eq!(read("{}").unwrap().pointer_scale, 100);
    }

    #[test]
    fn the_scale_stays_usable() {
        assert_eq!([r#"{}"#, r#"{"scale":0}"#, r#"{"scale":130}"#, r#"{"scale":9000}"#].map(|t| read(t).unwrap().scale), [100, 70, 130, 160]);
    }

    #[test]
    fn new_defaults_leave_saved_settings_alone() {
        let s = read("{}").unwrap();
        assert_eq!((s.light, s.tune.glow, s.tune.dark, s.fps, s.looks), (false, 50, 100, 60, 10));
        let s = read(r#"{"light":true,"tune":{"glow":100,"dark":65},"fps":172,"looks":30}"#).unwrap();
        assert_eq!((s.light, s.tune.glow, s.tune.dark, s.fps, s.looks), (true, 100, 65, 172, 30));
    }
}
