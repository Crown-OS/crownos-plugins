//! `live`: the plugin's live activities in the bar, after Apple's Dynamic
//! Island. A script states an activity with `live.show`; the same statement
//! again costs nothing, as with `ui.render`.

use std::time::Duration;

use crownplugin_model::{Capability, Package};
use crownplugin_proto::{Regions, Tint, Urgency};
use crownplugin_view::island::{self, Region};
use mlua::{Lua, Table, Value};

use super::{Grants, host, namespace, push};
use crate::{
    util::epoch,
    vm::{
        Command, HandlerKey, LiveSpec,
        convert::{Converter, TreeKind},
        image_roots::ImageRoots,
    },
    workers,
};

const MAX_ID_CHARS: usize = 64;
/// Longest a stopped activity may stay to show how it ended.
const MAX_LINGER: Duration = Duration::from_secs(30);

fn error(message: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(message.into())
}

fn checked_id(id: String) -> mlua::Result<String> {
    match id.chars().count() {
        1..=MAX_ID_CHARS => Ok(id),
        _ => Err(error(format!(
            "a live activity id has 1 to {MAX_ID_CHARS} characters"
        ))),
    }
}

fn urgency(name: Option<String>) -> mlua::Result<Urgency> {
    Ok(match name.as_deref() {
        None | Some("active") => Urgency::Active,
        Some("ambient") => Urgency::Ambient,
        Some("attention") => Urgency::Attention,
        Some(other) => {
            return Err(error(format!(
                "urgency `{other}`: use ambient, active or attention"
            )));
        }
    })
}

fn tint(name: Option<String>) -> mlua::Result<Tint> {
    Ok(match name.as_deref() {
        None | Some("neutral") => Tint::Neutral,
        Some("coral") => Tint::Coral,
        Some("blue") => Tint::Blue,
        Some("green") => Tint::Green,
        Some("amber") => Tint::Amber,
        Some("red") => Tint::Red,
        Some("violet") => Tint::Violet,
        Some(other) => {
            return Err(error(format!(
                "tint `{other}`: use neutral, coral, blue, green, amber, red or violet"
            )));
        }
    })
}

/// The region values of `spec`, in [`Region::ALL`] order.
fn region_values(spec: &Table) -> mlua::Result<[(Region, Value); 7]> {
    let group = |name: &str| -> mlua::Result<Option<Table>> { spec.get(name) };
    let (compact, expanded) = (group("compact")?, group("expanded")?);
    let field = |table: &Option<Table>, name: &str| -> mlua::Result<Value> {
        table
            .as_ref()
            .map_or(Ok(Value::Nil), |table| table.get(name))
    };
    Ok([
        (Region::CompactLeading, field(&compact, "leading")?),
        (Region::CompactTrailing, field(&compact, "trailing")?),
        (Region::Minimal, spec.get("minimal")?),
        (Region::ExpandedLeading, field(&expanded, "leading")?),
        (Region::ExpandedTrailing, field(&expanded, "trailing")?),
        (Region::ExpandedCenter, field(&expanded, "center")?),
        (Region::ExpandedBottom, field(&expanded, "bottom")?),
    ])
}

fn show(lua: &Lua, roots: &ImageRoots, id: String, spec: Table) -> mlua::Result<()> {
    let id = checked_id(id)?;
    let title: String = spec
        .get::<Option<String>>("title")?
        .filter(|title| !title.is_empty())
        .ok_or_else(|| error("live.show needs a `title`"))?;
    let mut converter = Converter::new(TreeKind::Live(roots.clone()));
    let mut regions = Regions::default();
    for (region, value) in region_values(&spec)? {
        if value.is_nil() {
            continue;
        }
        let node = converter.convert(value)?;
        island::validate(region, &node).map_err(|refused| error(refused.to_string()))?;
        regions.set(region, Some(node));
    }
    let spec = LiveSpec {
        title,
        urgency: urgency(spec.get("urgency")?)?,
        tint: tint(spec.get("tint")?)?,
        regions,
    };
    host(lua, |host| {
        host.handlers
            .insert(HandlerKey::Live(id.clone()), converter.handlers);
        host.commands.push(Command::ShowLive {
            id,
            spec: Box::new(spec),
        });
    })
}

fn alert(lua: &Lua, (id, options): (String, Option<Table>)) -> mlua::Result<()> {
    let hold = match options {
        Some(options) => options.get::<Option<bool>>("hold")?.unwrap_or(false),
        None => false,
    };
    push(
        lua,
        Command::AlertLive {
            id: checked_id(id)?,
            hold,
        },
    )
}

fn stop(lua: &Lua, (id, options): (String, Option<Table>)) -> mlua::Result<()> {
    let linger_ms = match options {
        Some(options) => options.get::<Option<f64>>("linger")?.unwrap_or(0.0),
        None => 0.0,
    };
    let linger = Duration::from_millis(linger_ms.max(0.0) as u64).min(MAX_LINGER);
    let id = checked_id(id)?;
    host(lua, |host| {
        if linger.is_zero() {
            host.handlers.remove(&HandlerKey::Live(id.clone()));
        }
        host.commands.push(Command::StopLive { id, linger });
    })
}

pub fn install(lua: &Lua, package: &Package, grants: &Grants) -> mlua::Result<()> {
    if !grants.has(&Capability::LiveActivities) {
        return Ok(());
    }
    let readable = grants
        .dirs(false)
        .into_iter()
        .filter_map(workers::base)
        .collect();
    let roots = ImageRoots::new(package.dir.clone(), readable);
    let live = namespace(lua, "live")?;
    live.set(
        "show",
        lua.create_function(move |lua, (id, spec): (String, Table)| show(lua, &roots, id, spec))?,
    )?;
    live.set("alert", lua.create_function(alert)?)?;
    live.set("stop", lua.create_function(stop)?)?;
    live.set(
        "now",
        lua.create_function(|_, ()| Ok(epoch::millis() as f64))?,
    )?;
    Ok(())
}
