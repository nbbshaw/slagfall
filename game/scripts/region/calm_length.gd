class_name CalmLength
## Says why this calm is shorter or longer than the player may expect, from `calm` in the
## snapshot. Gives only the strongest reason, because there is little room.


static func words(snapshot: Dictionary) -> String:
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


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
