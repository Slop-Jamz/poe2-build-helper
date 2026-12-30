use crate::build::{self, Build};
use crate::compare::{self, GemTip};
use crate::data::{Kind, gem, tree};
use base64::Engine;
use std::collections::BTreeSet;
use std::io::Write;

fn xml(level: u32, nodes: &[u32], set1: &[u32], skills: &str, items: &str) -> String {
    let list = |n: &[u32]| n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2><Build level="{level}" className="Ranger" ascendClassName="Deadeye"/>
<Tree activeSpec="1"><Spec title="^xE05030Endgame" ascendancyInternalId="Ranger1" nodes="{}"><WeaponSet1 nodes="{}"/></Spec></Tree>
<Skills activeSkillSet="1"><SkillSet id="1">{skills}</SkillSet></Skills>
<Items activeItemSet="2">{items}</Items></PathOfBuilding2>"#, list(nodes), list(set1))
}

fn code(xml: &str) -> String {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(xml.as_bytes()).unwrap();
    base64::engine::general_purpose::URL_SAFE.encode(z.finish().unwrap())
}

const LA: &str = "Metadata/Items/Gems/SkillGemLightningArrow";
fn support() -> (String, String) {
    let raw: serde_json::Value = serde_json::from_str(include_str!("../data/gems.json")).unwrap();
    raw.as_object().unwrap().iter().find(|(_, g)| g["s"] == true).map(|(k, g)| (k.clone(), g["n"].as_str().unwrap().into())).unwrap()
}

/// The Ranger's starting point, and a connected set of passives around it.
fn ranger(n: usize) -> Vec<u32> {
    let t = tree();
    let start = *t.nodes.iter().find(|(_, x)| x.kind == Kind::Start && x.ascendancy.is_empty() && x.name.to_uppercase().contains("RANGER")).expect("ranger start").0;
    let mut out = vec![start];
    let mut i = 0;
    while out.len() < n {
        for &to in &t.links[&out[i]] {
            let x = &t.nodes[&to];
            if !out.contains(&to) && x.ascendancy.is_empty() && x.kind != Kind::Start && !x.special && out.len() < n { out.push(to); }
        }
        i += 1;
    }
    out
}

#[test]
fn reads_a_code() {
    let (sid, sname) = support();
    let skills = format!(r#"<Skill enabled="true"><Gem gemId="{LA}" level="16" quality="20" enabled="true"/><Gem gemId="{sid}" enabled="true"/></Skill><Skill enabled="false"><Gem gemId="{LA}"/></Skill>"#);
    let items = "<Item id=\"1\">\nRarity: RARE\nGale Branch\nObliterator Bow\nItem Level: 80\nLevelReq: 70\nImplicits: 1\n{range:0.5}+(20-40)% to Fire Resistance\n{crafted}{range:1}Adds (3-5) to (40-48) Lightning Damage\n-(20-10) to Strength\n<ModRange range=\"0.5\" id=\"1\"/></Item><ItemSet id=\"1\"/><ItemSet id=\"2\" title=\"Best\"><Slot name=\"Weapon 1\" itemId=\"1\"/><Slot name=\"Belt\" itemId=\"0\"/></ItemSet>";
    let nodes = ranger(10);
    let text = code(&xml(79, &[&nodes[..], &[4_000_000]].concat(), &nodes[9..], &skills, items));
    assert!(build::looks_like_build(&text));
    let b = build::parse(&text).unwrap();
    assert_eq!((b.level, b.ascendancy.as_str(), b.trees[0].title.as_str()), (79, "Deadeye", "Endgame"));
    assert_eq!((b.trees[0].nodes.len(), b.trees[0].unknown, b.trees[0].nodes[&nodes[9]]), (10, 1, 1));
    assert_eq!(b.skills[0].skills.len(), 1);
    assert_eq!((b.skills[0].skills[0].name.as_str(), b.skills[0].skills[0].supports.clone()), ("Lightning Arrow", vec![sname]));
    assert_eq!(b.active, (0, 0, 1));
    let bow = &b.gear[1].slots["Weapon 1"];
    assert_eq!(bow.title(), "Gale Branch, Obliterator Bow");
    assert_eq!(bow.mods, ["+30% to Fire Resistance", "Adds 5 to 48 Lightning Damage", "-15 to Strength"]);
    assert_eq!(b.gear[1].slots.len(), 1);
}

#[test]
fn refuses_what_is_not_a_build() {
    assert!(!build::looks_like_build("just some chat text"));
    assert!(!build::looks_like_build("e, this is a long sentence that starts with e and goes on for more than one hundred characters, as text on a clipboard can do."));
    for bad in ["", "hello", "eNqzz", "{\"a\":1}", "{", "<PathOfBuilding2/>", "<html></html>"] { assert!(build::parse(bad).is_err(), "{bad}"); }
    assert!(build::parse("<PathOfBuilding/>").unwrap_err().contains("first Path of Exile"));
}

#[test]
fn reads_the_games_own_file() {
    let n = ranger(6);
    let t = tree();
    let text = serde_json::json!({ "name": "Guide", "ascendancy": "Ranger1",
        "passives": [t.nodes[&n[1]].string_id, { "id": t.nodes[&n[2]].string_id, "weapon_set": 2 }, "gone_node"],
        "skills": [{ "id": LA.replace("/Gems/", "/Gem/"), "support_skills": [support().0, { "id": "Unknown" }] }],
        "inventory_slots": [{ "inventory_id": "Flask1", "slot_x": 3, "additional_text": "<red>{<b>{Stone Charm}}\n10% more" }]
    }).to_string();
    let b = build::parse(&text).unwrap();
    assert_eq!((b.name.as_str(), b.ascendancy.as_str(), b.trees[0].nodes.len(), b.trees[0].unknown), ("Guide", "Deadeye", 2, 1));
    assert_eq!(b.skills[0].skills[0].name, "Lightning Arrow");
    assert_eq!(b.gear[0].slots["Charm 2"].name, "Stone Charm");
}

fn only_passives(nodes: &[u32]) -> Build { build::parse(&xml(50, nodes, &[], "", "")).unwrap() }

#[test]
fn passives_come_in_an_order_you_can_take() {
    let t = tree();
    let goal = ranger(120);
    let have = &goal[..30];
    let p = compare::advise(&only_passives(have), &only_passives(&goal), (0, 0, 0)).passives;
    assert_eq!((p.done, p.total), (29, 119));
    let mut taken: BTreeSet<u32> = have.iter().copied().collect();
    for s in &p.next {
        assert!(!s.detour);
        for n in &s.path {
            assert!(t.links[n].iter().any(|l| taken.contains(l)), "{n} isn't next to anything taken");
            assert!(taken.insert(*n), "{n} listed twice");
        }
    }
    assert_eq!(taken, goal.iter().copied().collect());
    assert!(t.nodes[p.next[0].path.last().unwrap()].kind != Kind::Small);
    // The other way round everything is extra
    let back = compare::advise(&only_passives(&goal), &only_passives(have), (0, 0, 0)).passives;
    assert_eq!((back.next.len(), back.extra.len()), (0, 90));
}

#[test]
fn ascendancy_is_separate() {
    let t = tree();
    let notable = *t.nodes.iter().find(|(_, n)| n.name == "Gathering Winds").unwrap().0;
    let base = ranger(5);
    let p = compare::advise(&only_passives(&base), &only_passives(&[&base[..], &[notable]].concat()), (0, 0, 0)).passives;
    assert!(p.next.is_empty());
    assert_eq!(p.ascendancy.len(), 1);
    assert_eq!(p.ascendancy[0].path.last(), Some(&notable));
}

#[test]
fn gems_and_gear() {
    let (sid, sname) = support();
    let base = ranger(5);
    let gemx = |level: u32, sup: &str| format!(r#"<Skill enabled="true"><Gem gemId="{LA}" level="{level}"/>{sup}</Skill>"#);
    let ring = |id: u32, m: &str| format!("<Item id=\"{id}\">Rarity: RARE\nR{id}\nSapphire Ring\nImplicits: 0\n{m}</Item>");
    let set = r#"<ItemSet id="2"><Slot name="Ring 1" itemId="1"/><Slot name="Ring 2" itemId="2"/></ItemSet>"#;
    let me = build::parse(&xml(50, &base, &[], &gemx(10, ""), &(ring(1, "+50 to maximum Mana") + &ring(2, "+20 to maximum Life") + set))).unwrap();
    let goal = build::parse(&xml(90, &base, &[], &gemx(18, &format!(r#"<Gem gemId="{sid}"/>"#)), &(ring(1, "+80 to maximum Life") + &ring(2, "+40 to maximum Mana\n10% increased Attack Speed") + set))).unwrap();
    let a = compare::advise(&me, &goal, (0, 0, 0));
    assert_eq!(a.gems[0], GemTip::Supports { skill: "Lightning Arrow".into(), add: vec![sname], remove: vec![] });
    assert_eq!(a.gems[1], GemTip::Level { skill: "Lightning Arrow".into(), have: 10, want: 18 });
    // The rings are matched the other way round
    assert_eq!(a.gear[0].lacking, [("+80 to maximum Life".into(), Some("+20 to maximum Life".into()))]);
    assert_eq!(a.gear[1].lacking, [("10% increased Attack Speed".into(), None)]);
}

#[test]
fn links() {
    assert_eq!(build::code_url("https://maxroll.gg/poe2/pob/abc12").unwrap(), "https://maxroll.gg/poe2/api/pob/abc12");
    assert_eq!(build::code_url("pobb.in/Ab_-1?x=1").unwrap(), "https://pobb.in/pob/Ab_-1");
    assert!(build::code_url("https://pobb.in/").is_none() && build::code_url("https://example.com/a").is_none());
    let me = "https://poe.ninja/poe2/profile/A-1/league/character/Name";
    assert!(crate::settings::valid_profile(me));
    assert!(!crate::settings::valid_profile("https://poe.ninja.example/poe2/profile/a/character/b"));
}

#[test]
fn bundled_data_loads() {
    assert_eq!(tree().version, "1.0");
    assert!(tree().nodes.len() > 4000 && gem(LA).is_some());
}

mod chatting {
    use crate::chat::{self, Event};
    use crate::guides::{self, Part};

    fn run(stream: &str) -> (Vec<String>, Option<Result<String, String>>, bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ended = chat::follow(stream.as_bytes(), &tx, &|| {});
        drop(tx);
        let (mut seen, mut done) = (vec![], None);
        for e in rx { match e { Event::Session(s) => seen.push(format!("s:{s}")), Event::Text(t) => seen.push(t), Event::Working(w) => seen.push(format!("w:{w}")), Event::Done(d) => done = Some(d) } }
        (seen, done, ended)
    }

    #[test]
    fn follows_the_stream() {
        let (seen, done, ended) = run(concat!(
            r#"{"type":"system","subtype":"init","session_id":"abc"}"#, "\n", "not json\n",
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Let me look."}},"parent_tool_use_id":null}"#, "\n",
            r#"{"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"tool_use","name":"WebSearch"}}}"#, "\n",
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Buy it."}}}"#, "\n",
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Buy it."}"#, "\n"));
        assert_eq!(seen, ["s:abc", "Let me look.", "w:Searching the web…", "\n\nBuy it."]);
        assert_eq!(done, Some(Ok("Buy it.".into())));
        assert!(ended);
        assert!(!run("").2);
    }

    #[test]
    fn explains_failures() {
        // As Claude Code 2.1.358 writes it
        let (_, done, _) = run(r#"{"type":"result","subtype":"success","is_error":true,"result":"Authentication error · Claude Code isn't signed in"}"#);
        assert!(done.unwrap().unwrap_err().contains("sign in with your Claude account"));
    }

    #[test]
    fn the_endgame_guide_has_its_steps() {
        let g = guides::read(include_str!("../guides/endgame-trees.md"), "", None);
        assert_eq!(g.title, "Endgame trees");
        let steps = |s: &str| g.sections.iter().find(|x| x.title == s).unwrap().parts.iter().filter_map(|p| match p { Part::Step(t) => Some(t.clone()), _ => None }).collect::<Vec<_>>();
        assert_eq!((steps("Atlas").len(), steps("Breach").len(), steps("Genesis").len(), steps("Delirium").len()), (19, 16, 5, 14));
        assert_eq!(steps("Delirium")[0], "The mirrors... the mirrors!");
        assert_eq!(steps("Others").len(), 12);
    }

    #[test]
    fn plain_text_is_a_guide_too() {
        let g = guides::read("Do this\n- [ ] one\n- [x] two\nthen rest", "Mine", None);
        assert_eq!((g.title.as_str(), g.sections.len(), g.sections[0].parts.len()), ("Mine", 1, 4));
    }

    #[test]
    fn big_screenshots_shrink() {
        let jpeg = chat::shot(3840, 2160, vec![90; 3840 * 2160 * 4]).unwrap();
        let i = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((i.width(), i.height()), (1900, 1069));
        assert!(chat::shot(10, 10, vec![0; 3]).is_none());
    }

    #[test]
    fn claude_is_told_about_the_character() {
        let me = crate::build::parse(&super::xml(79, &super::ranger(40), &[], "", "<Item id=\"1\">Rarity: RARE\nGale Branch\nObliterator Bow\nImplicits: 0\n+3 to Level</Item><ItemSet id=\"2\"><Slot name=\"Weapon 1\" itemId=\"1\"/></ItemSet>")).unwrap();
        let s = crate::settings::Settings { currency: "9 div".into(), notes: "Keep Lavianga's Spirits".into(), ..Default::default() };
        let t = chat::state(Some(&me), None, &s, "Atlas: 3\n");
        for want in ["Level 79 Deadeye", "Gale Branch, Obliterator Bow [+3 to Level]", "CURRENCY: 9 div", "Lavianga", "Atlas: 3"] { assert!(t.contains(want), "{want} missing in {t}"); }
        assert!(!t.contains("Totals"), "{t}");
    }

    #[test]
    fn claude_sees_what_changed() {
        let read = |life: u32, chaos: u32| super::xml(79, &super::ranger(40), &[], "", "").replace(r#"ascendClassName="Deadeye"/>"#,
            &format!(r#"ascendClassName="Deadeye"><PlayerStat stat="Life" value="{life}"/><PlayerStat stat="ChaosResist" value="{chaos}"/><PlayerStat stat="Armour" value="0"/><PlayerStat stat="Mana" value="nan"/><PlayerStat stat="Evasion" value="16115.4"/></Build>"#));
        let now = crate::build::parse(&read(2035, 0)).unwrap();
        let s = crate::settings::Settings { before: super::code(&read(1605, 5)), before_when: "19:02".into(), ..Default::default() };
        let t = chat::state(Some(&now), None, &s, "");
        assert!(t.contains("differs): Life 2035, Evasion 16115, Chaos resistance % 0\n"), "{t}");
        assert!(t.contains("Totals before that, read 19:02: Life 1605, Evasion 16115, Chaos resistance % 5\n"), "{t}");
    }
}
