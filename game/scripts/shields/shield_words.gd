class_name ShieldWords
## What the game says about a place for a shield.


## `place` is what NewShieldFeature works out for it.
static func about(place: Dictionary) -> String:
	var words := _tr("shields.covers_outpost" if place.covers_pad else "shields.misses_outpost")
	if place.buildings == 0:
		return words
	return words + " " + TranslationServer.translate_plural("shields.covers_buildings", "shields.covers_buildings.many",
			place.buildings).format({"count": place.buildings})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
