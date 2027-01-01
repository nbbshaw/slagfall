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
	var stage := _stage(snapshot)
	var found: Array[String] = [
		_tr("stages.title." + stage).format({"number": STAGES.find(stage) + 1, "count": STAGES.size()}),
		goal(snapshot),
	]
	# Against the hive, the goal says so from the start.
	var is_said := stage == "clear" and snapshot.has("hive")
	if stage in ["scout", "clear"] and not is_said and snapshot.outcome == null and snapshot.fall >= snapshot.last_fall - LATE:
		found.append(_tr("stages.late").format({"last_fall": snapshot.last_fall}))
	return found + coming


## What ends this stage, in one sentence.
static func goal(snapshot: Dictionary) -> String:
	return _about(snapshot, "stages.goal.")


static func _short(snapshot: Dictionary) -> String:
	return _about(snapshot, "stages.short.")


static func _about(snapshot: Dictionary, start: String) -> String:
	var stages: Dictionary = snapshot.stages
	var stage := _stage(snapshot)
	if stage == "secure" and stages.proving_fall != null:
		return _tr(start + "proving").format(_facts(snapshot))
	return in_stage(snapshot, start + stage)


## Where the hive holds the region and nothing has to be scouted, the nests come first. The
## simulation says so only after its first step, and the game waits for an order before that.
static func _stage(snapshot: Dictionary) -> String:
	var stage: String = snapshot.stages.stage
	return "clear" if stage == "scout" and snapshot.has("hive") and not snapshot.has("scouting") else stage


## The words with this key. Where the hive holds the region, the first stages are about its nests.
## Those about the last stand change while the player cannot call it yet, or not at all.
static func in_stage(snapshot: Dictionary, key: String) -> String:
	var stages: Dictionary = snapshot.stages
	var facts := _facts(snapshot)
	if stages.stage in ["scout", "clear"] and snapshot.has("hive"):
		key += ".hive"
	if stages.stage != "secure":
		return _tr(key).format(facts)
	if not stages.player_calls:
		return _tr(key + ".alone").format(facts)
	var count: int = stages.waves_before_call
	if count > 0:
		facts["count"] = count
		return str(TranslationServer.translate_plural(key + ".waits", key + ".waits.many", count)).format(facts)
	return _tr(key).format(facts)


static func _facts(snapshot: Dictionary) -> Dictionary:
	var scouting: Dictionary = snapshot.get("scouting", {})
	return {"fall": snapshot.stages.prove_by, "last_fall": snapshot.last_fall, "percent": scouting.get("seen_percent", 0),
			"goal": scouting.get("goal_percent", 0)}
