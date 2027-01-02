class_name LastingFeature
extends RegionFeature
## What Tally's lasting upgrades did, and what ended the run, in the report at its end.

var _cause := ""
var _ended := {}


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("lasting")


func clear() -> void:
	_cause = ""
	_ended = {}


func show_event(event: Dictionary) -> void:
	if event.type == "run_ended":
		_ended = event
		_cause = LastingWords.cause(event.lost_to) if event.get("lost_to") != null else ""


## First of all, because it is what the player wants to know.
func reason() -> String:
	return _cause


func report(whole_run: bool) -> String:
	if not whole_run:
		return ""
	var did := LastingWords.did(sim.snapshot())
	var lines: Array[String] = []
	if not did.is_empty():
		lines.append(tr("lasting.did.title"))
		lines.append_array(did)
	if _was_too_short():
		lines.append(tr("lasting.no_pick"))
	return "\n".join(lines)


## Whether the run ended too early to bring a pick, while there is still something to get.
func _was_too_short() -> bool:
	if not TallyProgress.is_on() or _ended.get("outcome") != "pad_lost":
		return false
	var rules := TallyProgress.rules()
	var owned: Dictionary = TallyProgress.view().upgrades
	var is_left := rules.keys().any(func(upgrade: String) -> bool:
		return LastingWords.has(upgrade + ".about") and rules[upgrade].size() > owned.get(upgrade, 0))
	return is_left and _ended.fall < rules.losses_count_from_fall
