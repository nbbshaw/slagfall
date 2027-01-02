class_name BeaconWords
## What the game says about the slag beacon, in whole sentences.


## What a beacon does at a place: `standing` from the snapshot, or the answer to `beacon_spot`.
## A danger to the pad comes first, because large text can push the end out of view.
static func about(beacon: Dictionary, snapshot: Dictionary) -> String:
	if beacon.get("refused") != null:
		return PlacingFeature.refusal(beacon.refused)
	if not calls_any(beacon):
		# Only the warning brings the forecast.
		var nothing := why_nothing(beacon, snapshot) if snapshot.phase == "warning" else _tr("beacon.not_known_yet")
		return nothing + " " + _tr("beacon.nest_helps") if _is_just_off_a_nest(beacon, snapshot) else nothing
	var key := "beacon.takes" if beacon.size == beacon.largest_size else "beacon.takes_unsure"
	var words := TranslationServer.translate_plural(key, key + ".many", beacon.takes.size()).format(
			{"count": beacon.takes.size(), "size": beacon.size, "largest": beacon.largest_size})
	if beacon.has("may_take"):
		words = _gamble(beacon)
	if beacon.would_hurt_pad:
		return _tr("beacon.would_hurt_pad") + "\n" + words
	# The simulation counts the shields as they are now, but other slag may break them first.
	# A gale may carry the slag closer to the pad than the beacon is.
	var pad: Dictionary = snapshot.pad
	var middle := Vector2(pad.x, pad.y)
	var reaches: bool = FallForecast.nearest(beacon, middle).distance_to(middle) <= beacon.largest_blast_radius + pad.radius
	return _tr("beacon.only_shield") + "\n" + words if reaches else words


## What it is sure to call while landing zones are only rough areas, and how good the chance of more is.
static func _gamble(beacon: Dictionary) -> String:
	var more := _likely_more(beacon)
	var words := {"count": beacon.takes.size(), "more": more, "size": beacon.size, "largest": beacon.largest_size}
	if beacon.takes.is_empty():
		return _tr("beacon.small_chance").format(words) if more == 0 \
				else TranslationServer.translate_plural("beacon.likely", "beacon.likely.many", more).format(words)
	var sure := TranslationServer.translate_plural("beacon.sure", "beacon.sure.many", beacon.takes.size()).format(words)
	return sure if beacon.may_take_percent == 0 else sure + " " + _tr("beacon.maybe_more" if more == 0 else "beacon.likely_more").format(words)


## How many more pieces than `takes` it calls on average, to the nearest whole one.
static func _likely_more(beacon: Dictionary) -> int:
	return roundi(beacon.may_take_percent / 100.0)


## Whether it calls slag, or may do so. While landing zones are only rough areas, nobody can tell yet
## whether some of them are in reach.
static func calls_any(beacon: Dictionary) -> bool:
	return not beacon.takes.is_empty() or beacon.has("may_take")


## Why a beacon calls none of the slag that is forecast: all of it is too far away, or what is near is
## too large for it.
static func why_nothing(beacon: Dictionary, snapshot: Dictionary) -> String:
	if beacon.has("may_take"):
		return _tr("beacon.just_missed")
	var nearest := {}
	var least := INF
	for zone: Dictionary in snapshot.zones:
		var distance := Vector2(zone.x - beacon.x, zone.y - beacon.y).length()
		if distance < least:
			least = distance
			nearest = zone
	if nearest.is_empty():
		return _tr("beacon.takes_nothing")
	if least > beacon.reach:
		var metres := ceili((least - beacon.reach) / Ground.UNITS_PER_METRE)
		var key := "beacon.too_far.rough" if nearest.get("rough", false) else "beacon.too_far"
		return TranslationServer.translate_plural(key, key + ".many", metres).format({"metres": metres})
	return _tr("beacon.unknown_size" if FallForecast.is_unknown(nearest) else "beacon.too_large").format(
			{"size": nearest.likely_size, "hold": snapshot.beacon.hold})


## Asks to move a beacon that stands where it will call nothing. It takes the place of the words
## that say why the game stands still, so it says that too.
static func reminder(beacon: Dictionary, snapshot: Dictionary) -> String:
	var is_near: bool = snapshot.zones.any(func(zone: Dictionary) -> bool: return (
			Vector2(zone.x - beacon.x, zone.y - beacon.y).length() <= beacon.reach))
	var key := "beacon.move_it.large" if is_near else "beacon.move_it"
	return _tr(key + ".paused" if AccessOptions.pause_at_warning else key)


## What the upgrade for every beacon does.
static func magnet(part: Dictionary, snapshot: Dictionary) -> String:
	var metres := func(reach: int) -> int: return roundi(reach / Ground.UNITS_PER_METRE)
	return _tr("beacon.magnet").format({"metres": metres.call(part.reach), "now": metres.call(snapshot.beacon.reach)})


## Whether a nest of the hive is near, but not near enough to pull slag in together with the beacon.
static func _is_just_off_a_nest(beacon: Dictionary, snapshot: Dictionary) -> bool:
	if beacon.reach > snapshot.beacon.reach:
		return false
	return snapshot.get("hive", {}).get("nests", []).any(func(nest: Dictionary) -> bool: return (
			nest.health > 0 and Vector2(nest.x - beacon.x, nest.y - beacon.y).length() <= beacon.reach))


## The same in a few words, for the map.
static func on_map(beacon: Dictionary) -> String:
	if beacon.get("refused") != null or not calls_any(beacon):
		return ""
	var words := _tr("screen.map.size.certain" if beacon.size == beacon.largest_size else "beacon.map.unsure").format(
			{"size": beacon.size, "largest": beacon.largest_size})
	if beacon.takes.is_empty():
		words = _tr("beacon.map.small_chance" if _likely_more(beacon) == 0 else "beacon.map.may_take").format({"largest": beacon.largest_size})
	return words + "\n" + _tr("beacon.map.hurts_pad") if beacon.would_hurt_pad else words


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
