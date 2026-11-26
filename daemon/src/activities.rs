//! The live activities plugins show in the bar, versioned per activity.

use std::collections::BTreeMap;

use crownplugin_proto::{Alert, LiveSnapshot, RemoteActivity};

use crate::vm::LiveSpec;

/// Most activities one plugin may show at once.
pub const MAX_PER_PLUGIN: usize = 4;
/// Most activities every plugin together may show at once.
pub const MAX_TOTAL: usize = 16;
/// Largest encoded activity.
pub const MAX_ACTIVITY_BYTES: usize = 32 * 1024;

#[derive(Debug, Default)]
pub struct Activities {
    shown: BTreeMap<(String, String), RemoteActivity>,
    revision: u64,
}

impl Activities {
    /// Store what `plugin` states for its activity `id`; returns whether
    /// hosts must hear about it.
    pub fn show(&mut self, plugin: &str, id: &str, spec: LiveSpec) -> Result<bool, String> {
        let key = (plugin.to_owned(), id.to_owned());
        let changed = match self.shown.get_mut(&key) {
            Some(held) if same(held, &spec) => false,
            Some(held) => {
                held.rev = held.rev.wrapping_add(1);
                fill(held, spec);
                true
            }
            None => {
                self.room_for(plugin)?;
                let mut activity = RemoteActivity {
                    plugin: plugin.to_owned(),
                    id: id.to_owned(),
                    rev: 1,
                    title: String::new(),
                    urgency: spec.urgency,
                    tint: spec.tint,
                    alert: None,
                    regions: Default::default(),
                };
                fill(&mut activity, spec);
                self.shown.insert(key.clone(), activity);
                true
            }
        };
        if let Some(held) = self.shown.get(&key) {
            let size = encoded_len(held);
            if size > MAX_ACTIVITY_BYTES {
                self.shown.remove(&key);
                return Err(format!(
                    "live activity `{id}` is {size} bytes; the limit is {MAX_ACTIVITY_BYTES}"
                ));
            }
        }
        if changed {
            self.revision += 1;
        }
        Ok(changed)
    }

    fn room_for(&self, plugin: &str) -> Result<(), String> {
        let own = self
            .shown
            .keys()
            .filter(|(owner, _)| owner == plugin)
            .count();
        if own >= MAX_PER_PLUGIN {
            return Err(format!(
                "a plugin may show at most {MAX_PER_PLUGIN} live activities"
            ));
        }
        if self.shown.len() >= MAX_TOTAL {
            return Err(format!("the bar already shows {MAX_TOTAL} live activities"));
        }
        Ok(())
    }

    /// Raise a new alert on a shown activity; returns whether it is shown.
    pub fn alert(&mut self, plugin: &str, id: &str, hold: bool) -> bool {
        let Some(held) = self.shown.get_mut(&(plugin.to_owned(), id.to_owned())) else {
            return false;
        };
        let token = held.alert.map_or(1, |alert| alert.token.wrapping_add(1));
        held.alert = Some(Alert { token, hold });
        held.rev = held.rev.wrapping_add(1);
        self.revision += 1;
        true
    }

    /// Stop the activity if it is still at `rev`, or whatever it is at with
    /// `None`; returns whether it was shown.
    pub fn stop(&mut self, plugin: &str, id: &str, rev: Option<u32>) -> bool {
        let key = (plugin.to_owned(), id.to_owned());
        let current = self.shown.get(&key).map(|held| held.rev);
        if current.is_none() || (rev.is_some() && rev != current) {
            return false;
        }
        self.shown.remove(&key);
        self.revision += 1;
        true
    }

    /// Forget every activity of `plugin`; returns whether any was shown.
    pub fn remove(&mut self, plugin: &str) -> bool {
        let before = self.shown.len();
        self.shown.retain(|(owner, _), _| owner != plugin);
        let changed = self.shown.len() != before;
        if changed {
            self.revision += 1;
        }
        changed
    }

    pub fn current_rev(&self, plugin: &str, id: &str) -> Option<u32> {
        self.shown
            .get(&(plugin.to_owned(), id.to_owned()))
            .map(|held| held.rev)
    }

    pub fn snapshot(&self) -> LiveSnapshot {
        LiveSnapshot {
            revision: self.revision,
            activities: self.shown.values().cloned().collect(),
        }
    }
}

fn same(held: &RemoteActivity, spec: &LiveSpec) -> bool {
    held.title == spec.title
        && held.urgency == spec.urgency
        && held.tint == spec.tint
        && held.regions == spec.regions
}

fn fill(activity: &mut RemoteActivity, spec: LiveSpec) {
    activity.title = spec.title;
    activity.urgency = spec.urgency;
    activity.tint = spec.tint;
    activity.regions = spec.regions;
}

fn encoded_len(activity: &RemoteActivity) -> usize {
    crownos_ipc::postcard::to_stdvec(activity).map_or(usize::MAX, |bytes| bytes.len())
}

#[cfg(test)]
mod tests {
    use crownplugin_proto::{Node, Regions, Tint, Urgency, island::Region};

    use super::*;

    fn spec(title: &str) -> LiveSpec {
        let mut regions = Regions::default();
        regions.set(
            Region::CompactTrailing,
            Some(Node::Text {
                style: Vec::new(),
                text: title.into(),
            }),
        );
        LiveSpec {
            title: title.into(),
            urgency: Urgency::Active,
            tint: Tint::Amber,
            regions,
        }
    }

    #[test]
    fn the_same_statement_costs_nothing() {
        let mut activities = Activities::default();
        assert_eq!(activities.show("p", "timer", spec("0:22")), Ok(true));
        assert_eq!(activities.show("p", "timer", spec("0:22")), Ok(false));
        assert_eq!(activities.current_rev("p", "timer"), Some(1));
        assert_eq!(activities.show("p", "timer", spec("0:21")), Ok(true));
        assert_eq!(activities.current_rev("p", "timer"), Some(2));
        assert_eq!(activities.snapshot().revision, 2);
    }

    #[test]
    fn a_plugin_has_a_budget_of_activities() {
        let mut activities = Activities::default();
        for index in 0..MAX_PER_PLUGIN {
            assert!(activities.show("p", &index.to_string(), spec("x")).is_ok());
        }
        assert!(activities.show("p", "one more", spec("x")).is_err());
        assert!(activities.show("q", "own", spec("x")).is_ok());
    }

    #[test]
    fn a_lingering_stop_spares_an_activity_shown_again() {
        let mut activities = Activities::default();
        let _ = activities.show("p", "call", spec("Tim"));
        let rev = activities.current_rev("p", "call");
        let _ = activities.show("p", "call", spec("Tim Cook"));
        assert!(!activities.stop("p", "call", rev));
        assert!(activities.stop("p", "call", None));
        assert!(activities.snapshot().activities.is_empty());
    }

    #[test]
    fn each_alert_is_new() {
        let mut activities = Activities::default();
        let _ = activities.show("p", "call", spec("Tim"));
        assert!(activities.alert("p", "call", true));
        assert!(activities.alert("p", "call", true));
        let snapshot = activities.snapshot();
        assert_eq!(
            snapshot.activities[0].alert,
            Some(Alert {
                token: 2,
                hold: true
            })
        );
        assert!(!activities.alert("p", "gone", false));
    }
}
