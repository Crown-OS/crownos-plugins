use mlua::{Function, Lua, Table};

#[test]
fn launcher_calculator_precedence() -> mlua::Result<()> {
    let lua = Lua::new();
    lua.load(
        r#"
        feed = { system = function()
            return { cpu = 0, memory_used_mb = 0, memory_total_mb = 1 }
        end }
        local function noop() end
        ui = { render = noop, vstack = noop, hstack = noop, icon = noop, text = noop }
        launcher = { results = function(_, _, hits) answer = hits[1] and hits[1].title end }
        "#,
    )
    .exec()?;
    let plugin: Table = lua
        .load(include_str!("../../examples/launcher-tools/main.luau"))
        .eval()?;
    let search: Function = plugin.get("on_search")?;

    for (query, expected) in [
        ("-2^2", "= -4"),
        ("3*-2^2", "= -12"),
        ("(-2)^2", "= 4"),
        ("2^-2", "= 0.25"),
        ("2^3^2", "= 512"),
        ("-2^3^2", "= -512"),
        ("--2^2", "= 4"),
        ("-2+3", "= 1"),
        ("2+3*4", "= 14"),
        ("2^(-2)^2", "= 16"),
        ("-(2^2)", "= -4"),
        ("1/2", "= 0.5"),
    ] {
        lua.globals().set("answer", mlua::Value::Nil)?;
        search.call::<()>(("calc", query))?;
        assert_eq!(lua.globals().get::<String>("answer")?, expected, "{query}");
    }
    Ok(())
}
