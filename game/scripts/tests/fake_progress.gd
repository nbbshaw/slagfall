extends RefCounted
## Has the same methods as the Rust class `SlagfallProgress`, with lasting upgrades on.

const ALL: Array[String] = ["grace_period", "longer_form", "lost_property", "checked_twice", "familiar_face", "handover_notes"]

## What opening the file says, and what a pick or counting a run says.
var opened := ""
var refusal := ""
## The runs that were counted. Each brings a pick, unless `cause` is empty.
var counted: Array[Object] = []
var cause := "big_hit"
var state := {"upgrades": {}, "most_danger": 0, "danger_steps": [], "suggested_danger": null, "to_pass_on": [],
		"familiar_face": null, "offer": null, "picks_waiting": 0}


func open(_path: String) -> String:
	return opened


func view() -> Dictionary:
	return state.duplicate(true)


func count_run(sim: Object) -> String:
	if refusal.is_empty() and sim not in counted:
		counted.append(sim)
		if not cause.is_empty():
			state.picks_waiting += 1
			_make_offer()
	return refusal


func pick(upgrade: String) -> String:
	if not refusal.is_empty():
		return refusal
	state.upgrades[upgrade] = 1
	state.most_danger += 1
	var danger: int = state.most_danger
	state.danger_steps.append({"waves_percent": 10 * danger, "rare_metal_percent": 10 * danger, "slag": danger / 2})
	state.picks_waiting -= 1
	state.offer = null
	if state.picks_waiting > 0:
		_make_offer()
	return ""


## Gives the player this many of the upgrades.
func own(count: int) -> void:
	state.picks_waiting += count
	for upgrade in ALL.slice(0, count):
		pick(upgrade)


func _make_offer() -> void:
	if state.offer != null:
		return
	var left := ALL.filter(func(upgrade: String) -> bool: return upgrade not in state.upgrades).slice(0, 3)
	var choices := left.map(func(upgrade: String) -> Dictionary:
		return {"upgrade": upgrade, "version": 1, "fits": upgrade == left[0]})
	state.offer = {"cause": cause, "choices": choices}
