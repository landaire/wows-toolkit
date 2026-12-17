//! The listing's rows as a [`TreeModel`]: the shared Date/Ship grouping with what each row draws.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;

use landaire_ui::TreeModel;
use wows_core::pseudonym::NameDisplay;
use wows_core::rating_scope::RatingScope;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::RowSummary;
use wows_toolkit_replay_data::browser_tree::BrowserNode;
use wows_toolkit_replay_data::browser_tree::GroupKind;
use wows_toolkit_replay_data::browser_tree::GroupRecord;
use wows_toolkit_replay_data::browser_tree::RecordScope;
use wows_toolkit_replay_data::browser_tree::ReplayLite;
use wows_toolkit_replay_data::browser_tree::build_browser_tree;
use wows_toolkit_replay_data::browser_tree::group_label;
use wows_toolkit_replay_data::columns::NDA;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::replay_dir::ScannedReplay;
use wows_toolkit_replay_data::replay_dir::UnreadableReplay;
use wows_toolkit_viewmodel::listing_row::HoverFact;
use wows_toolkit_viewmodel::listing_row::LinePart;
use wows_toolkit_viewmodel::listing_row::hover_facts;
use wows_toolkit_viewmodel::personal_rating::BattleRating;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wt_translations::t;

/// A group row, by what it gathers and the date or ship it gathers. A rebuild that changes the
/// group's count or results keeps its key, so it stays collapsed or selected.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GroupId {
    kind: GroupKind,
    name: String,
    /// How many groups of the same name come before it.
    repeat: usize,
}

/// One row of the listing.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NodeKey {
    Group(GroupId),
    Leaf(PathBuf),
    /// A named replay whose header could not be read.
    Unreadable(PathBuf),
}

impl NodeKey {
    pub fn leaf_path(&self) -> Option<&Path> {
        match self {
            Self::Leaf(path) => Some(path),
            Self::Group(_) | Self::Unreadable(_) => None,
        }
    }
}

/// What a group row draws, and the replays under it for its menu.
#[derive(Clone, Debug)]
pub struct GroupRow {
    /// The title and record as one line, for the row's accessible name and type-ahead.
    pub label: String,
    /// `"{name} ({count})"`.
    pub title: String,
    pub record: Option<GroupRecord>,
    pub paths: Vec<PathBuf>,
}

/// What a replay row draws.
#[derive(Clone, Debug)]
pub struct LeafRow {
    pub label: String,
    /// "Ship - Map", for messages about the battle.
    pub battle: String,
    pub stats: Vec<LinePart>,
    /// The map as the replay names it, for the thumbnail and the hover preview.
    pub map_name: String,
    pub outcome: MatchOutcome,
    pub in_division: bool,
    /// Whether a player other than the reader was seen in Twitch chat. The hover names them.
    pub in_twitch_chat: bool,
    pub hover: Vec<HoverFact>,
    /// The reader's rating in the battle, once the index has scored it, or
    /// that the battle is unrated.
    pub personal_rating: Option<BattleRating>,
    /// The reader's match contribution, once the index has scored a battle the recording saw to its
    /// end, or that the battle is unrated.
    pub match_contribution: Option<LeafMc>,
}

/// The reader's match contribution as the index stored it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeafMc {
    Rated(f64),
    /// The battle is of a type MC does not apply to.
    Unrated,
}

impl LeafMc {
    /// `None` when the battle is rated but no MC is stored.
    fn from_stored(scope: RatingScope, mc: Option<f64>) -> Option<Self> {
        match scope {
            RatingScope::Rated(_) => mc.map(Self::Rated),
            RatingScope::Unrated => Some(Self::Unrated),
        }
    }
}

/// What a row for a replay that could not be read draws.
#[derive(Clone, Debug)]
pub struct UnreadableRow {
    /// The file's name.
    pub label: String,
    pub error: String,
}

/// The listing's rows, grouped as the reader chose.
#[derive(Debug, Default)]
pub struct BrowserTree {
    roots: Vec<NodeKey>,
    children: HashMap<NodeKey, Vec<NodeKey>>,
    parents: HashMap<NodeKey, NodeKey>,
    groups: HashMap<GroupId, GroupRow>,
    leaves: HashMap<PathBuf, LeafRow>,
    unreadable: HashMap<PathBuf, UnreadableRow>,
    /// The visible order of the replays, for a shift-click run.
    order: Vec<PathBuf>,
}

/// What the rows are named and reported from.
pub struct TreeInputs<'a> {
    pub files: &'a [ScannedReplay],
    /// Named replays that could not be read, listed after the rest.
    pub unreadable: &'a [UnreadableReplay],
    pub summaries: &'a HashMap<PathBuf, RowSummary>,
    pub cache: Option<&'a GameDataCache>,
    pub fallback: Option<&'a GameMetadataProvider>,
    pub grouping: ReplayGrouping,
    pub record_scope: RecordScope,
    pub locale: Option<&'a str>,
    pub names: NameDisplay,
    /// Whether a battle sailed in a test ship hides its figures.
    pub hide_test_ship_stats: bool,
    /// Builds whose replays are left out.
    pub hidden_builds: &'a BTreeSet<u32>,
}

impl BrowserTree {
    pub fn build(inputs: &TreeInputs<'_>) -> Self {
        let lites: Vec<ReplayLite> = inputs
            .files
            .iter()
            .filter(|file| file.listed.build.is_none_or(|build| !inputs.hidden_builds.contains(&build)))
            .map(|file| ReplayLite::from_scanned(file, inputs.cache, inputs.fallback, inputs.summaries.get(&file.path)))
            .collect();
        Self::from_lites(lites, inputs)
    }

    /// The rows for `lites`, already read off `inputs.files`.
    pub(crate) fn from_lites(mut lites: Vec<ReplayLite>, inputs: &TreeInputs<'_>) -> Self {
        let mut nda: HashSet<PathBuf> = HashSet::new();
        if inputs.hide_test_ship_stats {
            for lite in lites.iter_mut().filter(|lite| lite.is_test_ship && lite.stats.known) {
                lite.stats.damage = None;
                lite.stats.kills = None;
                lite.stats.credits = None;
                nda.insert(lite.path.clone());
            }
        }
        let mut hover: HashMap<PathBuf, Vec<HoverFact>> = lites
            .iter()
            .map(|lite| {
                let mut facts = match inputs.names {
                    NameDisplay::Real => hover_facts(&lite.identity, &lite.stats, inputs.locale),
                    NameDisplay::Pseudonym => {
                        let mut stats = lite.stats.clone();
                        stats.anonymize();
                        hover_facts(&lite.identity, &stats, inputs.locale)
                    }
                };
                if nda.contains(&lite.path) {
                    facts.push(HoverFact { label: t!("ui-replay-hover-stats").into_owned(), value: NDA.to_owned() });
                }
                (lite.path.clone(), facts)
            })
            .collect();
        let nodes = build_browser_tree(&lites, inputs.grouping, inputs.record_scope, inputs.locale);

        let mut tree = Self::default();
        // A worklist of (node, parent key), walked in order so the visible order of the replays is
        // the order they are pushed in.
        let mut work: Vec<(BrowserNode, Option<NodeKey>)> = nodes.into_iter().rev().map(|node| (node, None)).collect();
        while let Some((node, parent)) = work.pop() {
            let (key, below) = match node {
                BrowserNode::Group { kind, name, title, record, children } => {
                    let mut group = GroupId { kind, name, repeat: 0 };
                    while tree.groups.contains_key(&group) {
                        group.repeat += 1;
                    }
                    let paths = descendant_paths(&children);
                    let label = group_label(&title, record);
                    tree.groups.insert(group.clone(), GroupRow { label, title, record, paths });
                    (NodeKey::Group(group), Some(children))
                }
                BrowserNode::Leaf {
                    label,
                    battle,
                    mut stats,
                    path,
                    map_name,
                    outcome,
                    in_division,
                    in_twitch_chat,
                } => {
                    let nda = nda.contains(&path);
                    // Kept out of the scores too, so a hidden battle draws none.
                    let summary = inputs.summaries.get(&path).filter(|_| !nda);
                    if nda {
                        stats.insert(0, LinePart::Text(format!("{NDA}  ")));
                    }
                    let personal_rating =
                        summary.and_then(|summary| BattleRating::from_stored(summary.rating_scope, summary.self_pr));
                    let match_contribution =
                        summary.and_then(|summary| LeafMc::from_stored(summary.rating_scope, summary.self_mc));
                    let leaf = LeafRow {
                        label,
                        battle,
                        stats,
                        map_name,
                        outcome,
                        in_division,
                        in_twitch_chat,
                        hover: hover.remove(&path).unwrap_or_default(),
                        personal_rating,
                        match_contribution,
                    };
                    tree.order.push(path.clone());
                    tree.leaves.insert(path.clone(), leaf);
                    (NodeKey::Leaf(path), None)
                }
            };

            match &parent {
                Some(parent) => {
                    tree.children.entry(parent.clone()).or_default().push(key.clone());
                    tree.parents.insert(key.clone(), parent.clone());
                }
                None => tree.roots.push(key.clone()),
            }
            if let Some(children) = below {
                work.extend(children.into_iter().rev().map(|child| (child, Some(key.clone()))));
            }
        }
        for unreadable in inputs.unreadable {
            let path = &unreadable.path;
            let label = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
            tree.unreadable.insert(path.clone(), UnreadableRow { label, error: unreadable.error.to_string() });
            tree.roots.push(NodeKey::Unreadable(path.clone()));
        }

        tree
    }

    pub fn group(&self, id: &GroupId) -> Option<&GroupRow> {
        self.groups.get(id)
    }

    pub fn leaf(&self, path: &Path) -> Option<&LeafRow> {
        self.leaves.get(path)
    }

    pub fn unreadable(&self, path: &Path) -> Option<&UnreadableRow> {
        self.unreadable.get(path)
    }

    pub fn groups(&self) -> impl Iterator<Item = &GroupId> {
        self.groups.keys()
    }

    /// Every replay in listing order, collapsed groups included.
    pub fn order(&self) -> &[PathBuf] {
        &self.order
    }
}

impl TreeModel for BrowserTree {
    type Key = NodeKey;

    fn roots(&self) -> &[NodeKey] {
        &self.roots
    }

    fn children(&self, key: &NodeKey) -> &[NodeKey] {
        self.children.get(key).map_or(&[], Vec::as_slice)
    }

    fn parent(&self, key: &NodeKey) -> Option<NodeKey> {
        self.parents.get(key).cloned()
    }

    fn is_branch(&self, key: &NodeKey) -> bool {
        matches!(key, NodeKey::Group(_))
    }

    fn text(&self, key: &NodeKey) -> Option<&str> {
        match key {
            NodeKey::Group(id) => self.groups.get(id).map(|group| group.label.as_str()),
            NodeKey::Leaf(path) => self.leaves.get(path).map(|leaf| leaf.label.as_str()),
            NodeKey::Unreadable(path) => self.unreadable.get(path).map(|row| row.label.as_str()),
        }
    }
}

/// Every replay under `nodes`, in order.
fn descendant_paths(nodes: &[BrowserNode]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut work: Vec<&BrowserNode> = nodes.iter().rev().collect();
    while let Some(node) = work.pop() {
        match node {
            BrowserNode::Group { children, .. } => work.extend(children.iter().rev()),
            BrowserNode::Leaf { path, .. } => paths.push(path.clone()),
        }
    }

    paths
}
