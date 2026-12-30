//! What to do next to get from the character to the build.
use crate::build::{Build, GearSet, Item, PassiveSet, Skill, SkillSet};
use crate::data::{Kind, tree};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

/// A run of passives that ends at something worth having.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// In the order to take them; the last is the goal.
    pub path: Vec<u32>,
    /// 0 is both weapon sets.
    pub weapon_set: u8,
    /// Some of the path isn't in the build: the character got here another way.
    pub detour: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Passives {
    pub next: Vec<Step>,
    pub ascendancy: Vec<Step>,
    /// Taken, but not part of the build.
    pub extra: Vec<u32>,
    pub done: usize,
    pub total: usize,
}

pub fn passives(me: &PassiveSet, goal: &PassiveSet) -> Passives {
    let t = tree();
    let real = |id: &u32| t.nodes[id].kind != Kind::Start && !t.nodes[id].special;
    let mut out = Passives::default();
    out.total = goal.nodes.keys().filter(|n| real(n)).count();
    out.done = goal.nodes.keys().filter(|n| real(n) && me.nodes.contains_key(n)).count();
    out.extra = me.nodes.keys().filter(|n| real(n) && !goal.nodes.contains_key(n)).copied().collect();
    out.extra.sort_by_key(|n| (rank(*n), t.nodes[n].name.clone()));

    let mut have: BTreeSet<u32> = me.nodes.keys().copied().collect();
    // Starting points cost nothing
    let ascendancies: BTreeSet<&str> = goal.nodes.keys().map(|n| t.nodes[n].ascendancy.as_str()).filter(|a| !a.is_empty()).collect();
    have.extend(t.nodes.iter().filter(|(_, n)| n.kind == Kind::Start && ascendancies.contains(n.ascendancy.as_str())).map(|(id, _)| *id));
    have.extend(goal.nodes.keys().filter(|n| t.nodes[n].kind == Kind::Start));
    let mut missing: BTreeSet<u32> = goal.nodes.keys().filter(|n| real(n) && !have.contains(n)).copied().collect();
    let mut steps = Vec::new();
    while !missing.is_empty() {
        // Stay on the build's own route if possible, and cross other passives only when it can't be reached
        let found = reach(&have, &missing, |n| goal.nodes.contains_key(&n)).map(|p| (p, false))
            .or_else(|| reach(&have, &missing, |n| real(&n)).map(|p| (p, true)));
        let Some((path, detour)) = found else { break };
        for n in &path { missing.remove(n); have.insert(*n); }
        let goal_node = *path.last().expect("a path has an end");
        steps.push(Step { weapon_set: goal.nodes.get(&goal_node).copied().unwrap_or(0), path, detour });
    }
    // Whatever can't be reached on foot is still worth naming (passives granted by items, say)
    steps.extend(missing.into_iter().map(|n| Step { path: vec![n], weapon_set: goal.nodes[&n], detour: true }));
    let last = |s: &Step| !t.nodes[s.path.last().expect("a path has an end")].ascendancy.is_empty();
    (out.ascendancy, out.next) = steps.into_iter().partition(last);
    out
}

fn rank(n: u32) -> u8 {
    match tree().nodes[&n].kind { Kind::Keystone => 0, Kind::Notable => 1, Kind::Socket => 2, _ => 3 }
}

/// The shortest way to the nearest missing notable, keystone or socket; failing that, to any missing passive.
fn reach(have: &BTreeSet<u32>, missing: &BTreeSet<u32>, allowed: impl Fn(u32) -> bool) -> Option<Vec<u32>> {
    let t = tree();
    let mut from: HashMap<u32, u32> = HashMap::new();
    let mut queue: VecDeque<u32> = have.iter().copied().collect();
    let mut fallback = None;
    while let Some(at) = queue.pop_front() {
        if missing.contains(&at) {
            if rank(at) < 3 { return Some(walk(&from, at)); }
            // Leftover small passives: go to the far end, so a whole branch is one step
            fallback = Some(at);
        }
        for &to in t.links.get(&at).into_iter().flatten() {
            // An ascendancy and the main tree aren't connected
            if have.contains(&to) || from.contains_key(&to) || !allowed(to) || t.nodes[&to].ascendancy != t.nodes[&at].ascendancy { continue; }
            from.insert(to, at);
            queue.push_back(to);
        }
    }
    fallback.map(|n| walk(&from, n))
}

fn walk(from: &HashMap<u32, u32>, end: u32) -> Vec<u32> {
    let mut path = vec![end];
    let mut at = end;
    while let Some(&p) = from.get(&at) {
        if !from.contains_key(&p) { break; }
        path.push(p);
        at = p;
    }
    path.reverse();
    path
}

#[derive(Clone, Debug, PartialEq)]
pub enum GemTip {
    /// The build uses this skill and the character doesn't.
    Skill(Skill),
    Supports { skill: String, add: Vec<String>, remove: Vec<String> },
    Level { skill: String, have: u32, want: u32 },
}

pub fn gems(me: &SkillSet, goal: &SkillSet) -> (Vec<GemTip>, Vec<String>) {
    let mut tips = Vec::new();
    let mut used = vec![false; me.skills.len()];
    for want in &goal.skills {
        // The same skill can be set up twice: pair the closest ones
        let best = me.skills.iter().enumerate().filter(|(i, s)| !used[*i] && s.name == want.name)
            .max_by_key(|(_, s)| s.supports.iter().filter(|x| want.supports.contains(x)).count()).map(|(i, _)| i);
        let Some(i) = best else { tips.push(GemTip::Skill(want.clone())); continue };
        used[i] = true;
        let have = &me.skills[i];
        let add: Vec<_> = want.supports.iter().filter(|s| !have.supports.contains(s)).cloned().collect();
        let remove: Vec<_> = have.supports.iter().filter(|s| !want.supports.contains(s)).cloned().collect();
        if !add.is_empty() { tips.push(GemTip::Supports { skill: want.name.clone(), add, remove }); }
        if have.level > 0 && want.level > have.level { tips.push(GemTip::Level { skill: want.name.clone(), have: have.level, want: want.level }); }
    }
    // Missing skills first, then supports, then levels
    tips.sort_by_key(|t| match t { GemTip::Skill(_) => 0, GemTip::Supports { .. } => 1, GemTip::Level { .. } => 2 });
    let extra = me.skills.iter().zip(&used).filter(|(s, u)| !**u && !goal.skills.iter().any(|g| g.name == s.name)).map(|(s, _)| s.name.clone()).collect();
    (tips, extra)
}

#[derive(Clone, Debug, PartialEq)]
pub struct GearTip {
    pub slot: String,
    pub have: Option<Item>,
    pub want: Item,
    /// Lines the build's item has and yours lacks, or has less of (with yours).
    pub lacking: Vec<(String, Option<String>)>,
    /// Same unique already worn.
    pub same: bool,
}

pub fn gear(me: &GearSet, goal: &GearSet) -> Vec<GearTip> {
    const ORDER: [&str; 11] = ["Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Belt", "Amulet", "Ring 1", "Ring 2", "Ring 3"];
    // Rings can be worn either way round, so match the closer pair
    let mut mine: BTreeMap<String, Item> = me.slots.clone();
    if let (Some(a), Some(b), Some(x), Some(y)) = (mine.get("Ring 1"), mine.get("Ring 2"), goal.slots.get("Ring 1"), goal.slots.get("Ring 2")) {
        if alike(a, y) + alike(b, x) > alike(a, x) + alike(b, y) {
            let (a, b) = (a.clone(), b.clone());
            mine.insert("Ring 1".into(), b);
            mine.insert("Ring 2".into(), a);
        }
    }
    let mut tips: Vec<GearTip> = goal.slots.iter().map(|(slot, want)| {
        let have = mine.get(slot).cloned();
        let same = want.unique && have.as_ref().is_some_and(|h| h.unique && h.name == want.name);
        let lacking = want.mods.iter().filter_map(|m| {
            let yours = have.as_ref().and_then(|h| h.mods.iter().find(|x| shape(x) == shape(m)));
            match yours { Some(y) if amount(y) >= amount(m) => None, y => Some((m.clone(), y.cloned())) }
        }).collect();
        GearTip { slot: slot.clone(), have, want: want.clone(), lacking, same }
    }).collect();
    tips.sort_by_key(|t| (ORDER.iter().position(|o| *o == t.slot).unwrap_or(ORDER.len()), t.slot.clone()));
    tips
}

fn alike(a: &Item, b: &Item) -> usize {
    if a.unique && b.unique && a.name == b.name { return 100; }
    b.mods.iter().filter(|m| a.mods.iter().any(|x| shape(x) == shape(m))).count()
}

/// A mod with its numbers taken out: "+# to maximum Life".
fn shape(m: &str) -> String {
    let mut out = String::new();
    for c in m.to_lowercase().chars() {
        if c.is_ascii_digit() { if !out.ends_with('#') { out.push('#'); } } else if !(c == '.' && out.ends_with('#')) { out.push(c); }
    }
    out
}

fn amount(m: &str) -> f64 {
    m.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|n| n.parse::<f64>().ok()).sum()
}

/// Everything, for the chosen sets of the build.
pub struct Advice { pub passives: Passives, pub gems: Vec<GemTip>, pub extra_skills: Vec<String>, pub gear: Vec<GearTip>, pub notes: Vec<String> }

pub fn advise(me: &Build, goal: &Build, pick: (usize, usize, usize)) -> Advice {
    let (no_tree, no_skills, no_gear) = (PassiveSet::default(), SkillSet::default(), GearSet::default());
    let my = me.active;
    let goal_tree = goal.trees.get(pick.0).unwrap_or(&no_tree);
    let my_tree = me.trees.get(my.0).unwrap_or(&no_tree);
    let mut notes = Vec::new();
    if !me.ascendancy.is_empty() && !goal.ascendancy.is_empty() && me.ascendancy != goal.ascendancy {
        notes.push(format!("Your character is a {} and this build is a {}.", me.ascendancy, goal.ascendancy));
    }
    if goal_tree.unknown > 0 {
        notes.push(format!("{} passives in this build aren't in the {} tree, so it may be from another patch.", goal_tree.unknown, tree().version));
    }
    if my_tree.unknown > 0 { notes.push(format!("{} of your passives aren't in the {} tree.", my_tree.unknown, tree().version)); }
    let (gems, extra_skills) = gems(me.skills.get(my.1).unwrap_or(&no_skills), goal.skills.get(pick.1).unwrap_or(&no_skills));
    Advice { passives: passives(my_tree, goal_tree), gems, extra_skills, gear: gear(me.gear.get(my.2).unwrap_or(&no_gear), goal.gear.get(pick.2).unwrap_or(&no_gear)), notes }
}
