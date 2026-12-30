local pages = {
	{ slug = "sound", label = "Sound", icon = "volume-2" },
	{ slug = "display", label = "Display", icon = "monitor" },
	{ slug = "network", label = "Network", icon = "wifi" },
}

local function open(page)
	exec.open_settings(page.slug, function(started, err)
		if not started then
			log.warn("could not open " .. page.label .. ": " .. err)
		end
	end)
end

local function popup()
	local allowed = exec and exec.open_settings
	if not allowed then
		return ui.card({ class = "p-3 w-[220]" }, {
			ui.text("Allow this plugin to run programs in Settings.", "text-sm text-text.muted"),
		})
	end
	local buttons = {}
	for _, page in pages do
		table.insert(
			buttons,
			ui.button({
				label = page.label,
				icon = page.icon,
				variant = "secondary",
				on_click = function()
					open(page)
				end,
			})
		)
	end
	return ui.card({ class = "p-3 gap-2 w-[220]" }, buttons)
end

ui.render("shortcuts", ui.icon("settings", "text-bar.fg"), popup())
