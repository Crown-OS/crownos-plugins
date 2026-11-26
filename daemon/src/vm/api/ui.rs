//! `ui`: node builders from the prelude, plus `ui.render` and `ui.lock_layout`.
//! A launcher tile has one tree, so its `popup` argument is ignored.

use crownplugin_proto::Part;
use mlua::{Lua, Table, Value};

use super::{host, push};
use crate::vm::convert::{Converter, TreeKind};
use crate::vm::{Command, HandlerKey};

const PRELUDE: &str = include_str!("../prelude.luau");

enum Target {
    Bar,
    Lock,
    Launcher,
}

fn render(lua: &Lua, (widget, main, popup): (String, Value, Value)) -> mlua::Result<()> {
    let target = host(lua, |host| {
        if host.bar_widgets.contains(&widget) {
            Some(Target::Bar)
        } else if host.lock_slots.iter().any(|(id, _)| *id == widget) {
            Some(Target::Lock)
        } else if host.launcher_tiles.contains(&widget) {
            Some(Target::Launcher)
        } else {
            None
        }
    })?
    .ok_or_else(|| {
        mlua::Error::runtime(format!(
            "`{widget}` is not declared in contributes.bar, contributes.lock or contributes.launcher"
        ))
    })?;
    let parts = match target {
        Target::Bar => vec![(Part::Main, main), (Part::Popup, popup)],
        Target::Lock | Target::Launcher => vec![(Part::Main, main)],
    };
    for (part, value) in parts {
        let mut converter = Converter::new(TreeKind::Surface);
        let tree = match value {
            Value::Nil => None,
            value => Some(converter.convert(value)?),
        };
        let tree = match target {
            Target::Lock => tree.map(crownplugin_view::Node::into_display_only),
            Target::Bar | Target::Launcher => tree,
        };
        let command = match target {
            Target::Launcher => Command::RenderTile {
                widget: widget.clone(),
                tree,
            },
            Target::Bar | Target::Lock => Command::Render {
                widget: widget.clone(),
                part,
                tree,
            },
        };
        host(lua, |host| {
            host.handlers.insert(
                HandlerKey::Surface(widget.clone(), part),
                converter.handlers,
            );
            host.commands.push(command);
        })?;
    }
    Ok(())
}

fn lock_layout(lua: &Lua, value: Value) -> mlua::Result<()> {
    if !host(lua, |host| host.is_theme)? {
        return Err(mlua::Error::runtime(
            "only a theme can lay out the lock screen",
        ));
    }
    let tree = match value {
        Value::Nil => None,
        value => Some(
            Converter::new(TreeKind::LockLayout)
                .convert(value)?
                .into_display_only(),
        ),
    };
    push(lua, Command::LockDecoration(tree))
}

pub fn install(lua: &Lua) -> mlua::Result<()> {
    let ui: Table = lua.load(PRELUDE).set_name("@ui").eval()?;
    ui.set("render", lua.create_function(render)?)?;
    ui.set("lock_layout", lua.create_function(lock_layout)?)?;
    lua.globals().set("ui", ui)
}
