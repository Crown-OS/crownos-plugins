local ui = {}

local function container(kind)
	return function(props, children)
		props = props or {}
		local node = { kind = kind, class = props.class, children = {} }
		for _, child in ipairs(children or {}) do
			table.insert(node.children, child)
		end
		for _, child in ipairs(props) do
			table.insert(node.children, child)
		end
		return node
	end
end

ui.vstack = container("vstack")
ui.hstack = container("hstack")
ui.zstack = container("zstack")
ui.card = container("card")

function ui.text(text, class)
	return { kind = "text", text = tostring(text), class = class }
end

function ui.icon(name, class)
	return { kind = "icon", name = name, class = class }
end

function ui.image(src, class)
	return { kind = "image", src = src, class = class }
end

function ui.spacer()
	return { kind = "spacer" }
end

function ui.divider()
	return { kind = "divider" }
end

function ui.badge(text, tone)
	return { kind = "badge", text = tostring(text), tone = tone }
end

function ui.progress(value, class)
	return { kind = "progress", value = value, class = class }
end

function ui.placeholder(name)
	return { kind = "placeholder", name = name }
end

function ui.button(props)
	return {
		kind = "button",
		label = props.label or "",
		icon = props.icon,
		variant = props.variant,
		class = props.class,
		on_click = props.on_click,
	}
end

function ui.toggle(props)
	return { kind = "toggle", label = props.label or "", on = props.on == true, on_change = props.on_change }
end

function ui.slider(props)
	return {
		kind = "slider",
		value = props.value or 0,
		min = props.min or 0,
		max = props.max or 1,
		step = props.step or 0.01,
		on_change = props.on_change,
	}
end

function ui.select(props)
	return { kind = "select", options = props.options or {}, selected = props.selected or 1, on_change = props.on_change }
end

-- Island parts: only valid in a live activity (live.show).

function ui.mark(name, tone)
	return { kind = "mark", name = name, tone = tone }
end

function ui.clock(props)
	return {
		kind = "clock",
		since = props.since,
		["until"] = props["until"],
		frozen = props.frozen,
		format = props.format,
		class = props.class,
	}
end

function ui.ring(props)
	return { kind = "ring", value = props.value, from = props.from, to = props.to, drain = props.drain, tone = props.tone }
end

function ui.scrubber(props)
	return {
		kind = "scrubber",
		duration = props.duration,
		position = props.position,
		playing = props.playing,
		on_seek = props.on_seek,
	}
end

function ui.round_button(props)
	return {
		kind = "round_button",
		icon = props.icon,
		tone = props.tone,
		size = props.size,
		selected = props.selected,
		on_click = props.on_click,
	}
end

function ui.avatar(props)
	return { kind = "avatar", src = props.src, initials = props.initials }
end

function ui.artwork(src)
	return { kind = "artwork", src = src }
end

function ui.bars(tone)
	return { kind = "bars", tone = tone }
end

function ui.dot(props)
	props = props or {}
	return { kind = "dot", tone = props.tone, pulse = props.pulse }
end

return ui
