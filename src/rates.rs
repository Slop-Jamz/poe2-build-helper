//! What currencies are worth, from poe2scout.com. Asked for only while this program is in use, once an hour at most.
use crate::settings;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://api.poe2scout.com/poe2/Leagues";
const HOUR: u64 = 3600;

#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Price {
    pub id: String,
    pub name: String,
    /// In Exalted Orbs.
    pub ex: f64,
}

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Rates {
    pub league: String,
    /// Dearest first.
    pub prices: Vec<Price>,
    /// The profile link it was for, which decides the league.
    pub profile: String,
    pub at: u64,
}

fn clock() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

impl Rates {
    pub fn load() -> Rates { settings::open("rates.json", |t| serde_json::from_slice(t).ok()).unwrap_or_default() }
    pub fn minutes_old(&self) -> u64 { clock().saturating_sub(self.at) / 60 }
    fn stale(&self, profile: &str) -> bool { self.prices.is_empty() || !self.suits(profile) || clock().abs_diff(self.at) >= HOUR }
    /// Another character in the same league can use the same prices, and one with no link yet uses whatever there is.
    fn suits(&self, profile: &str) -> bool { let l = slug(profile); l.is_empty() || l == slug(&self.profile) }
    pub fn ex(&self, id: &str) -> Option<f64> { self.prices.iter().find(|p| p.id == id).map(|p| p.ex) }

    /// "1 Divine = 17.4 Chaos = 380 Exalted"
    pub fn headline(&self) -> Option<String> {
        let (d, c) = (self.ex("divine")?, self.ex("chaos")?);
        Some(format!("1 Divine = {} Chaos = {} Exalted", num(d / c), num(d)))
    }

    /// An amount of Exalted Orbs in the largest unit that reads well.
    pub fn worth(&self, ex: f64) -> String {
        for (id, name) in [("divine", "Divine"), ("chaos", "Chaos")] {
            if let Some(v) = self.ex(id).filter(|v| ex >= *v) { return format!("{} {name}", num(ex / v)); }
        }
        format!("{} Exalted", num(ex))
    }

    /// Adds up "1 div, 139 chaos, 212 ex". Also gives back whatever it couldn't price.
    pub fn total(&self, text: &str) -> Option<(f64, Vec<String>)> {
        let low = text.to_lowercase();
        let (mut sum, mut unknown, mut any) = (0.0, vec![], false);
        let mut rest = low.as_str();
        while let Some(i) = rest.find(|c: char| c.is_ascii_digit()) {
            rest = &rest[i..];
            let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(rest.len());
            // "1,250" is one number, but the comma in "3, " ends it
            let Ok(n) = rest[..end].trim_end_matches([',', '.']).replace(',', "").parse::<f64>() else { rest = &rest[end..]; continue };
            rest = &rest[end..];
            let end = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
            let name = rest[..end].trim_matches(|c: char| !c.is_alphanumeric()).trim_end_matches(" and").trim();
            rest = &rest[end..];
            match self.find(name) { Some(v) => { sum += n * v; any = true; } None if !name.is_empty() => unknown.push(name.to_string()), None => {} }
        }
        any.then_some((sum, unknown))
    }

    /// The price of exactly that item, by its name or what players call it.
    pub fn exactly(&self, name: &str) -> Option<f64> {
        let low = name.to_lowercase();
        if let Some(id) = nick(&low) { return self.ex(id); }
        let bare = |n: &str| plain(n).trim_end_matches('s').to_string();
        let n = bare(&low);
        self.prices.iter().find(|p| !n.is_empty() && bare(&p.name) == n).map(|p| p.ex)
    }

    fn find(&self, name: &str) -> Option<f64> {
        let id = match name.trim_end_matches(" orbs").trim_end_matches(" orb").trim_end_matches('s') {
            "" => return None,
            _ if nick(name).is_some() => nick(name)?,
            n => return self.prices.iter().find(|p| p.id == n || p.name.to_lowercase().trim_end_matches('s') == n)
                .or_else(|| (n.len() > 3).then(|| self.prices.iter().filter(|p| p.name.to_lowercase().contains(n)).min_by_key(|p| p.name.len())).flatten()).map(|p| p.ex),
        };
        self.ex(id)
    }

    /// For Claude.
    pub fn describe(&self) -> String {
        if self.prices.is_empty() { return String::new(); }
        format!("League {}. {}. Value of one, in Exalted: {}\n", self.league, self.headline().unwrap_or_default(),
            self.prices.iter().map(|p| format!("{} {}", p.name, num(p.ex))).collect::<Vec<_>>().join(", "))
    }
}

/// What players call the three that prices are given in.
fn nick(low: &str) -> Option<&'static str> {
    Some(match low.trim_end_matches(" orbs").trim_end_matches(" orb").trim_end_matches('s') {
        "d" | "div" | "divine" => "divine",
        "c" | "chao" => "chaos",
        "e" | "ex" | "exa" | "exalt" | "exalted" => "exalted",
        _ => return None,
    })
}

/// Short, and as exact as a price needs to be.
pub fn num(v: f64) -> String {
    if v >= 100.0 {
        let s = format!("{v:.0}");
        let mut o = String::new();
        for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); } o.push(c); }
        return o;
    }
    let s = if v >= 10.0 { format!("{v:.1}") } else if v >= 0.1 { format!("{v:.2}") } else { format!("{v:.4}") };
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Keeps the prices fresh in the background.
pub struct Keeper { pub rates: Rates, pub error: String, coming: Option<Receiver<Result<Rates, String>>>, tried: u64, /// Of other leagues, so switching characters doesn't ask again
    other: Vec<Rates>,
    /// Everything else that stacks: runes, essences, omens and so on. Only the stash needs these.
    more: Rates, pub more_error: String, more_coming: Option<Receiver<Result<Rates, String>>>, more_tried: u64 }

impl Keeper {
    pub fn new() -> Keeper { Keeper { rates: Rates::load(), error: String::new(), coming: None, tried: 0, other: vec![],
        more: settings::open("prices.json", |t| serde_json::from_slice(t).ok()).unwrap_or_default(), more_error: String::new(), more_coming: None, more_tried: 0 } }
    pub fn busy(&self) -> bool { self.coming.is_some() }
    pub fn more_busy(&self) -> bool { self.more_coming.is_some() }

    /// Everything with a price in this league.
    pub fn all(&self) -> Rates {
        let mut r = self.rates.clone();
        if self.more.league == r.league { r.prices.extend(self.more.prices.iter().cloned()); }
        r
    }

    /// Like `freshen`, for the rest of what stacks, in the league that has currency prices by now.
    pub fn freshen_more(&mut self, wake: impl Fn() + Send + 'static) {
        if let Some(r) = self.more_coming.as_ref().and_then(|c| c.try_recv().ok()) {
            self.more_coming = None;
            match r {
                Ok(r) => { self.more_error.clear(); self.more_tried = 0; settings::write("prices.json", &serde_json::to_vec(&r).unwrap_or_default()).ok(); self.more = r; }
                Err(e) => self.more_error = e,
            }
        }
        let league = self.rates.league.clone();
        let fresh = self.more.league == league && clock().abs_diff(self.more.at) < HOUR;
        if league.is_empty() || self.more_coming.is_some() || self.coming.is_some() || fresh || clock().saturating_sub(self.more_tried) < 300 { return; }
        self.more_tried = clock();
        let (tx, rx) = channel();
        self.more_coming = Some(rx);
        std::thread::spawn(move || { tx.send(fetch_more(league)).ok(); wake(); });
    }

    fn swap(&mut self, new: Rates) {
        let old = std::mem::replace(&mut self.rates, new);
        if !old.prices.is_empty() && old.league != self.rates.league { self.other.push(old); }
        self.other.retain(|r| r.league != self.rates.league);
    }

    /// Call when the prices are about to be looked at. After a failure it waits five minutes.
    pub fn freshen(&mut self, profile: &str, wake: impl Fn() + Send + 'static) {
        if let Some(r) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            self.coming = None;
            match r {
                Ok(r) => { self.error.clear(); settings::write("rates.json", &serde_json::to_vec(&r).unwrap_or_default()).ok(); self.tried = 0; self.swap(r); }
                Err(e) => self.error = e,
            }
        }
        if !self.rates.suits(profile) && let Some(i) = self.other.iter().position(|r| r.suits(profile)) { let r = self.other.remove(i); self.swap(r); }
        if self.coming.is_some() || !self.rates.stale(profile) || clock().saturating_sub(self.tried) < 300 { return; }
        self.tried = clock();
        let (tx, rx) = channel();
        self.coming = Some(rx);
        let profile = profile.to_string();
        std::thread::spawn(move || { tx.send(fetch(&profile)).ok(); wake(); });
    }
}

/// Asks poe2scout.com, one page at a time.
fn getter() -> impl Fn(&str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("poe2-build-helper (github.com/Slop-Jamz/poe2-build-helper)").build().into();
    move |url| agent.get(url).call().and_then(|mut r| r.body_mut().with_config().limit(8 << 20).read_to_string()).map_err(|e| format!("Couldn't get prices from poe2scout.com: {e}"))
}

fn of(league: &str, category: &str) -> String { format!("{API}/{}/Currencies/ByCategory?category={category}&perPage=250&referenceCurrency=exalted", league.replace(' ', "%20")) }

fn fetch(profile: &str) -> Result<Rates, String> {
    let get = getter();
    let league = league(&get(API)?, profile).ok_or("poe2scout.com has no prices for this league.")?;
    let prices = prices(&get(&of(&league, "currency"))?);
    if prices.len() < 2 { return Err("poe2scout.com sent no prices.".into()); }
    Ok(Rates { league, prices, profile: profile.into(), at: clock() })
}

/// All of the other kinds or none, so a total can't drop because one was missing.
fn fetch_more(league: String) -> Result<Rates, String> {
    let get = getter();
    let kinds = kinds(&get(&format!("{API}/{}/Items/Categories", league.replace(' ', "%20")))?);
    if kinds.is_empty() { return Err("poe2scout.com sent no list of what it has prices for.".into()); }
    let mut all = vec![];
    for k in kinds {
        // About three a second, well under what the site allows
        std::thread::sleep(Duration::from_millis(300));
        all.extend(prices(&get(&of(&league, &k))?).into_iter().filter(|p| p.id != "exalted"));
    }
    Ok(Rates { league, prices: all, profile: String::new(), at: clock() })
}

/// The kinds of stackable items besides plain currency.
pub fn kinds(json: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v["CurrencyCategories"].as_array().into_iter().flatten().filter_map(|c| c["ApiId"].as_str())
        .filter(|k| *k != "currency" && !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).take(40).map(String::from).collect()
}

fn plain(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase() }
/// The league as a character's link has it.
fn slug(profile: &str) -> String { profile.split_once("/character/").and_then(|p| p.0.rsplit('/').next()).map(plain).unwrap_or_default() }

/// The league in the character's link, or the current softcore one.
pub fn league(json: &str, profile: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let all: Vec<(&str, bool)> = v.as_array()?.iter().filter_map(|l| Some((l["Value"].as_str()?, l["IsCurrent"] == true))).collect();
    let wanted = slug(profile);
    all.iter().find(|l| plain(l.0) == wanted).or_else(|| all.iter().find(|l| l.1 && !l.0.starts_with("HC ")))
        .map(|l| l.0.to_string()).filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || " '-".contains(c)))
}

pub fn prices(json: &str) -> Vec<Price> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let mut all: Vec<Price> = v["Items"].as_array().into_iter().flatten().filter_map(|i| {
        Some(Price { id: i["ApiId"].as_str()?.into(), name: i["Text"].as_str()?.into(), ex: i["CurrentPrice"].as_f64().filter(|p| *p > 0.0)? })
    }).collect();
    if !all.is_empty() && !all.iter().any(|p| p.id == "exalted") { all.push(Price { id: "exalted".into(), name: "Exalted Orb".into(), ex: 1.0 }); }
    all.sort_by(|a, b| b.ex.total_cmp(&a.ex));
    all
}
