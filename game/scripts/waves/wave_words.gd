class_name WaveWords
## What there is to say about waves of enemies, from the snapshot alone.


## Takes the place of the clock while a calm, or the end of the run, waits for a wave.
## Nothing while the clock runs as usual.
static func waiting(snapshot: Dictionary, steps_per_second: int) -> String:
	var until: Variant = snapshot.get("waves", {}).get("phase_waits_until_step")
	# The end of the phase then stays one step ahead.
	if until == null or snapshot.outcome != null or snapshot.phase_ends_at_step - snapshot.step > 1:
		return ""
	var seconds := ceili(float(until - snapshot.step) / steps_per_second)
	return _tr("waves.wait.end" if snapshot.phase == "salvage" else "waves.wait.fall").format({
			"time": "%d:%02d" % [seconds / 60, seconds % 60]})


## A line for the wave that is here and one for the next.
static func news(snapshot: Dictionary) -> String:
	var waves: Dictionary = snapshot.waves
	var lines: Array[String] = []
	if snapshot.outcome != null:
		return ""
	if waves.here != null:
		var left: int = waves.here.to_come + waves.enemies.size()
		lines.append(_tr("waves.here.last_stand" if waves.here.last_stand else "waves.here").format(
				{"left": left, "count": waves.here.count}))
	if waves.coming != null:
		lines.append(coming(waves.coming, waves.coming.fall == snapshot.fall))
	return "\n".join(lines)


## When the next wave comes, and how large it is. `soon` is whether it is for this fall.
static func coming(wave: Dictionary, soon: bool) -> String:
	var when := "next_calm" if wave.timing == "in_calm" else "this_fall" if soon else "next_fall"
	return _tr(("waves.last_stand." if wave.get("last_stand", false) else "waves.coming.") + when).format({"count": wave.count})


## An enemy, in whole sentences for the list of the map.
static func enemy(found: Dictionary) -> String:
	return _tr("waves.enemy.at_pad" if found.at_pad else "waves.enemy").format(
			{"health": found.health, "max_health": found.max_health})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
