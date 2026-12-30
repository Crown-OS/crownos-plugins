//! The real daemon, driven over its socket in throwaway directories.

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use crownplugin_proto::{Host, SettingValue, Source, plugind};

const TIMEOUT: Option<Duration> = Some(Duration::from_secs(20));

/// The session bus socket in the root. Nothing serves it unless a test does.
const BUS: &str = "bus";

struct Daemon {
    child: Child,
    command: Command,
    root: tempfile::TempDir,
    client: plugind::Client,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn connect(sockets: &Path) -> Result<plugind::Client> {
    let started = Instant::now();
    loop {
        match plugind::Client::connect_in(sockets) {
            Ok(client) => return Ok(client),
            Err(_) if started.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error).context("daemon never listened"),
        }
    }
}

fn launch(command: &mut Command, root: &Path) -> Result<(Child, plugind::Client)> {
    let mut child = command.spawn().context("starting the daemon")?;
    match connect(&root.join("run/crownos")) {
        Ok(client) => Ok((child, client)),
        Err(error) => {
            stop(&mut child);
            Err(error)
        }
    }
}

impl Daemon {
    fn start() -> Self {
        match Self::start_with(|_, _| Ok(())) {
            Ok(daemon) => daemon,
            Err(error) => panic!("{error:#}"),
        }
    }

    /// `prepare` gets the throwaway root and the command before it runs.
    fn start_with(prepare: impl FnOnce(&Path, &mut Command) -> Result<()>) -> Result<Self> {
        let root = tempfile::Builder::new().prefix("cp").tempdir_in("/tmp")?;
        let dir = |name: &str| root.path().join(name);
        std::fs::create_dir_all(dir("run"))?;
        let mut command = Command::new(env!("CARGO_BIN_EXE_crownplugind"));
        command
            .env("XDG_RUNTIME_DIR", dir("run"))
            .env("CROWN_CONFIG_DIR", dir("config"))
            .env("CROWN_DATA_DIR", dir("data"))
            .env("CROWN_STATE_DIR", dir("state"))
            .env("XDG_CONFIG_HOME", dir("xdg-config"))
            .env("XDG_DATA_HOME", dir("xdg-data"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", dir(BUS).display()),
            )
            .env("RUST_LOG", "warn")
            .env_remove("WAYLAND_DISPLAY");
        prepare(root.path(), &mut command)?;
        let (child, client) = launch(&mut command, root.path())?;
        Ok(Self {
            child,
            command,
            root,
            client,
        })
    }

    /// Kill the daemon and start it again on the same files.
    fn restart(&mut self) -> Result<()> {
        stop(&mut self.child);
        (self.child, self.client) = launch(&mut self.command, self.root.path())?;
        Ok(())
    }

    fn config(&self, section: &str) -> String {
        std::fs::read_to_string(
            self.root
                .path()
                .join("config")
                .join(format!("{section}.ron")),
        )
        .unwrap_or_default()
    }
}

macro_rules! call {
    ($daemon:expr, $method:ident($($arg:expr),*)) => {{
        let pending = $daemon.client.$method($($arg),*).expect("sent");
        $daemon.client.wait(pending, TIMEOUT)
    }};
}

#[path = "e2e/portal.rs"]
mod portal;
#[path = "e2e/settings_navigation.rs"]
mod settings_navigation;

fn example(name: &str) -> Source {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(name);
    Source::Path(
        path.canonicalize()
            .expect("example")
            .to_string_lossy()
            .into_owned(),
    )
}

fn eventually(mut check: impl FnMut() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "condition never held"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_plugin_installs_draws_takes_settings_and_disables_cleanly() {
    let mut daemon = Daemon::start();
    let bar_before = daemon.config("bar");

    let id = call!(daemon, install(example("cpu-graph"))).expect("installs");
    assert_eq!(id, "crown.example.cpu-graph");
    call!(daemon, set_enabled(id.clone(), true)).expect("enables");
    assert!(
        daemon
            .config("bar")
            .contains("plugin:crown.example.cpu-graph/status")
    );

    eventually(|| {
        let snapshot = call!(daemon, attach(Host::Bar)).expect("attaches");
        snapshot
            .surfaces
            .iter()
            .any(|surface| surface.widget == "status" && surface.main.is_some())
    });

    call!(
        daemon,
        set_setting(id.clone(), "interval".into(), SettingValue::Number(4.0))
    )
    .expect("valid setting");
    let rejected = call!(
        daemon,
        set_setting(id.clone(), "interval".into(), SettingValue::Number(99.0))
    );
    assert!(rejected.is_err(), "out of the slider's range");
    let values = call!(daemon, settings(id.clone())).expect("settings");
    assert!(values.contains(&("interval".into(), SettingValue::Number(4.0))));

    call!(daemon, set_enabled(id.clone(), false)).expect("disables");
    let snapshot = call!(daemon, attach(Host::Bar)).expect("attaches");
    assert!(snapshot.surfaces.is_empty());
    let bar_after = daemon.config("bar");
    assert!(!bar_after.contains("plugin:"), "{bar_after}");
    if !bar_before.is_empty() {
        assert_eq!(bar_after, bar_before);
    }
}

#[test]
fn a_theme_applies_and_the_stock_look_comes_back() {
    let mut daemon = Daemon::start();
    let id = call!(daemon, install(example("midnight-theme"))).expect("installs");
    call!(daemon, set_theme(Some(id.clone()))).expect("activates");
    assert!(daemon.config("appearance").contains("border_radius: 12"));
    assert!(daemon.config("theme").contains("#0b0d12"));
    let lock = daemon.config("lock");
    assert!(lock.contains("dim: 0.35"), "{lock}");

    call!(daemon, set_theme(None)).expect("deactivates");
    let appearance = active_lines(&daemon.config("appearance"));
    assert!(
        !appearance.contains("border_radius"),
        "the key follows the default again: {appearance}"
    );
    assert!(!daemon.config("theme").contains("#0b0d12"));
    let listed = call!(daemon, list()).expect("lists");
    assert!(
        listed
            .iter()
            .any(|entity| entity.id == id && !entity.active)
    );
}

#[test]
fn an_invalid_package_is_refused_with_its_errors() {
    let mut daemon = Daemon::start();
    let broken = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        broken.path().join("plugin.ron"),
        r#"Plugin(id: "dev.test.broken", name: "Broken", version: "1.0.0", contributes: (config: {"plugins": {"enabled": []}}))"#,
    )
    .expect("write");
    std::fs::write(broken.path().join("main.luau"), "return {}").expect("write");
    let error = call!(
        daemon,
        install(Source::Path(broken.path().to_string_lossy().into_owned()))
    )
    .expect_err("refused");
    assert!(
        error.to_string().contains("config.plugins.enabled"),
        "{error}"
    );
}

#[test]
fn launcher_tiles_and_search_answers_reach_the_launcher() {
    let mut daemon = Daemon::start();
    let id = call!(daemon, install(example("launcher-tools"))).expect("installs");
    call!(daemon, set_enabled(id.clone(), true)).expect("enables");
    eventually(|| {
        let snapshot = call!(daemon, attach_launcher()).expect("attaches");
        snapshot
            .tiles
            .iter()
            .any(|tile| tile.plugin == id && tile.widget == "system")
    });

    daemon
        .client
        .subscribe_blocking::<plugind::SearchAnswered>(TIMEOUT)
        .expect("subscribes");
    daemon.client.search("2 * (3 + 4)".into()).expect("sent");
    let mut answered = None;
    eventually(|| {
        let _ = call!(daemon, list());
        while let Some(event) = daemon.client.next_event() {
            if let plugind::Event::SearchAnswered(event) = event {
                answered = Some(event.results);
            }
        }
        answered.is_some()
    });
    let results = answered.expect("answered");
    assert_eq!(
        (results.provider.as_str(), results.query.as_str()),
        ("calc", "2 * (3 + 4)")
    );
    assert_eq!(results.hits.first().map(|hit| hit.id.as_str()), Some("14"));

    call!(daemon, set_enabled(id, false)).expect("disables");
    assert!(
        call!(daemon, attach_launcher())
            .expect("attaches")
            .tiles
            .is_empty()
    );
}

/// The lines of a settings file that are not comments: the file also lists
/// each default as a `//` line.
fn active_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}
