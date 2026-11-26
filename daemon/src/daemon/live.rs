//! Carrying out what a script asks of its live activities.

use calloop::timer::{TimeoutAction, Timer};
use crownplugin_proto::LogLevel;

use super::Daemon;
use crate::vm::{Command, HandlerKey};

impl Daemon {
    /// Run a live-activity command the plugin was allowed.
    pub(super) fn live(&mut self, plugin: &str, command: Command) {
        let changed = match command {
            Command::ShowLive { id, spec } => match self.activities.show(plugin, &id, *spec) {
                Ok(changed) => changed,
                Err(error) => {
                    self.log(plugin, LogLevel::Error, error);
                    return;
                }
            },
            Command::AlertLive { id, hold } => self.activities.alert(plugin, &id, hold),
            Command::StopLive { id, linger } if linger.is_zero() => {
                self.activities.stop(plugin, &id, None)
            }
            Command::StopLive { id, linger } => {
                self.stop_later(plugin, id, linger);
                false
            }
            _ => false,
        };
        if changed {
            self.outbox.live = true;
            self.schedule_flush();
        }
    }

    /// Stop the activity after `linger`, unless the plugin states it again
    /// before then.
    fn stop_later(&mut self, plugin: &str, id: String, linger: std::time::Duration) {
        let Some(rev) = self.activities.current_rev(plugin, &id) else {
            return;
        };
        let plugin = plugin.to_owned();
        let inserted = self.handle.insert_source(
            Timer::from_duration(linger),
            move |_, _, daemon: &mut Daemon| {
                if daemon.activities.stop(&plugin, &id, Some(rev)) {
                    if let Some(running) = daemon.running.get_mut(&plugin) {
                        running
                            .vm
                            .host()
                            .handlers
                            .remove(&HandlerKey::Live(id.clone()));
                    }
                    daemon.outbox.live = true;
                    daemon.schedule_flush();
                }
                TimeoutAction::Drop
            },
        );
        if let Err(error) = inserted {
            tracing::warn!("live activity linger: {error}");
        }
    }
}
