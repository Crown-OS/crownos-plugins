use crownplugin_model::Package;
use crownplugin_proto::Part;
use crownplugin_view::Node;

use super::*;

fn package(script: &str, capabilities: &str) -> (tempfile::TempDir, Package) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("plugin.ron"),
        format!(
            r#"Plugin(id: "dev.test.vm", name: "VM", version: "1.0.0",
                capabilities: [{capabilities}],
                contributes: (bar: [(id: "w")], lock: [(id: "s")]),
                limits: (memory_mb: 8, call_budget_ms: 50))"#
        ),
    )
    .expect("manifest");
    std::fs::write(dir.path().join("main.luau"), script).expect("script");
    let package = Package::load(dir.path()).expect("loads");
    (dir, package)
}

fn start(script: &str, capabilities: &str, denied: &[&str]) -> (tempfile::TempDir, Vm, Outcome) {
    let (dir, package) = package(script, capabilities);
    let grants = Grants {
        declared: package.manifest.capabilities(),
        denied: denied.iter().map(|key| (*key).to_owned()).collect(),
    };
    let (vm, outcome) = Vm::start(&package, &grants, Seed::default()).expect("vm starts");
    (dir, vm, outcome)
}

fn global(vm: &Vm, name: &str) -> mlua::Value {
    vm.lua().globals().get(name).expect("readable")
}

#[test]
fn a_runaway_loop_is_interrupted() {
    let (_dir, mut vm, outcome) = start(
        "return { actions = { spin = function() while true do end end } }",
        "",
        &[],
    );
    assert!(matches!(outcome, Outcome::Ok));
    assert!(
        matches!(vm.action("spin"), Outcome::Failed(message) if message.contains("time budget"))
    );
}

#[test]
fn a_memory_bomb_fails_without_taking_the_daemon_down() {
    let script = r#"return { actions = { grow = function()
        local t = {}
        for i = 1, 1e9 do t[i] = string.rep("x", 1024) .. i end
    end } }"#;
    let (_dir, mut vm, _) = start(script, "", &[]);
    assert!(matches!(vm.action("grow"), Outcome::Failed(_)));
}

#[test]
fn three_failures_quarantine_the_vm() {
    let (_dir, mut vm, _) = start(
        "return { actions = { boom = function() error('no') end } }",
        "",
        &[],
    );
    assert!(matches!(vm.action("boom"), Outcome::Failed(_)));
    assert!(matches!(vm.action("boom"), Outcome::Failed(_)));
    assert!(matches!(vm.action("boom"), Outcome::Quarantine(_)));
}

#[test]
fn denied_and_undeclared_apis_do_not_exist() {
    let (_dir, vm, _) = start(
        "",
        r#"Network(hosts: ["example.com"]), Notify"#,
        &["network"],
    );
    assert!(global(&vm, "http").is_nil(), "denied");
    assert!(!global(&vm, "notify").is_nil(), "declared and undecided");
    assert!(global(&vm, "exec").is_nil(), "never declared");
    assert!(global(&vm, "io").is_nil());
}

#[test]
fn the_sandbox_cannot_be_escaped_through_globals() {
    let (_dir, vm, outcome) = start("ui.render = nil", "", &[]);
    assert!(
        matches!(outcome, Outcome::Failed(_)),
        "builtin tables are read-only"
    );
    let loaded: mlua::Value = vm
        .lua()
        .load("return os.execute")
        .eval()
        .expect("evaluates");
    assert!(loaded.is_nil());
}

#[test]
fn render_queues_a_tree_and_keeps_its_handlers() {
    let script = r#"
        local clicks = 0
        ui.render("w",
            ui.hstack({ class = "gap-1 items-center" }, { ui.icon("cpu"), ui.text("42%", "text-sm") }),
            ui.vstack({}, { ui.button({ label = "Go", on_click = function() clicks += 1; log.info("clicked " .. clicks) end }) }))
        return {}
    "#;
    let (_dir, mut vm, outcome) = start(script, "", &[]);
    assert!(matches!(outcome, Outcome::Ok), "{outcome:?}");
    let commands = vm.take_commands();
    let trees: Vec<&Option<Node>> = commands
        .iter()
        .filter_map(|command| match command {
            Command::Render { tree, .. } => Some(tree),
            _ => None,
        })
        .collect();
    assert_eq!(trees.len(), 2);
    assert!(matches!(trees[0], Some(Node::HStack { children, .. }) if children.len() == 2));

    let click = crownplugin_view::UiEvent::Click(crownplugin_view::NodeId(0));
    assert!(matches!(
        vm.ui_event(&HandlerKey::Surface("w".into(), Part::Popup), &click),
        Outcome::Ok
    ));
    assert!(
        vm.take_commands()
            .iter()
            .any(|command| matches!(command, Command::Log(_, message) if message == "clicked 1"))
    );
}

#[test]
fn literal_colors_and_undeclared_widgets_are_script_errors() {
    let (_dir, _vm, outcome) = start(r#"ui.render("w", ui.text("x", "bg-[#fff]"))"#, "", &[]);
    assert!(matches!(outcome, Outcome::Failed(message) if message.contains("literal colors")));
    let (_dir, _vm, outcome) = start(r#"ui.render("nope", ui.text("x"))"#, "", &[]);
    assert!(matches!(outcome, Outcome::Failed(message) if message.contains("not declared")));
}

#[test]
fn lock_slots_never_carry_inputs() {
    let script = r#"ui.render("s", ui.vstack({}, { ui.text("hi"), ui.button({ label = "x" }) }))"#;
    let (_dir, vm, _) = start(script, "", &[]);
    let commands = vm.take_commands();
    let Some(Command::Render {
        tree: Some(tree), ..
    }) = commands.first()
    else {
        panic!("expected a render, got {commands:?}");
    };
    assert!(!tree.any(&Node::is_interactive));
}

#[test]
fn timers_register_their_callbacks() {
    let (_dir, mut vm, _) = start("timer.every(10, function() log.info('tick') end)", "", &[]);
    let commands = vm.take_commands();
    let Some(Command::Timer {
        id,
        every,
        repeat: true,
    }) = commands.first()
    else {
        panic!("expected a timer, got {commands:?}");
    };
    assert_eq!(
        *every,
        std::time::Duration::from_millis(250),
        "clamped to the minimum"
    );
    assert!(matches!(vm.fire_timer(*id), Some(Outcome::Ok)));
}

#[test]
fn every_global_is_declared_in_the_type_definitions() {
    const TYPES: &str = include_str!("../../../types/crown.d.luau");
    let everything = r#"Network(hosts: ["example.com"]), Exec(programs: ["crownsettings"]), FsRead(Music),
        FsWrite(Music), Notify, CompositorActions, WindowFeed, ThemeVisual, LiveActivities"#;
    let (_dir, vm, _) = start("", everything, &[]);
    let globals = [
        "ui",
        "plugin",
        "log",
        "timer",
        "settings",
        "theme",
        "feed",
        "compositor",
        "config",
        "wallpaper",
        "http",
        "exec",
        "fs",
        "notify",
        "live",
    ];
    for name in globals {
        assert!(
            TYPES.contains(&format!("declare {name}:")),
            "`{name}` is not declared"
        );
        let table: mlua::Table = vm
            .lua()
            .globals()
            .get(name)
            .unwrap_or_else(|error| panic!("`{name}` is missing: {error}"));
        for pair in table.pairs::<String, mlua::Value>() {
            let (key, _) = pair.expect("string keys");
            assert!(
                TYPES.contains(&format!("\t{key}:")),
                "`{name}.{key}` exists at runtime but not in crown.d.luau"
            );
        }
    }
}

fn launcher_vm(script: &str) -> (tempfile::TempDir, Vm, Outcome) {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("plugin.ron"),
        r#"Plugin(id: "dev.test.finder", name: "Finder", version: "1.0.0",
            contributes: (launcher: [(id: "tile", size: Wide)], search: [(id: "calc", name: "Calculator")]))"#,
    )
    .expect("manifest");
    std::fs::write(dir.path().join("main.luau"), script).expect("script");
    let package = Package::load(dir.path()).expect("loads");
    let grants = Grants {
        declared: package.manifest.capabilities(),
        denied: Default::default(),
    };
    let (vm, outcome) = Vm::start(&package, &grants, Seed::default()).expect("vm starts");
    (dir, vm, outcome)
}

#[test]
fn a_launcher_tile_renders_and_a_provider_answers_its_query() {
    let script = r#"
        ui.render("tile", ui.text("hello"))
        return {
            on_search = function(provider, query)
                launcher.results(provider, query, { { title = "4", subtitle = query, icon = "calculator" } })
            end,
            on_activate = function(provider, id) log.info(provider .. ":" .. id) end,
        }
    "#;
    let (_dir, mut vm, outcome) = launcher_vm(script);
    assert!(matches!(outcome, Outcome::Ok), "{outcome:?}");
    assert!(matches!(
        vm.take_commands().as_slice(),
        [Command::RenderTile { widget, tree: Some(_) }] if widget == "tile"
    ));

    assert!(matches!(vm.search("calc", "2+2"), Outcome::Ok));
    let commands = vm.take_commands();
    let [
        Command::Answer {
            provider,
            query,
            hits,
        },
    ] = commands.as_slice()
    else {
        panic!("expected one answer, got {commands:?}");
    };
    assert_eq!((provider.as_str(), query.as_str()), ("calc", "2+2"));
    assert_eq!(hits.len(), 1);
    assert_eq!(
        (hits[0].id.as_str(), hits[0].icon.as_deref()),
        ("4", Some("calculator"))
    );

    assert!(matches!(vm.activate("calc", "4"), Outcome::Ok));
    assert!(matches!(
        vm.take_commands().as_slice(),
        [Command::Log(_, message)] if message == "calc:4"
    ));
}

#[test]
fn answering_for_an_undeclared_provider_fails() {
    let script = r#"return { on_search = function() launcher.results("web", "x", {}) end }"#;
    let (_dir, mut vm, _) = launcher_vm(script);
    assert!(
        matches!(vm.search("calc", "x"), Outcome::Failed(message) if message.contains("contributes.search"))
    );
}

const TIMER: &str = r#"
    local paused = false
    live.show("timer", {
        title = "Timer",
        tint = "amber",
        compact = { leading = ui.mark("timer", "accent"), trailing = ui.clock({ ["until"] = live.now() + 22000, class = "text-tint" }) },
        expanded = {
            leading = ui.hstack({ class = "gap-2" }, {
                ui.round_button({ icon = "pause", tone = "accent", on_click = function() paused = true; log.info("paused") end }),
                ui.round_button({ icon = "x", on_click = function() live.stop("timer") end }),
            }),
            trailing = ui.clock({ ["until"] = live.now() + 22000, class = "text-display text-tint" }),
        },
    })
    return {}
"#;

#[test]
fn a_live_activity_queues_its_regions_and_answers_its_buttons() {
    let (_dir, mut vm, outcome) = start(TIMER, "LiveActivities", &[]);
    assert!(matches!(outcome, Outcome::Ok), "{outcome:?}");
    let commands = vm.take_commands();
    let Some(Command::ShowLive { id, spec }) = commands.first() else {
        panic!("expected a live activity, got {commands:?}");
    };
    assert_eq!(id, "timer");
    assert_eq!(spec.tint, crownplugin_proto::Tint::Amber);
    let shown: Vec<_> = spec.regions.iter().map(|(region, _)| region).collect();
    use crownplugin_view::island::Region;
    assert_eq!(
        shown,
        [
            Region::CompactLeading,
            Region::CompactTrailing,
            Region::ExpandedLeading,
            Region::ExpandedTrailing
        ]
    );

    let stop = crownplugin_view::UiEvent::Click(crownplugin_view::NodeId(1));
    assert!(matches!(
        vm.ui_event(&HandlerKey::Live("timer".into()), &stop),
        Outcome::Ok
    ));
    assert!(vm.take_commands().iter().any(|command| matches!(
        command,
        Command::StopLive { id, linger } if id == "timer" && linger.is_zero()
    )));
}

#[test]
fn live_activities_need_the_capability() {
    let (_dir, _vm, outcome) = start(TIMER, "", &[]);
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
}

#[test]
fn the_island_keeps_its_design_language() {
    let framed = r#"live.show("x", { title = "X", compact = { trailing = ui.text("hi", "bg-surface.raised") } })"#;
    let (_dir, _vm, outcome) = start(framed, "LiveActivities", &[]);
    assert!(matches!(outcome, Outcome::Failed(message) if message.contains("compact_trailing")));

    let chip_input = r#"live.show("x", { title = "X", compact = { trailing = ui.round_button({ icon = "x" }) } })"#;
    let (_dir, _vm, outcome) = start(chip_input, "LiveActivities", &[]);
    assert!(matches!(outcome, Outcome::Failed(message) if message.contains("takes input")));

    let island_in_bar = r#"ui.render("w", ui.ring({ value = 0.5 }))"#;
    let (_dir, _vm, outcome) = start(island_in_bar, "LiveActivities", &[]);
    assert!(
        matches!(outcome, Outcome::Failed(message) if message.contains("only valid in a live activity"))
    );

    let stray_image = r#"live.show("x", { title = "X", minimal = ui.artwork("/etc/hostname") })"#;
    let (_dir, _vm, outcome) = start(stray_image, "LiveActivities", &[]);
    assert!(matches!(outcome, Outcome::Failed(message) if message.contains("outside the package")));
}

#[test]
fn the_focus_timer_example_starts_a_live_activity() {
    let script = include_str!("../../../examples/focus-timer/main.luau");
    let (_dir, mut vm, outcome) = start(script, "LiveActivities", &[]);
    assert!(matches!(outcome, Outcome::Ok), "{outcome:?}");
    assert!(matches!(vm.activate("focus", "25"), Outcome::Ok));
    let commands = vm.take_commands();
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::ShowLive { id, .. } if id == "focus")),
        "{commands:?}"
    );
    let pause = crownplugin_view::UiEvent::Click(crownplugin_view::NodeId(0));
    assert!(matches!(
        vm.ui_event(&HandlerKey::Live("focus".into()), &pause),
        Outcome::Ok
    ));
}

const OPENER: &str = r#"return { on_activate = function(_, page) exec.open_settings(page) end }"#;
const SETTINGS_PROGRAM: &str = r#"Exec(programs: ["crownsettings"])"#;

#[test]
fn every_listed_settings_page_queues_a_typed_request() {
    use crownos_actions_core::settings::Page;
    const TYPES: &str = include_str!("../../../types/crown.d.luau");
    let (_dir, mut vm, _) = start(OPENER, SETTINGS_PROGRAM, &[]);
    for page in Page::ALL {
        assert!(matches!(vm.activate("p", page.slug()), Outcome::Ok));
        assert!(matches!(
            vm.take_commands().as_slice(),
            [Command::OpenSettings { page: queued, .. }] if *queued == page
        ));
        assert!(
            TYPES.contains(&format!("\"{}\"", page.slug())),
            "`{}` is missing from SettingsPage",
            page.slug()
        );
    }
}

#[test]
fn an_unknown_settings_page_is_a_script_error_and_queues_nothing() {
    for page in [
        "",
        "--plugin",
        "--plugin=x",
        "about",
        "sound ",
        "sound --plugin x",
        "crown://settings/sound",
        "sound; id",
    ] {
        let (_dir, mut vm, _) = start(OPENER, SETTINGS_PROGRAM, &[]);
        assert!(
            matches!(vm.activate("p", page), Outcome::Failed(message) if message.contains("unknown Settings page")),
            "{page}"
        );
        assert!(vm.take_commands().is_empty(), "{page}");
    }
}

#[test]
fn opening_settings_needs_the_program_in_the_exec_list() -> anyhow::Result<()> {
    for (capabilities, denied, available) in [
        (SETTINGS_PROGRAM, None, true),
        (SETTINGS_PROGRAM, Some("exec"), false),
        ("", None, false),
        ("CompositorActions", None, false),
        (r#"Exec(programs: ["true"])"#, None, false),
        // The user is asked about one list only.
        (
            r#"Exec(programs: ["aplay"]), Exec(programs: ["crownsettings"])"#,
            None,
            false,
        ),
    ] {
        let (_dir, vm, _) = start("", capabilities, denied.as_slice());
        let open_settings: mlua::Value = vm
            .lua()
            .load("return exec and exec.open_settings")
            .eval()
            .map_err(lua_error)?;
        assert_eq!(
            !open_settings.is_nil(),
            available,
            "[{capabilities}] without {denied:?}"
        );
    }
    Ok(())
}

fn settings_shortcuts(denied: &[&str]) -> anyhow::Result<Vm> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/settings-shortcuts");
    let package = Package::load(&dir)?;
    let grants = Grants {
        declared: package.manifest.capabilities(),
        denied: denied.iter().map(|key| (*key).to_owned()).collect(),
    };
    let (vm, outcome) = Vm::start(&package, &grants, Seed::default())?;
    assert!(matches!(outcome, Outcome::Ok), "{outcome:?}");
    vm.take_commands();
    Ok(vm)
}

#[test]
fn the_settings_shortcuts_example_opens_its_pages_and_survives_a_denial() -> anyhow::Result<()> {
    let popup = HandlerKey::Surface("shortcuts".into(), Part::Popup);
    let first = crownplugin_view::UiEvent::Click(crownplugin_view::NodeId(0));

    let mut allowed = settings_shortcuts(&[])?;
    for (index, expected) in [(0, "sound"), (1, "display"), (2, "network")] {
        let click = crownplugin_view::UiEvent::Click(crownplugin_view::NodeId(index));
        assert!(matches!(allowed.ui_event(&popup, &click), Outcome::Ok));
        assert!(matches!(
            allowed.take_commands().as_slice(),
            [Command::OpenSettings { page, .. }] if page.slug() == expected
        ));
    }

    let mut denied = settings_shortcuts(&["exec"])?;
    assert!(matches!(denied.ui_event(&popup, &first), Outcome::Ok));
    assert!(denied.take_commands().is_empty());
    Ok(())
}
