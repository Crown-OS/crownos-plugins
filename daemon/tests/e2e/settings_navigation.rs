//! `exec.open_settings`, with a script in place of the real Settings.

use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use crownos_config::schema::Decision;
use crownos_ipc::{Error, Pending};
use crownplugin_proto::{EntityInfo, EntityStatus, HitKey, Source, plugind};
use serde::de::DeserializeOwned;

use super::portal::{self, Answer};
use super::{BUS, Daemon, TIMEOUT};

const ID: &str = "dev.test.opener";
const SETTINGS: &str = r#""crownsettings""#;

/// Records its arguments, then stays open until the test closes it or its
/// daemon stops.
const FAKE_SETTINGS: &str = r#"#!/bin/sh
printf '%s|%s\n' "$#" "$*" >> "$FAKE_ROOT/launches"
while kill -0 "$PPID" 2>/dev/null && [ ! -e "$FAKE_ROOT/close" ]; do sleep 0.05; done
"#;

const SCRIPT: &str = r#"
return {
    on_activate = function(_, page)
        exec.open_settings(page, function(started, err)
            log.info("opened " .. page .. ": " .. tostring(started or err))
        end)
    end,
}
"#;

fn eventually(mut check: impl FnMut() -> Result<bool>) -> Result<()> {
    let started = Instant::now();
    while !check()? {
        ensure!(
            started.elapsed() < Duration::from_secs(10),
            "condition never held"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

struct Fixture {
    daemon: Daemon,
}

impl Fixture {
    fn start(programs: &str) -> Result<Self> {
        let daemon = Daemon::start_with(|root, command| {
            let bin = root.join("bin");
            std::fs::create_dir_all(&bin)?;
            let settings = bin.join("crownsettings");
            std::fs::write(&settings, FAKE_SETTINGS)?;
            std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o755))?;
            let path = std::env::var("PATH")?;
            command
                .env("PATH", format!("{}:{path}", bin.display()))
                .env("FAKE_ROOT", root);
            Ok(())
        })?;
        let mut fixture = Self { daemon };
        let package = fixture.daemon.root.path().join("package");
        std::fs::create_dir_all(&package)?;
        std::fs::write(
            package.join("plugin.ron"),
            format!(
                r#"Plugin(id: "{ID}", name: "Opener", version: "1.0.0",
                    capabilities: [Exec(programs: [{programs}])],
                    contributes: (search: [(id: "pages", name: "Pages")]))"#
            ),
        )?;
        std::fs::write(package.join("main.luau"), SCRIPT)?;
        let source = Source::Path(package.to_string_lossy().into_owned());
        fixture.call(|client| client.install(source))?;
        fixture.set_enabled(true)?;
        Ok(fixture)
    }

    fn call<R: DeserializeOwned>(
        &mut self,
        send: impl FnOnce(&mut plugind::Client) -> Result<Pending<R>, Error>,
    ) -> Result<R> {
        let pending = send(&mut self.daemon.client)?;
        Ok(self.daemon.client.wait(pending, TIMEOUT)?)
    }

    fn set_enabled(&mut self, enabled: bool) -> Result<()> {
        self.call(|client| client.set_enabled(ID.into(), enabled))
    }

    fn decide(&mut self, decision: Decision) -> Result<()> {
        self.call(|client| client.set_grant(ID.into(), "exec".into(), Some(decision)))
    }

    /// Answer every prompt from now on. The receiver gets their titles.
    fn answer_prompts(&self, answer: Answer) -> Result<Receiver<String>> {
        portal::serve(&self.daemon.root.path().join(BUS), answer)
    }

    fn open(&mut self, page: &str) -> Result<()> {
        self.daemon.client.activate(HitKey {
            plugin: ID.into(),
            provider: "pages".into(),
            id: page.into(),
        })?;
        Ok(())
    }

    fn info(&mut self) -> Result<EntityInfo> {
        self.call(|client| client.list())?
            .into_iter()
            .find(|entity| entity.id == ID)
            .context("the plugin is not listed")
    }

    fn exec_decision(&mut self) -> Result<Option<Decision>> {
        let exec = self
            .info()?
            .capabilities
            .into_iter()
            .find(|capability| capability.key == "exec")
            .context("the plugin does not list `exec`")?;
        Ok(exec.decision)
    }

    fn wait_for_log(&mut self, text: &str, count: usize) -> Result<()> {
        eventually(|| {
            let lines = self.call(|client| client.logs(ID.into()))?;
            let found = lines.iter().filter(|line| line.message.contains(text));
            Ok(found.count() == count)
        })
        .with_context(|| format!("waiting for {count} log lines with `{text}`"))
    }

    fn launches(&self) -> Result<Vec<String>> {
        let file = self.daemon.root.path().join("launches");
        if !file.exists() {
            return Ok(Vec::new());
        }
        Ok(std::fs::read_to_string(file)?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    fn wait_for_launches(&self, expected: &[&str]) -> Result<()> {
        eventually(|| Ok(self.launches()? == expected))
            .with_context(|| format!("waiting for {expected:?}"))
    }

    /// A request that was let through by mistake would start within this time.
    fn assert_nothing_launched(&self) -> Result<()> {
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(self.launches()?, Vec::<String>::new());
        Ok(())
    }
}

#[test]
fn an_allowed_plugin_opens_exactly_the_page_it_names() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.decide(Decision::Granted)?;
    fixture.open("cross-device")?;
    fixture.wait_for_log("opened cross-device: true", 1)?;
    fixture.wait_for_launches(&["1|cross-device"])
}

#[test]
fn an_accepted_prompt_opens_settings_and_is_kept_across_a_restart() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    let prompts = fixture.answer_prompts(Answer::Allow)?;
    fixture.open("sound")?;
    fixture.wait_for_launches(&["1|sound"])?;
    assert_eq!(fixture.exec_decision()?, Some(Decision::Granted));

    fixture.daemon.restart()?;
    assert_eq!(fixture.exec_decision()?, Some(Decision::Granted));
    fixture.open("display")?;
    fixture.wait_for_launches(&["1|sound", "1|display"])?;

    let titles: Vec<String> = prompts.try_iter().collect();
    assert_eq!(
        titles,
        ["Allow “Opener” to run programs: crownsettings?"],
        "asked once, about this program"
    );
    Ok(())
}

#[test]
fn a_declined_prompt_opens_nothing_and_is_kept_across_a_restart() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    let prompts = fixture.answer_prompts(Answer::Decline)?;
    for attempt in 1..=2 {
        fixture.open("sound")?;
        fixture.wait_for_log("opened sound: permission denied", attempt)?;
    }
    assert_eq!(fixture.exec_decision()?, Some(Decision::Denied));

    fixture.daemon.restart()?;
    assert_eq!(fixture.exec_decision()?, Some(Decision::Denied));
    fixture.open("sound")?;
    fixture.wait_for_log("attempt to index nil", 1)?;

    assert_eq!(prompts.try_iter().count(), 1, "asked once");
    fixture.assert_nothing_launched()
}

#[test]
fn a_prompt_that_cannot_be_shown_opens_nothing_and_decides_nothing() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.open("sound")?;
    fixture.wait_for_log("could not ask for permission", 1)?;
    assert_eq!(fixture.exec_decision()?, None);
    fixture.assert_nothing_launched()
}

#[test]
fn a_revoked_grant_opens_nothing() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.decide(Decision::Granted)?;
    fixture.decide(Decision::Denied)?;
    fixture.open("sound")?;
    fixture.wait_for_log("attempt to index nil", 1)?;
    fixture.assert_nothing_launched()
}

#[test]
fn a_grant_for_other_programs_does_not_open_settings() -> Result<()> {
    let mut fixture = Fixture::start(r#""true""#)?;
    fixture.decide(Decision::Granted)?;
    fixture.open("sound")?;
    fixture.wait_for_log("attempt to call a nil value", 1)?;
    fixture.assert_nothing_launched()
}

#[test]
fn a_disabled_plugin_opens_nothing() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.decide(Decision::Granted)?;
    fixture.set_enabled(false)?;
    fixture.open("sound")?;
    fixture.assert_nothing_launched()
}

#[test]
fn unsupported_pages_quarantine_the_plugin_and_open_nothing() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.decide(Decision::Granted)?;
    for page in ["--plugin", "about", "sound; id"] {
        fixture.open(page)?;
    }
    eventually(|| {
        Ok(matches!(
            fixture.info()?.status,
            EntityStatus::Quarantined(_)
        ))
    })?;
    fixture.open("sound")?;
    fixture.assert_nothing_launched()
}

#[test]
fn open_settings_processes_are_bounded_until_one_closes() -> Result<()> {
    let mut fixture = Fixture::start(SETTINGS)?;
    fixture.decide(Decision::Granted)?;
    for _ in 0..5 {
        fixture.open("display")?;
    }
    fixture.wait_for_log("too many Settings windows are open", 1)?;
    fixture.wait_for_launches(&["1|display"; 4])?;

    std::fs::write(fixture.daemon.root.path().join("close"), "")?;
    let mut started = 0;
    eventually(|| {
        fixture.open("sound")?;
        let lines = fixture.call(|client| client.logs(ID.into()))?;
        started = lines
            .iter()
            .filter(|line| line.message.ends_with(": true"))
            .count();
        Ok(started > 4)
    })?;
    // Every process must have written its record before the root is removed.
    eventually(|| Ok(fixture.launches()?.len() >= started))
}

/// Use a real Settings build and a private nested Crownpositor. Keep the
/// daemon on its throwaway bus. Only the launched window gets the display.
#[test]
#[ignore = "set CROWN_TEST_SETTINGS and CROWN_TEST_WAYLAND_SOCKET to absolute paths"]
fn approved_shortcuts_start_settings_and_reuse_the_window() -> Result<()> {
    use std::os::unix::fs::FileTypeExt;
    use std::path::PathBuf;

    let settings =
        PathBuf::from(std::env::var_os("CROWN_TEST_SETTINGS").context("Settings binary")?);
    let socket =
        PathBuf::from(std::env::var_os("CROWN_TEST_WAYLAND_SOCKET").context("test socket")?);
    ensure!(settings.is_absolute() && settings.is_file());
    ensure!(socket.is_absolute() && socket.metadata()?.file_type().is_socket());
    let mut fixture = Fixture::start(SETTINGS)?;
    let root = fixture.daemon.root.path().to_path_buf();
    std::fs::write(
        root.join("bin/crownsettings"),
        r#"#!/bin/sh
set -eu
export WAYLAND_DISPLAY="$CROWN_TEST_WAYLAND_SOCKET" HOME="$FAKE_ROOT"
export DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent/system
export CROWN_CONFIG_LAYERS="$FAKE_ROOT/defaults" LIBGL_ALWAYS_SOFTWARE=1
case "$1" in
    sound)
        WAYLAND_DEBUG=client "$CROWN_TEST_SETTINGS" "$@" 2>"$FAKE_ROOT/trace" &
        owner=$!
        echo "$owner" >"$FAKE_ROOT/owner"
        while [ -d "$FAKE_ROOT" ] && [ ! -e "$FAKE_ROOT/close" ] && kill -0 "$PPID" && kill -0 "$owner"; do
            sleep 0.05
        done
        kill "$owner" || exit 1
        wait "$owner" || :
        touch "$FAKE_ROOT/closed"
        ;;
    display)
        WAYLAND_DEBUG=client timeout 5 "$CROWN_TEST_SETTINGS" "$@" 2>"$FAKE_ROOT/second"
        kill -0 "$(cat "$FAKE_ROOT/owner")"
        touch "$FAKE_ROOT/forwarded"
        ;;
esac
"#,
    )?;
    fixture.decide(Decision::Granted)?;
    fixture.open("sound")?;
    fixture.wait_for_log("opened sound: true", 1)?;
    let trace = root.join("trace");
    eventually(|| {
        if !trace.exists() {
            return Ok(false);
        }
        let log = std::fs::read_to_string(&trace)?;
        Ok(log.contains("set_app_id(\"crownsettings\")") && log.contains("attach(wl_buffer"))
    })?;
    let frames = std::fs::read_to_string(&trace)?
        .matches("attach(wl_buffer")
        .count();
    fixture.open("display")?;
    fixture.wait_for_log("opened display: true", 1)?;
    eventually(|| Ok(root.join("forwarded").exists()))?;
    ensure!(!std::fs::read_to_string(root.join("second"))?.contains("get_toplevel"));
    eventually(|| {
        let log = std::fs::read_to_string(&trace)?;
        Ok(log.matches("attach(wl_buffer").count() > frames
            && log.matches("get_toplevel").count() == 1)
    })?;
    std::fs::write(root.join("close"), "")?;
    eventually(|| Ok(root.join("closed").exists()))
}
