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
        let ended = chat::follow(stream.as_bytes(), &tx, &|| {}, &Default::default(), &Default::default());
        drop(tx);
        let (mut seen, mut done) = (vec![], None);
        for e in rx { match e { Event::Session(s) => seen.push(format!("s:{s}")), Event::Text(t) => seen.push(t), Event::Working(w) => seen.push(format!("w:{w}")), Event::Looked(p) => seen.push(p.line()), Event::Failed(id) => seen.push(format!("failed:{id}")), Event::Used(t, all) => seen.push(format!("used:{}/{}{}", t.read, t.wrote, all.map_or(String::new(), |a| format!(" of {}/{}", a.read, a.wrote)))), Event::Limits(l) => seen.extend(l.iter().map(|l| format!("{} {}", l.name, l.used))), Event::Done(d) => done = Some(d) } }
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
        assert_eq!(seen, ["s:abc", "Let me look.", "w:Searching the web…", "\n\nBuy it.", "used:0/0"]);
        assert_eq!(done, Some(Ok("Buy it.".into())));
        assert!(ended);
        assert!(!run("").2);
    }

    #[test]
    fn counts_what_was_used() {
        let limits = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.5,"resetsAt":9},"seven_day":{"utilization":0.25,"resetsAt":9}}}}"#;
        let result = r#"{"type":"result","subtype":"success","result":"x","usage":{"input_tokens":2,"cache_read_input_tokens":1470,"cache_creation_input_tokens":94,"output_tokens":45},"modelUsage":{"a":{"inputTokens":4,"cacheReadInputTokens":1470,"cacheCreationInputTokens":1565,"outputTokens":107}}}"#;
        assert_eq!(run(&format!("{limits}\n{result}\n")).0, ["5-hour limit 0.5", "Weekly limit 0.25", "used:1566/45 of 3039/107"]);
        // Older Claude Code says less
        assert_eq!(run("{\"type\":\"rate_limit_event\",\"rate_limit_info\":{}}\n{\"type\":\"result\",\"subtype\":\"success\",\"result\":\"x\",\"usage\":{\"input_tokens\":3,\"cache_read_input_tokens\":4,\"output_tokens\":2}}\n").0, ["used:7/2"]);
    }

    #[test]
    fn counts_searches_and_what_was_stopped() {
        use chat::{Chat, Tokens};
        let t = |read, wrote| Tokens { read, wrote };
        // The first question of a chat, which searched the web, then another in the same chat
        let mut c: Chat = serde_json::from_str(r#"{"counted":{"read":0,"wrote":0}}"#).unwrap();
        assert_eq!(c.count(t(6024, 200), Some(t(19160, 1018))), t(19160, 1018));
        assert_eq!(c.count(t(3848, 4), Some(t(23008, 1022))), t(3848, 4));
        // After one that was stopped, or in a chat from before this was kept, only the answer's own count is sure
        c.failed();
        assert_eq!(c.count(t(10, 5), Some(t(90000, 9000))), t(10, 5));
        assert_eq!(c.count(t(10, 5), Some(t(90020, 9006))), t(20, 6));
        assert_eq!(Chat::default().count(t(10, 5), None), t(10, 5));
        // An answer that was cut off: a finished part, and one that had only begun
        let far = Default::default();
        let s = concat!(
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":2,"cache_creation_input_tokens":2330,"output_tokens":24}}}}"#, "\n",
            r#"{"type":"stream_event","event":{"type":"message_delta","usage":{"input_tokens":2,"cache_creation_input_tokens":2330,"output_tokens":76}}}"#, "\n",
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":3692,"output_tokens":8}}}}"#, "\n");
        assert!(!chat::follow(s.as_bytes(), &std::sync::mpsc::channel().0, &|| {}, &Default::default(), &far));
        assert_eq!(*far.lock().unwrap(), [t(2332, 76), t(3692, 8)]);
    }

    #[test]
    fn lists_the_pages_behind_an_answer() {
        let (seen, ..) = run(concat!(
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"x"},{"type":"tool_use","id":"t1","name":"WebFetch","input":{"url":"https://example.com/a","prompt":"p"}},{"type":"tool_use","id":"t2","name":"WebSearch","input":{"query":"bow"}}]}}"#, "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","is_error":true},{"type":"tool_result","tool_use_id":"t2"}]}}"#, "\n"));
        assert_eq!(seen, ["Read: https://example.com/a", "Searched: bow", "failed:t1"]);
        assert_eq!(crate::ask::rule_in("Fixed.\n\n**RULE: Check slots first.**"), Some("Check slots first."));
        assert_eq!(crate::ask::rule_in("No rule."), None);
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
        assert_eq!((steps("Atlas").len(), steps("Breach").len(), steps("Genesis").len(), steps("Delirium").len()), (75, 16, 5, 14));
        assert_eq!(steps("Delirium")[0], "The mirrors... the mirrors!");
        assert_eq!(steps("Others").len(), 12);
    }

    #[test]
    fn an_answer_can_change_a_guide() {
        let a = "It now runs to the end.\n\n**GUIDE: Endgame trees / Abyss**\n\n## Abyss\nStart low.\n- [ ] From Below\n### Then\n- [ ] Dark Depths: pick Two\nEND GUIDE\nDone.";
        let o = guides::offers(a);
        assert_eq!((o.len(), o[0].guide.as_str(), o[0].section.as_str()), (1, "Endgame trees", "Abyss"));
        assert!(o[0].text.starts_with("Start low.\n- [ ] From Below"));
        assert!(!guides::shown(a).contains("END GUIDE"));
        assert!(guides::offers("GUIDE: Endgame trees / Abyss\n- [ ] cut off").is_empty());
        assert!(guides::offers("Just an answer about a guide.").is_empty());
    }

    #[test]
    fn a_guide_writes_back_as_it_was() {
        let g = guides::read(include_str!("../guides/endgame-trees.md"), "", None);
        let again = guides::read(&g.text(), "", None);
        assert_eq!(g.sections.len(), again.sections.len());
        for (a, b) in g.sections.iter().zip(&again.sections) { assert_eq!((&a.title, a.steps().collect::<Vec<_>>()), (&b.title, b.steps().collect::<Vec<_>>())); }
        assert_eq!(again.text(), g.text());
    }

    #[test]
    fn ticks_follow_their_steps() {
        let g = [guides::read(include_str!("../guides/endgame-trees.md"), "", None)];
        let old = ["Edict's Aftermath (essences)", "Water Adept (more Waystones and tablets)", "Evolving Throngs: pick Pack size", "Essence and strongbox nodes"];
        let mut t: std::collections::BTreeSet<String> = old.iter().map(|s| guides::key("Endgame trees", "Atlas", s)).collect();
        assert!(guides::carry(&g, &mut t));
        let has = |t: &std::collections::BTreeSet<String>, s: &str| t.contains(&guides::key("Endgame trees", "Atlas", s));
        assert!(has(&t, "Edict's Aftermath (essences)") && has(&t, "Water Adept (magic monsters and shrines in Water maps)"));
        assert!(has(&t, "Evolving Throngs: pick Swarm, the pack size option (needs a Gateway)") && has(&t, "Essence and strongbox nodes"));
        assert_eq!(t.len(), 4);
        assert!(!guides::carry(&g, &mut t), "only once");
        // One line that named three nodes becomes three
        let g = [guides::read("# G\n## S\n- [ ] Steady Development (x)\n- [ ] Sown Seeds\n- [ ] Face the Past\n", "", None)];
        let mut t = [guides::key("G", "S", "First: Steady Development, Expanding Territory, Sown Seeds")].into();
        guides::carry(&g, &mut t);
        assert_eq!(t.into_iter().collect::<Vec<_>>(), ["G / S / Sown Seeds", "G / S / Steady Development (x)"]);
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
        let s = crate::settings::Settings { currency: "9 div".into(), who: crate::settings::Character { notes: "Keep Lavianga's Spirits".into(), ..Default::default() }, ..Default::default() };
        let t = chat::state(Some(&me), None, &s, "Atlas: 3\n");
        for want in ["Level 79 Deadeye", "Gale Branch, Obliterator Bow (rare, open affix slots NOT KNOWN) [+3 to Level]", "CURRENCY: 9 div", "Lavianga", "Atlas: 3"] { assert!(t.contains(want), "{want} missing in {t}"); }
        assert!(!t.contains("Totals"), "{t}");
    }

    #[test]
    fn claude_sees_what_changed() {
        let read = |life: u32, chaos: u32| super::xml(79, &super::ranger(40), &[], "", "").replace(r#"ascendClassName="Deadeye"/>"#,
            &format!(r#"ascendClassName="Deadeye"><PlayerStat stat="Life" value="{life}"/><PlayerStat stat="ChaosResist" value="{chaos}"/><PlayerStat stat="Armour" value="0"/><PlayerStat stat="Mana" value="nan"/><PlayerStat stat="Evasion" value="16115.4"/></Build>"#));
        let now = crate::build::parse(&read(2035, 0)).unwrap();
        let s = crate::settings::Settings { who: crate::settings::Character { before: super::code(&read(1605, 5)), before_when: "19:02".into(), ..Default::default() }, ..Default::default() };
        let t = chat::state(Some(&now), None, &s, "");
        assert!(t.contains("differs): Life 2035, Evasion 16115, Chaos resistance % 0\n"), "{t}");
        assert!(t.contains("Totals before that, read 19:02: Life 1605, Evasion 16115, Chaos resistance % 5\n"), "{t}");
    }
}

/// As Path of Building writes an imported rare: two affixes on one line, and one on two.
#[test]
fn full_items_are_known_to_be_full() {
    let gear = |affixes: &str, mods: &str| {
        let b = build::parse(&xml(79, &ranger(5), &[], "", &format!("<Item id=\"1\">Rarity: RARE\nHate Shroud\nCorsair Coat\nEvasion: 1290\n{affixes}Item Level: 80\nQuality: 20\nSockets: S S\nRune: Greater Storm Rune\nRune: Greater Storm Rune\nImplicits: 1\n{{enchant}}{{rune}}+36% to Lightning Resistance\n{mods}</Item><ItemSet id=\"2\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>"))).unwrap();
        crate::chat::state(Some(&b), None, &Default::default(), "")
    };
    let six = "Prefix: {range:0.5}A\nPrefix: B\nPrefix: C\nSuffix: D\nSuffix: {crafted}E\nSuffix: F\n";
    let t = gear(six, "+115 to maximum Life\n{desecrated}+38% to Lightning Resistance");
    assert!(t.contains("Hate Shroud, Corsair Coat (rare, item level 80, quality 20, evasion 1290, 2 rune sockets, holding Greater Storm Rune and Greater Storm Rune, all 3 prefixes and 3 suffixes used, no open slot)"), "{t}");
    assert!(t.contains("+36% to Lightning Resistance (rune); +115 to maximum Life; +38% to Lightning Resistance (desecrated)"), "{t}");
    assert!(gear("Prefix: A\nPrefix: None\nPrefix: None\nSuffix: B\n", "+1 to Level").contains("1 prefixes and 1 suffixes used"));
    assert!(gear("Prefix: A\nPrefix: None\n", "{custom}+1 to Level").contains("NOT KNOWN"));
    assert!(gear("", "+1 to Level\nCorrupted").contains("corrupted, so it can't be crafted on, open affix slots NOT KNOWN"));
}

#[test]
fn currency_adds_up() {
    use crate::rates::{self, Rates};
    let leagues = r#"[{"Value":"HC New League","IsCurrent":true},{"Value":"New League","IsCurrent":true},{"Value":"Standard","IsCurrent":false}]"#;
    assert_eq!(rates::league(leagues, "").as_deref(), Some("New League"));
    assert_eq!(rates::league(leagues, "https://poe.ninja/poe2/profile/A-1/hcnewleague/character/B").as_deref(), Some("HC New League"));
    let prices = rates::prices(r#"{"Items":[{"ApiId":"chaos","Text":"Chaos Orb","CurrentPrice":20.0},{"ApiId":"divine","Text":"Divine Orb","CurrentPrice":400.0},{"ApiId":"gcp","Text":"Gemcutter's Prism","CurrentPrice":4.5},{"ApiId":"x","Text":"No price","CurrentPrice":null}]}"#);
    let r = Rates { prices, ..Default::default() };
    assert_eq!(r.headline().unwrap(), "1 Divine = 20 Chaos = 400 Exalted");
    assert_eq!(r.total("1 div, 139 chaos and 212 ex"), Some((400.0 + 2780.0 + 212.0, vec![])));
    assert_eq!(r.total("1,000 Exalted Orbs, 2 gemcutter's prisms, 3 wombgifts"), Some((1009.0, vec!["wombgifts".into()])));
    assert_eq!(r.total("nothing"), None);
    assert_eq!((r.worth(3392.0), r.worth(50.0), r.worth(3.0)), ("8.48 Divine".into(), "2.5 Chaos".into(), "3 Exalted".into()));
    assert_eq!(rates::num(1367731.2), "1,367,731");
    assert_eq!(rates::kinds(r#"{"UniqueCategories":[{"ApiId":"map"}],"CurrencyCategories":[{"ApiId":"currency"},{"ApiId":"runes"},{"ApiId":"a/../b"},{"ApiId":"ritual"}]}"#), ["runes", "ritual"]);
}

#[test]
fn new_runes_and_jewels_are_noticed() {
    let code = |rune: &str, line: &str| xml(79, &ranger(5), &[], "", &format!("<Item id=\"1\">Rarity: RARE\nHate Shroud\nCorsair Coat\nSockets: S S\nRune: {rune}\nRune: None\nImplicits: 1\n{{enchant}}{{rune}}{line}\n+7(5-8) to Strength</Item><Item id=\"3\">Rarity: RARE\nArmageddon Shine\nEmerald\nImplicits: 0\n12% increased Attack Damage</Item><ItemSet id=\"2\"><Slot name=\"Body Armour\" itemId=\"1\"/></ItemSet>"))
        .replace("</Spec>", "<Sockets><Socket nodeId=\"5\" itemId=\"3\"/><Socket nodeId=\"6\" itemId=\"0\"/></Sockets></Spec>");
    let old = code("Storm Rune", "+36% to Lightning Resistance");
    let now = build::parse(&code("Body Rune", "+75 to maximum Life")).unwrap();
    let g = &now.gear[now.active.2].slots;
    assert_eq!(g["Jewel 1"].name, "Armageddon Shine");
    assert_eq!(g["Body Armour"].mods, ["+75 to maximum Life", "+7 to Strength"]);
    let c = crate::chat::changes(&old, &now);
    assert_eq!(c, "- Body Armour, Hate Shroud, Corsair Coat: was +36% to Lightning Resistance; 2 rune sockets, holding Storm Rune, 1 empty, now +75 to maximum Life; 2 rune sockets, holding Body Rune, 1 empty\n");
    let s = crate::settings::Settings { who: crate::settings::Character { before: old, ..Default::default() }, ..Default::default() };
    assert!(crate::chat::state(Some(&now), None, &s, "").contains(&c));
}

/// The gloves Path of Building lists with effects only a Shaman gets.
#[test]
fn bonded_effects_only_count_when_they_work() {
    let gloves = |nodes: &[u32], extra: &str| {
        let b = build::parse(&xml(81, nodes, &[], "", &format!("<Item id=\"1\">Rarity: RARE\nLoath Fingers\nBarbed Bracers\nSockets: S\nRune: Greater Body Rune\nImplicits: 3\n{{enchant}}{{rune}}+75 to maximum Life\n{{enchant}}{{rune}}Bonded: +20 to maximum Life\n{{enchant}}{{rune}}Bonded: +20 to maximum Mana\n+82 to maximum Life{extra}</Item><ItemSet id=\"2\"><Slot name=\"Gloves\" itemId=\"1\"/></ItemSet>"))).unwrap();
        let g = b.gear[b.active.2].slots["Gloves"].clone();
        (g.mods, g.kinds, g.facts)
    };
    let (mods, kinds, facts) = gloves(&ranger(5), "");
    assert_eq!(mods, ["+75 to maximum Life", "+82 to maximum Life"]);
    assert_eq!(kinds, ["rune", ""]);
    assert!(facts.contains(&"1 rune socket, holding Greater Body Rune".to_string()), "{facts:?}");
    assert_eq!(gloves(&[42253], "").0.len(), 4);
    assert_eq!(gloves(&ranger(5), "\nIdols socketed in this item gain the benefits of their Bonded modifiers").0.len(), 5);
}

#[test]
fn characters_are_kept_apart() {
    use crate::settings::{Settings, file};
    // Saved before there could be more than one
    // The widget was a yes or no at first
    for (was, is) in [("true", "medallion"), ("false", ""), ("\"book\"", "book")] { assert_eq!(serde_json::from_str::<Settings>(&format!(r#"{{"widget":{was}}}"#)).unwrap().widget, is); }
    assert_eq!(serde_json::from_str::<Settings>("{}").unwrap().widget, "");
    let old = r#"{"profile":"https://poe.ninja/poe2/profile/A-1/league/character/Bowy","notes":"Keep the boots","pick":[1,0,2],"me":"code","currency":"9 div","hide_key":"F5","ticked":["a / b / c"]}"#;
    let mut s: Settings = serde_json::from_str(old).unwrap();
    assert_eq!((s.who.id, s.who.pick, s.who.title(None).as_str(), s.hide_key.as_str(), s.ticked.len()), (0, (1, 0, 2), "Bowy", "F5", 1));
    s.add();
    assert_eq!((s.who.id, s.who.notes.as_str(), s.who.title(None).as_str(), s.currency.as_str()), (1, "", "New character 1", "9 div"));
    s.who.notes = "Use a staff".into();
    let mut s: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert!(s.switch(0) && !s.switch(0));
    assert_eq!((s.who.notes.as_str(), s.who.me.as_str(), s.others[0].notes.as_str()), ("Keep the boots", "code", "Use a staff"));
    assert!(s.switch(1));
    assert_eq!(s.remove().unwrap().notes, "Use a staff");
    assert_eq!(s.who.notes, "Keep the boots");
    assert!(s.remove().is_none());
    s.add();
    assert_eq!(s.who.id, 2, "a removed character's files are never picked up by a new one");
    assert_eq!((file("chat", 0), file("chat", 2)), ("chat.json".into(), "chat-2.json".into()));
}

#[test]
fn another_characters_code_is_noticed() {
    let read = |level, class: &str| build::parse(&xml(level, &ranger(3), &[], "", "").replace("className=\"Ranger\"", &format!("className=\"{class}\""))).unwrap();
    let me = read(81, "Ranger");
    let unlike = crate::app::unlike;
    assert!(unlike(&me, &read(81, "Ranger")).is_none() && unlike(&me, &read(82, "Ranger")).is_none());
    assert!(unlike(&me, &read(90, "Monk")).is_some() && unlike(&me, &read(12, "Ranger")).is_some());
}
