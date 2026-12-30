//! Game data (passives and gems), shrunk from Path of Building 2 by data/make_data.py.
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Start, Keystone, Notable, Socket, Attribute, Small }

#[derive(Deserialize)]
pub struct Node {
    #[serde(rename = "n")] pub name: String,
    #[serde(rename = "k")] pub kind: Kind,
    #[serde(rename = "i")] pub string_id: String,
    /// Empty on the main tree.
    #[serde(rename = "a")] pub ascendancy: String,
    #[serde(rename = "s")] pub stats: Vec<String>,
    #[serde(rename = "c")] connections: Vec<u32>,
    /// Can't simply be walked through: quest rewards, artwork, nodes behind a condition.
    #[serde(rename = "x")] pub special: bool,
}

#[derive(Deserialize)]
struct RawTree { version: String, ascendancies: HashMap<String, String>, nodes: HashMap<u32, Node> }

pub struct Tree {
    pub version: String,
    pub nodes: HashMap<u32, Node>,
    pub links: HashMap<u32, Vec<u32>>,
    pub by_string_id: HashMap<String, u32>,
    ascendancies: HashMap<String, String>,
}

impl Tree {
    /// "Ranger1" and "Deadeye" both give "Deadeye".
    pub fn ascendancy(&self, id: &str) -> String {
        self.ascendancies.iter().find(|(k, v)| k.eq_ignore_ascii_case(id) || v.eq_ignore_ascii_case(id))
            .map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

pub fn tree() -> &'static Tree {
    static T: OnceLock<Tree> = OnceLock::new();
    T.get_or_init(|| {
        let raw: RawTree = serde_json::from_str(include_str!("../data/tree.json")).expect("bundled tree data");
        let mut links: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&id, n) in &raw.nodes {
            for &to in &n.connections {
                if raw.nodes.contains_key(&to) {
                    links.entry(id).or_default().push(to);
                    links.entry(to).or_default().push(id);
                }
            }
        }
        for l in links.values_mut() { l.sort_unstable(); l.dedup(); }
        let by_string_id = raw.nodes.iter().map(|(&id, n)| (n.string_id.clone(), id)).collect();
        Tree { version: raw.version, nodes: raw.nodes, links, by_string_id, ascendancies: raw.ascendancies }
    })
}

#[derive(Deserialize)]
pub struct Gem {
    #[serde(rename = "n")] pub name: String,
    #[serde(rename = "s")] pub support: bool,
}

pub fn gem(id: &str) -> Option<&'static Gem> {
    static G: OnceLock<HashMap<String, Gem>> = OnceLock::new();
    let gems = G.get_or_init(|| serde_json::from_str(include_str!("../data/gems.json")).expect("bundled gem data"));
    // Sites disagree on "Items/Gem/" and "Items/Gems/"
    gems.get(id).or_else(|| gems.get(&id.replace("/Gems/", "/Gem/"))).or_else(|| gems.get(&id.replace("/Gem/", "/Gems/")))
}
