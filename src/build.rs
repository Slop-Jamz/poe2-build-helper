//! Reads a build: a Path of Building code (or its XML), or the game's own .build file.
use crate::data::{gem, tree};
use base64::Engine;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

/// Nobody's build is bigger than this unpacked.
const MAX_XML: u64 = 32 << 20;

#[derive(Clone, Debug, Default)]
pub struct Build {
    pub name: String,
    pub level: u32,
    pub class: String,
    pub ascendancy: String,
    pub trees: Vec<PassiveSet>,
    pub skills: Vec<SkillSet>,
    pub gear: Vec<GearSet>,
    /// Which of each the author left selected.
    pub active: (usize, usize, usize),
    /// Totals Path of Building had worked out when it made the code, such as Life. Often empty.
    pub stats: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Default)]
pub struct PassiveSet {
    pub title: String,
    /// The passive, and the weapon set it belongs to (0 is both).
    pub nodes: BTreeMap<u32, u8>,
    /// Passives this program doesn't know, usually from another game version.
    pub unknown: usize,
    /// The item in each jewel socket, by passive.
    jewels: Vec<(u32, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct SkillSet { pub title: String, pub skills: Vec<Skill> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skill { pub name: String, pub level: u32, pub quality: u32, pub supports: Vec<String> }

#[derive(Clone, Debug, Default)]
pub struct GearSet { pub title: String, pub slots: BTreeMap<String, Item> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub name: String,
    pub base: String,
    pub unique: bool,
    pub mods: Vec<String>,
    /// What isn't an ordinary mod, for each of `mods`: "rune", "implicit" and so on. Empty for the rest.
    pub kinds: Vec<&'static str>,
    /// Everything else that decides what can be done to it: rarity, item level, quality, sockets, open affixes.
    pub facts: Vec<String>,
}

impl Item {
    /// Path of Building lists every rune's "Bonded" effects, even for characters they do nothing for.
    fn drop_bonded(&mut self) {
        if self.mods.iter().any(|m| m.to_lowercase().contains("benefits of their bonded modifiers")) { return; }
        let keep: Vec<bool> = self.mods.iter().map(|m| !m.starts_with("Bonded:")).collect();
        let (mut a, mut b) = (keep.iter(), keep.iter());
        self.mods.retain(|_| *a.next().unwrap_or(&true));
        self.kinds.retain(|_| *b.next().unwrap_or(&true));
    }

    pub fn title(&self) -> String {
        if self.base.is_empty() || self.name == self.base { self.name.clone() } else { format!("{}, {}", self.name, self.base) }
    }
}

/// Reads whatever was pasted. The error says what to do about it.
pub fn parse(text: &str) -> Result<Build, String> {
    let text = text.trim().trim_start_matches('\u{feff}');
    if text.is_empty() { return Err("There is nothing to read.".into()); }
    if text.starts_with('{') { return parse_game_file(text); }
    if text.starts_with('<') { return parse_xml(text); }
    parse_xml(&decode(text)?)
}

impl Build {
    /// "Deadeye", or "Ranger" before there is an ascendancy.
    pub fn kind(&self) -> &str { if self.ascendancy.is_empty() { &self.class } else { &self.ascendancy } }
}

/// Whether this could be a build at all, so ordinary clipboard text is ignored.
pub fn looks_like_build(text: &str) -> bool {
    let t = text.trim();
    t.starts_with("<PathOfBuilding") || t.starts_with("<?xml") && t.contains("<PathOfBuilding")
        || t.starts_with('{') && t.contains("\"passives\"")
        || t.len() > 100 && t.starts_with('e') && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_+/=\r\n".contains(&b))
}

fn decode(code: &str) -> Result<String, String> {
    const BAD: &str = "That isn't a Path of Building code. Copy the whole code and try again.";
    let code: String = code.chars().filter(|c| !c.is_whitespace() && *c != '=')
        .map(|c| match c { '+' => '-', '/' => '_', c => c }).collect();
    let packed = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(code).map_err(|_| BAD)?;
    let mut xml = Vec::new();
    flate2::read::ZlibDecoder::new(&packed[..]).take(MAX_XML + 1).read_to_end(&mut xml).map_err(|_| BAD)?;
    if xml.len() as u64 > MAX_XML { return Err("That build code is too big to be a real build.".into()); }
    Ok(String::from_utf8_lossy(&xml).into_owned())
}

type Xml<'a> = roxmltree::Node<'a, 'a>;
fn children<'a>(n: Xml<'a>, tag: &'static str) -> impl Iterator<Item = Xml<'a>> { n.children().filter(move |c| c.has_tag_name(tag)) }
fn num<T: std::str::FromStr + Default>(n: Xml, attr: &str) -> T { n.attribute(attr).and_then(|v| v.parse().ok()).unwrap_or_default() }
fn ids(list: Option<&str>) -> impl Iterator<Item = u32> + '_ { list.unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()) }

fn parse_xml(xml: &str) -> Result<Build, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| "That build code is damaged. Copy it again.")?;
    let root = doc.root_element();
    if root.has_tag_name("PathOfBuilding") {
        return Err("That build is for the first Path of Exile. Use one for Path of Exile 2.".into());
    }
    if !root.tag_name().name().starts_with("PathOfBuilding") { return Err("That isn't a Path of Building build.".into()); }
    let mut b = Build::default();
    if let Some(n) = children(root, "Build").next() {
        b.level = num(n, "level");
        b.class = n.attribute("className").unwrap_or("").into();
        b.ascendancy = tree().ascendancy(n.attribute("ascendClassName").unwrap_or(""));
        b.stats = children(n, "PlayerStat").filter_map(|s| Some((s.attribute("stat")?.to_string(), s.attribute("value")?.parse().ok().filter(|v: &f64| v.is_finite())?))).collect();
    }

    if let Some(t) = children(root, "Tree").next() {
        for spec in children(t, "Spec") {
            let mut set = PassiveSet { title: title(spec, b.trees.len()), ..Default::default() };
            for id in ids(spec.attribute("nodes")) { add_node(&mut set, id, 0); }
            for (tag, which) in [("WeaponSet1", 1), ("WeaponSet2", 2)] {
                for w in children(spec, tag) { for id in ids(w.attribute("nodes")) { add_node(&mut set, id, which); } }
            }
            if b.ascendancy.is_empty() { b.ascendancy = tree().ascendancy(spec.attribute("ascendancyInternalId").unwrap_or("")); }
            for s in children(spec, "Sockets").flat_map(|s| children(s, "Socket")) {
                if let Some(id) = s.attribute("itemId").filter(|i| *i != "0") { set.jewels.push((num(s, "nodeId"), id.to_string())); }
            }
            b.trees.push(set);
        }
        b.active.0 = num::<usize>(t, "activeSpec").saturating_sub(1).min(b.trees.len().saturating_sub(1));
    }

    if let Some(s) = children(root, "Skills").next() {
        let active = s.attribute("activeSkillSet");
        for set in children(s, "SkillSet") {
            if set.attribute("id") == active { b.active.1 = b.skills.len(); }
            b.skills.push(SkillSet { title: title(set, b.skills.len()), skills: children(set, "Skill").flat_map(skills).collect() });
        }
        if b.skills.is_empty() { b.skills.push(SkillSet { title: "Default".into(), skills: children(s, "Skill").flat_map(skills).collect() }); }
    }

    if let Some(i) = children(root, "Items").next() {
        let items: BTreeMap<&str, Item> = children(i, "Item").filter_map(|n| {
            let text: String = n.children().filter_map(|c| c.is_text().then(|| c.text().unwrap_or(""))).collect();
            Some((n.attribute("id")?, parse_item(&text)?))
        }).collect();
        let slots = |n: Xml| children(n, "Slot").filter_map(|s| {
            Some((s.attribute("name")?.to_string(), items.get(s.attribute("itemId")?)?.clone()))
        }).collect::<BTreeMap<_, _>>();
        let active = i.attribute("activeItemSet");
        for set in children(i, "ItemSet") {
            if set.attribute("id") == active { b.active.2 = b.gear.len(); }
            b.gear.push(GearSet { title: title(set, b.gear.len()), slots: slots(set) });
        }
        if b.gear.is_empty() { b.gear.push(GearSet { title: "Default".into(), slots: slots(i) }); }
        // Jewels belong to the passive tree, so they aren't among the slots
        let jewels: Vec<Item> = b.trees.get(b.active.0).into_iter().flat_map(|t| &t.jewels).filter_map(|(_, id)| items.get(id.as_str()).cloned()).collect();
        if let Some(g) = b.gear.get_mut(b.active.2) { for (n, j) in jewels.into_iter().enumerate() { g.slots.insert(format!("Jewel {}", n + 1), j); } }
    }
    // The Shaman's passive is what makes these work. Some items do it for the idols in them.
    if !b.trees.get(b.active.0).is_some_and(|t| t.nodes.keys().any(|n| tree().nodes[n].stats.iter().any(|s| s.contains("benefits of Bonded modifiers")))) {
        for i in b.gear.iter_mut().flat_map(|g| g.slots.values_mut()) { i.drop_bonded(); }
    }
    if b.trees.iter().all(|t| t.nodes.is_empty()) && b.skills.iter().all(|s| s.skills.is_empty()) {
        return Err("That build is empty.".into());
    }
    Ok(b)
}

fn title(n: Xml, index: usize) -> String {
    match n.attribute("title").map(strip_colours) {
        Some(t) if !t.trim().is_empty() => t.trim().to_string(),
        _ if index == 0 => "Default".into(),
        _ => format!("Set {}", index + 1),
    }
}

/// Path of Building colours text with ^7 and ^xE05030.
fn strip_colours(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('^') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let skip = if after.starts_with(['x', 'X']) && after.len() >= 7 && after.is_char_boundary(7) && after[1..7].bytes().all(|c| c.is_ascii_hexdigit()) { 7 }
            else if after.starts_with(|c: char| c.is_ascii_digit()) { 1 } else { out.push('^'); 0 };
        rest = &after[skip..];
    }
    out + rest
}

fn add_node(set: &mut PassiveSet, id: u32, weapon_set: u8) {
    if tree().nodes.contains_key(&id) { set.nodes.insert(id, weapon_set); } else { set.unknown += 1; }
}

/// One socket group can hold several active skills; its supports count for each.
fn skills(group: Xml) -> Vec<Skill> {
    if group.attribute("enabled") == Some("false") { return vec![]; }
    let mut active = Vec::new();
    let mut supports = Vec::new();
    for g in children(group, "Gem").filter(|g| g.attribute("enabled") != Some("false")) {
        let known = g.attribute("gemId").and_then(gem);
        let name = known.map(|k| k.name.clone()).or(g.attribute("nameSpec").map(String::from)).unwrap_or_default();
        if name.is_empty() { continue; }
        let support = known.map_or_else(|| g.attribute("skillId").is_some_and(|s| s.starts_with("Support")), |k| k.support);
        if support { supports.push(name) } else { active.push(Skill { name, level: num(g, "level"), quality: num(g, "quality"), supports: vec![] }) }
    }
    for s in &mut active { s.supports = supports.clone(); }
    active
}

/// Item text as Path of Building writes it.
fn parse_item(text: &str) -> Option<Item> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
    let rarity = lines.next()?.strip_prefix("Rarity:")?.trim().to_uppercase();
    let mut item = Item { name: strip_colours(lines.next()?), unique: rarity == "UNIQUE" || rarity == "RELIC", ..Default::default() };
    if matches!(rarity.as_str(), "RARE" | "UNIQUE" | "RELIC") { item.base = lines.next().unwrap_or("").to_string(); }
    let rest: Vec<&str> = lines.collect();
    // Mods come after the "Implicits:" line; everything before it describes the item.
    let from = rest.iter().position(|l| l.starts_with("Implicits:")).map_or(0, |i| i + 1);
    let marked = from > 0;
    let implicits: usize = if marked { rest[from - 1]["Implicits:".len()..].trim().parse().unwrap_or(0) } else { 0 };
    for (n, l) in rest[from..].iter().enumerate() {
        if !marked && is_property(l) { continue; }
        if let Some(m) = item_mod(l) { item.mods.push(m); item.kinds.push(kind(l, n < implicits)); }
    }
    item.facts = facts(&rarity, &rest, from);
    Some(item)
}

fn tags(l: &str) -> impl Iterator<Item = &str> { l.split('{').skip(1).filter_map(|t| t.split_once('}')).map(|t| t.0) }

fn kind(l: &str, implicit: bool) -> &'static str {
    for k in ["rune", "enchant", "fractured", "desecrated", "crafted"] { if tags(l).any(|t| t == k) { return k; } }
    if implicit { "implicit" } else { "" }
}

fn facts(rarity: &str, rest: &[&str], from: usize) -> Vec<String> {
    let mut o = vec![rarity.to_lowercase()];
    let value = |k: &str| rest.iter().find_map(|l| l.strip_prefix(k)).map(str::trim).filter(|v| !v.is_empty() && *v != "0");
    for (k, name) in [("Item Level:", "item level"), ("Quality:", "quality"), ("Evasion:", "evasion"), ("Armour:", "armour"), ("Energy Shield:", "energy shield")] {
        if let Some(v) = value(k) { o.push(format!("{name} {v}")); }
    }
    if let Some(q) = value("CatalystQuality:") { o.push(format!("{} catalyst {q}%, which the listed mods don't include", value("Catalyst:").unwrap_or("unknown"))); }
    if let Some(s) = value("Sockets:") {
        let runes: Vec<&str> = rest.iter().filter_map(|l| l.strip_prefix("Rune:")).map(str::trim).filter(|r| *r != "None").collect();
        let n = s.split_whitespace().filter(|s| *s == "S").count();
        // Without names, the mods marked as coming from runes still say what is in there
        let filled = rest[from..].iter().any(|l| tags(l).any(|t| t == "rune"));
        let word = if n == 1 { "socket" } else { "sockets" };
        if n > 0 {
            o.push(match runes.len() {
                0 if filled => format!("{n} rune {word}, filled, rune names not given"),
                0 => format!("{n} rune {word}, empty"),
                r if r < n => format!("{n} rune {word}, holding {}, {} empty", runes.join(" and "), n - r),
                _ => format!("{n} rune {word}, holding {}", runes.join(" and ")),
            });
        }
    }
    for (l, name) in [("Corrupted", "corrupted"), ("Mirrored", "mirrored"), ("Sanctified", "sanctified")] { if rest.contains(&l) { o.push(format!("{name}, so it can't be crafted on")); } }
    if rarity == "RARE" {
        // Path of Building lists the affixes themselves only for some items, and marks the lines it couldn't place
        let count = |k: &str| rest[..from].iter().filter_map(|l| l.strip_prefix(k)).filter(|v| !v.trim().ends_with("None")).count();
        let (p, s) = (count("Prefix:"), count("Suffix:"));
        let unsure = p + s == 0 || rest[from..].iter().any(|l| tags(l).any(|t| t == "custom"));
        o.push(if p >= 3 && s >= 3 { "all 3 prefixes and 3 suffixes used, no open slot".into() }
            else if unsure { "open affix slots NOT KNOWN".into() }
            else { format!("{p} prefixes and {s} suffixes used") });
    }
    o
}

fn is_property(l: &str) -> bool {
    l.starts_with("--") || l.split_once(": ").is_some_and(|(k, _)| !k.contains('%') && !k.starts_with(['+', '-']) && k.len() < 30)
}

/// "{crafted}{range:0.5}+(10-20) to Strength" gives "+15 to Strength".
fn item_mod(line: &str) -> Option<String> {
    let mut rest = line;
    let mut range = 0.5;
    while let Some(tag) = rest.strip_prefix('{') {
        let (tag, after) = tag.split_once('}')?;
        if let Some(r) = tag.strip_prefix("range:") { range = r.parse().unwrap_or(0.5); }
        rest = after;
    }
    let text = strip_colours(rest);
    if text.is_empty() || matches!(text.as_str(), "Corrupted" | "Mirrored" | "Sanctified") || text.starts_with("--") { return None; }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(')').map(|c| c + open) else { break };
        let inside = &rest[open + 1..close];
        // The first dash that isn't a minus sign
        // "+7(5-8)" already says what was rolled
        if inside.contains('-') && inside.chars().all(|c| c.is_ascii_digit() || "-.".contains(c)) && out.ends_with(|c: char| c.is_ascii_digit()) { rest = &rest[close + 1..]; continue; }
        let split = inside.char_indices().skip(1).find(|(_, c)| *c == '-').map(|(i, _)| i);
        match split.and_then(|i| Some((inside[..i].parse::<f64>().ok()?, inside[i + 1..].parse::<f64>().ok()?))) {
            Some((lo, hi)) => {
                let v = lo + (hi - lo) * range;
                if inside.contains('.') { out.push_str(&format!("{v:.2}")) } else { out.push_str(&format!("{}", v.round())) }
            }
            None => out.push_str(&rest[open..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    Some(out)
}

// ---- The game's own Build Planner files ----

fn game_slot(id: &str, x: u64) -> String {
    match (id, x) {
        ("Weapon1", _) => "Weapon 1".into(), ("Offhand1", _) => "Weapon 2".into(),
        ("Weapon2", _) => "Weapon 1 Swap".into(), ("Offhand2", _) => "Weapon 2 Swap".into(),
        ("Helm1", _) => "Helmet".into(), ("BodyArmour1", _) => "Body Armour".into(),
        ("Amulet1", _) => "Amulet".into(), ("Gloves1", _) => "Gloves".into(),
        ("Boots1", _) => "Boots".into(), ("Belt1", _) => "Belt".into(),
        ("Ring1", _) => "Ring 1".into(), ("Ring2", _) => "Ring 2".into(), ("Ring3", _) => "Ring 3".into(),
        ("Flask1", 0 | 1) => format!("Flask {}", x + 1),
        ("Flask1", _) => format!("Charm {}", x - 1),
        ("Charm1", _) => format!("Charm {}", x + 1),
        _ => id.into(),
    }
}

/// The game's text markup: <red>{text}, possibly nested.
fn strip_markup(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c { '<' => in_tag = true, '>' if in_tag => in_tag = false, '{' | '}' => {}, c if !in_tag => out.push(c), _ => {} }
    }
    out
}

fn parse_game_file(text: &str) -> Result<Build, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| "That build file is damaged. Export it again.")?;
    // Entries are either a plain id or an object with an id
    let id = |e: &serde_json::Value| e.as_str().or(e["id"].as_str()).unwrap_or("").to_string();
    let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
    let mut b = Build {
        name: v["name"].as_str().unwrap_or("").into(),
        ascendancy: tree().ascendancy(v["ascendancy"].as_str().unwrap_or("")),
        ..Default::default()
    };
    let mut set = PassiveSet { title: "Default".into(), ..Default::default() };
    for p in list("passives") {
        match tree().by_string_id.get(&id(&p)) {
            Some(&n) => { set.nodes.insert(n, p["weapon_set"].as_u64().unwrap_or(0).min(2) as u8); }
            None => set.unknown += 1,
        }
    }
    b.trees.push(set);
    let name = |i: String| gem(&i).map_or(i, |g| g.name.clone());
    b.skills.push(SkillSet { title: "Default".into(), skills: list("skills").iter().map(|s| Skill {
        name: name(id(s)),
        supports: s["support_skills"].as_array().into_iter().flatten().map(|x| name(id(x))).collect::<BTreeSet<_>>().into_iter().collect(),
        ..Default::default()
    }).filter(|s| !s.name.is_empty()).collect() });
    let mut gear = GearSet { title: "Default".into(), ..Default::default() };
    for s in list("inventory_slots") {
        let text = strip_markup(s["additional_text"].as_str().unwrap_or(""));
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from);
        let unique = s["unique_name"].as_str().filter(|u| !u.is_empty()).map(String::from);
        let is_unique = unique.is_some();
        let Some(name) = unique.or_else(|| lines.next()) else { continue };
        let slot = game_slot(s["inventory_id"].as_str().unwrap_or("Other"), s["slot_x"].as_u64().unwrap_or(0));
        // A guide can list several stages for one slot; the last is the final one
        gear.slots.insert(slot, Item { base: String::new(), name, unique: is_unique, mods: lines.collect(), ..Default::default() });
    }
    b.gear.push(gear);
    if b.trees[0].nodes.is_empty() && b.skills[0].skills.is_empty() { return Err("That build file has no passives or skills in it.".into()); }
    Ok(b)
}

/// Links that give back a plain Path of Building code, as Path of Building itself reads them.
pub fn code_url(link: &str) -> Option<String> {
    let l = link.trim().trim_start_matches("https://").trim_start_matches("www.");
    let (site, make): (&str, fn(&str) -> String) = [
        ("maxroll.gg/poe2/pob/", (|i| format!("https://maxroll.gg/poe2/api/pob/{i}")) as fn(&str) -> String),
        ("pobb.in/", |i| format!("https://pobb.in/pob/{i}")),
        ("pob.codes/b/", |i| format!("https://api.pob.codes/{i}/raw")),
        ("poe2db.tw/pob/", |i| format!("https://poe2db.tw/pob/{i}/raw")),
    ].into_iter().find(|(s, _)| l.starts_with(s))?;
    let id = l[site.len()..].split(['?', '#', '/']).next()?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')).then(|| make(id))
}
