-- A focus timer as a live activity. The bar counts down by itself: the
-- script only states the activity again when the user pauses or resumes it.

local ID = "focus"

type Timer = { ends: number?, left: number, span: number }
local running: Timer? = nil
-- Each schedule supersedes the last, so a pause and resume never finish early.
local generation = 0

local function stop()
	running = nil
	generation += 1
	live.stop(ID)
end

local function finish()
	running = nil
	live.show(ID, {
		title = "Focus",
		urgency = "attention",
		tint = "amber",
		compact = { leading = ui.mark("timer", "accent"), trailing = ui.text("Done", "text-tint") },
		expanded = { center = ui.text("Time to take a break", "text-title") },
	})
	live.alert(ID)
	live.stop(ID, { linger = 8000 })
end

local function schedule(left: number)
	generation += 1
	local mine = generation
	timer.after(left, function()
		if mine == generation then
			finish()
		end
	end)
end

local function draw()
	local timer = running
	if not timer then
		return
	end
	local ends = timer.ends
	local clock = if ends then { ["until"] = ends } else { frozen = timer.left }
	local ring = if ends
		then { from = ends - timer.span, to = ends, drain = true, tone = "accent" }
		else { value = timer.left / timer.span, tone = "accent" }

	local function face(class: string)
		return ui.clock({ ["until"] = clock["until"], frozen = clock.frozen, class = class })
	end

	live.show(ID, {
		title = "Focus",
		tint = "amber",
		compact = {
			leading = ui.ring(ring),
			trailing = face("text-tint"),
		},
		minimal = ui.ring(ring),
		expanded = {
			leading = ui.hstack({ class = "gap-2 items-center" }, {
				ui.round_button({
					icon = if ends then "pause" else "play",
					tone = "accent",
					on_click = function()
						if timer.ends then
							timer.left = math.max(0, timer.ends - live.now())
							timer.ends = nil
							generation += 1
						else
							timer.ends = live.now() + timer.left
							schedule(timer.left)
						end
						draw()
					end,
				}),
				ui.round_button({ icon = "x", on_click = stop }),
			}),
			trailing = ui.vstack({ class = "items-end" }, {
				ui.text("Focus", "text-caption text-tint"),
				face("text-display text-tint"),
			}),
		},
	})
end

local function start(minutes: number)
	local span = minutes * 60 * 1000
	running = { ends = live.now() + span, left = span, span = span }
	draw()
	schedule(span)
end

return {
	on_search = function(provider: string, query: string)
		local minutes = tonumber(query) or 25
		launcher.results(provider, query, {
			{ id = tostring(minutes), title = `Focus for {minutes} minutes`, icon = "timer" },
		})
	end,
	on_activate = function(_provider: string, id: string)
		start(tonumber(id) or 25)
	end,
}
