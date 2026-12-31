class_name BeaconWords
## What the game says about the slag beacon, in whole sentences.


## What a beacon does at a place: `standing` from the snapshot, or the answer to `beacon_spot`.
## `known` says whether the landing zones of the next fall are forecast already. A danger to the
## pad comes first, because large text can push the end out of view.
static func about(beacon: Dictionary, known: bool, pad: Dictionary) -> String:
	if beacon.get("refused") != null:
		return PlacingFeature.refusal(beacon.refused)
	if beacon.takes.is_empty():
		return _tr("beacon.takes_nothing" if known else "beacon.not_known_yet")
	var key := "beacon.takes" if beacon.size == beacon.largest_size else "beacon.takes_unsure"
	var words := TranslationServer.translate_plural(key, key + ".many", beacon.takes.size()).format(
			{"count": beacon.takes.size(), "size": beacon.size, "largest": beacon.largest_size})
	if beacon.would_hurt_pad:
		return _tr("beacon.would_hurt_pad") + "\n" + words
	# The simulation counts the shields as they are now, but other slag may break them first.
	# A gale may carry the slag closer to the pad than the beacon is.
	var middle := Vector2(pad.x, pad.y)
	var reaches: bool = FallForecast.nearest(beacon, middle).distance_to(middle) <= beacon.largest_blast_radius + pad.radius
	return _tr("beacon.only_shield") + "\n" + words if reaches else words


## The same in a few words, for the map.
static func on_map(beacon: Dictionary) -> String:
	if beacon.get("refused") != null or beacon.takes.is_empty():
		return ""
	var words := _tr("screen.map.size.certain" if beacon.size == beacon.largest_size else "beacon.map.unsure").format(
			{"size": beacon.size, "largest": beacon.largest_size})
	return words + "\n" + _tr("beacon.map.hurts_pad") if beacon.would_hurt_pad else words


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
