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


## A line for the wave that is here and one for the next. The second can be left out while a
## whole fall still comes before that wave.
static func news(snapshot: Dictionary, with_far := true) -> String:
	var waves: Dictionary = snapshot.waves
	var lines: Array[String] = []
	if snapshot.outcome != null:
		return ""
	if waves.here != null:
		# `enemies` leaves out those that scouting hides, and `left` counts them too.
		lines.append(_tr("waves.here.last_stand" if waves.here.last_stand else "waves.here").format(
				{"left": waves.here.left, "count": waves.here.count}))
	if waves.coming != null and (with_far or not _is_far(snapshot)):
		lines.append(coming(waves.coming, waves.coming.fall == snapshot.fall))
	return "\n".join(lines)


static func _is_far(snapshot: Dictionary) -> bool:
	return snapshot.waves.coming.fall > snapshot.fall and snapshot.phase in ["calm", "warning"]


## When the next wave comes, and how large it is. `soon` is whether it is for this fall. Any other
## has its number, because "next" was taken for the one that comes down next.
static func coming(wave: Dictionary, soon: bool) -> String:
	var when := "next_calm" if wave.timing == "in_calm" else "this_fall" if soon else "next_fall"
	var key: String = ("waves.last_stand." if wave.get("last_stand", false) else "waves.coming.") + when
	return String(TranslationServer.translate_plural(key, key + ".many", wave.count)).format({"count": wave.count, "fall": wave.fall})


## An enemy, in whole sentences for the list of the map.
static func enemy(found: Dictionary) -> String:
	var place := ".at_pad" if found.at_pad else ".stopped" if found.get("stopped", false) else ""
	return _tr("waves.enemy" + place).format(
			{"health": found.health, "max_health": found.max_health})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
