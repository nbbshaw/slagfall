class_name CalmLength
## Says why this calm is shorter or longer than the player may expect, from `calm` in the
## snapshot. Gives only the strongest reason, because there is little room. Before the first heavy
## fall, it says instead that the last falls bring more slag.


static func words(snapshot: Dictionary) -> String:
	var heavy := heavy_falls(snapshot)
	if not heavy.is_empty():
		return heavy
	var found: Variant = snapshot.get("calm")
	if not found is Dictionary:
		return ""
	var calm: Dictionary = found
	var after_land: int = calm.usual_seconds * calm.land_percent / 100
	# Where the shortest calm allowed is longer than all this makes it, the numbers would mislead.
	if calm.hard_fall_seconds > 0 and calm.seconds == after_land + calm.hard_fall_seconds:
		return _tr("screen.calm.hard_fall").format({"seconds": calm.hard_fall_seconds})
	if calm.land_percent != 100:
		return _tr("screen.calm.land_shorter" if calm.land_percent < 100 else "screen.calm.land_longer")
	# The first calm is a short start, and the second is the longest.
	return _tr("screen.calm.later_fall") if snapshot.fall > 2 else ""


## What the calm before the first heavy fall says, or nothing. The player may have called the last
## stand, which leaves fewer of them.
static func heavy_falls(snapshot: Dictionary) -> String:
	var from: int = snapshot.get("length", {}).get("heavy_from", 0)
	if from == 0 or snapshot.phase != "calm" or snapshot.fall != from:
		return ""
	var count: int = maxi(snapshot.last_fall - from + 1, 1)
	return str(TranslationServer.translate_plural("screen.calm.heavy_falls", "screen.calm.heavy_falls.many", count)).format({"count": count})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
