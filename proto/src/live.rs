use crownplugin_view::{Node, island::Region};
use serde::{Deserialize, Serialize};

/// The hue an activity is tinted with: the ink of its `text-tint` and of its
/// accent-toned parts. The host resolves it against its palette.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tint {
    #[default]
    Neutral,
    Coral,
    Blue,
    Green,
    Amber,
    Red,
    Violet,
}

/// How much an activity asks for attention. Ordered, so the most urgent wins
/// a place in the bar.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Urgency {
    Ambient,
    #[default]
    Active,
    Attention,
}

/// A request that the host open the activity's panel by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Alert {
    /// A new token is a new alert. The host opens the panel once per token.
    pub token: u32,
    /// Keep the panel open while the activity asks for attention, as for an
    /// incoming call. Otherwise the panel closes after a few seconds.
    pub hold: bool,
}

/// What an activity shows in each of its regions. Every node id is unique
/// across all the regions of one activity.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Regions {
    pub compact_leading: Option<Node>,
    pub compact_trailing: Option<Node>,
    pub minimal: Option<Node>,
    pub expanded_leading: Option<Node>,
    pub expanded_trailing: Option<Node>,
    pub expanded_center: Option<Node>,
    pub expanded_bottom: Option<Node>,
}

impl Regions {
    pub fn get(&self, region: Region) -> Option<&Node> {
        self.slot(region).as_ref()
    }

    pub fn set(&mut self, region: Region, node: Option<Node>) {
        *self.slot_mut(region) = node;
    }

    pub fn iter(&self) -> impl Iterator<Item = (Region, &Node)> {
        Region::ALL
            .into_iter()
            .filter_map(|region| Some((region, self.get(region)?)))
    }

    pub fn has_panel(&self) -> bool {
        self.iter().any(|(region, _)| region.takes_input())
    }

    fn slot(&self, region: Region) -> &Option<Node> {
        match region {
            Region::CompactLeading => &self.compact_leading,
            Region::CompactTrailing => &self.compact_trailing,
            Region::Minimal => &self.minimal,
            Region::ExpandedLeading => &self.expanded_leading,
            Region::ExpandedTrailing => &self.expanded_trailing,
            Region::ExpandedCenter => &self.expanded_center,
            Region::ExpandedBottom => &self.expanded_bottom,
        }
    }

    fn slot_mut(&mut self, region: Region) -> &mut Option<Node> {
        match region {
            Region::CompactLeading => &mut self.compact_leading,
            Region::CompactTrailing => &mut self.compact_trailing,
            Region::Minimal => &mut self.minimal,
            Region::ExpandedLeading => &mut self.expanded_leading,
            Region::ExpandedTrailing => &mut self.expanded_trailing,
            Region::ExpandedCenter => &mut self.expanded_center,
            Region::ExpandedBottom => &mut self.expanded_bottom,
        }
    }
}

/// One plugin's activity by its id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LiveKey {
    pub plugin: String,
    pub id: String,
}

/// A live activity a plugin shows in the bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteActivity {
    pub plugin: String,
    pub id: String,
    /// Changes whenever anything below changes. A host sends it back with
    /// each event, so an event on a replaced tree is dropped.
    pub rev: u32,
    /// What the activity is, for screen readers and for a chip with no
    /// regions.
    pub title: String,
    pub urgency: Urgency,
    pub tint: Tint,
    pub alert: Option<Alert>,
    pub regions: Regions,
}

impl RemoteActivity {
    pub fn key(&self) -> LiveKey {
        LiveKey {
            plugin: self.plugin.clone(),
            id: self.id.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LiveSnapshot {
    pub revision: u64,
    pub activities: Vec<RemoteActivity>,
}
