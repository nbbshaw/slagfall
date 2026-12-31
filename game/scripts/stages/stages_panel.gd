class_name StagesPanel
extends ScoutingPanel
## Says which stage of taking the region this is, what ends it, and what is coming out of sight.
## Takes the place of the panel for scouting, because there is no room for both on a phone.

const STAGES: Array[String] = ["scout", "clear", "secure", "settle"]
## From this many falls before the last one, a region that is not ready says what will happen.
const LATE := 2


func _lines(snapshot: Dictionary, short: bool) -> Array[String]:
	return lines(snapshot, short)


## Whole sentences, at most one for each label. `short` leaves out what can wait.
static func lines(snapshot: Dictionary, short := false) -> Array[String]:
	var coming: Array[String] = []
	if snapshot.has("scouting"):
		coming = what_comes(snapshot, short)
	if short:
		if coming.is_empty():
			coming.append(_short(snapshot))
		return coming
	var stage: String = snapshot.stages.stage
	var found: Array[String] = [
		_tr("stages.title." + stage).format({"number": STAGES.find(stage) + 1, "count": STAGES.size()}),
		goal(snapshot),
	]
	if stage in ["scout", "clear"] and snapshot.outcome == null and snapshot.fall >= snapshot.last_fall - LATE:
		found.append(_tr("stages.late").format({"last_fall": snapshot.last_fall}))
	return found + coming


## What ends this stage, in one sentence.
static func goal(snapshot: Dictionary) -> String:
	var stages: Dictionary = snapshot.stages
	var key: String = "stages.goal." + stages.stage
	if stages.stage == "secure" and stages.proving_fall != null:
		key = "stages.goal.proving"
	return _tr(key).format(_facts(snapshot))


static func _short(snapshot: Dictionary) -> String:
	var stages: Dictionary = snapshot.stages
	var proving: bool = stages.stage == "secure" and stages.proving_fall != null
	return _tr("stages.short." + ("proving" if proving else stages.stage)).format(_facts(snapshot))


static func _facts(snapshot: Dictionary) -> Dictionary:
	var scouting: Dictionary = snapshot.get("scouting", {})
	return {"fall": snapshot.stages.prove_by, "percent": scouting.get("seen_percent", 0),
			"goal": scouting.get("goal_percent", 0)}
