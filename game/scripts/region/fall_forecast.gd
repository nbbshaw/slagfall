class_name FallForecast
## Says what the next fall brings, while the simulation tells. It only does so in the trial of
## showers and hammer falls: see "Kinds of fall" in crates/sim/FORMATS.md.

const HUGE := 4


## One or two sentences, or nothing.
static func words(snapshot: Dictionary) -> String:
	var fall: Dictionary = snapshot.get("next_fall", {})
	if fall.is_empty():
		return ""
	var key: String = "screen.forecast." + fall.kind
	var all := _tr_n(key, key + ".many", fall.pieces).format({"total": fall.total_size, "pieces": fall.pieces})
	var more := ""
	if hides_a_huge_one(snapshot):
		more = "hidden_breaks" if _breaks_full_shield(snapshot) else "hidden"
	elif huge_one_is_down(snapshot):
		more = "hidden_is_down"
	elif _has_huge(snapshot) and _breaks_full_shield(snapshot):
		more = "huge_breaks"
	if not more.is_empty():
		all += " " + _tr("screen.forecast." + more)
	# What is about to land matters more than the fall after it.
	if fall.get("then", "ordinary") != "ordinary" and not snapshot.phase in ["warning", "fall"]:
		all += " " + _tr("screen.forecast.then." + fall.then)
	return all


## Whether one piece is huge, looks small, and is still to come down.
static func hides_a_huge_one(snapshot: Dictionary) -> bool:
	return snapshot.get("next_fall", {}).get("hidden_size", 0) > 0


## Whether the huge piece of a shower has come down. A beacon can call it, and can join others
## into one just as large, so while such a piece is still falling, this says no.
static func huge_one_is_down(snapshot: Dictionary) -> bool:
	return (snapshot.get("next_fall", {}).get("kind") == "shower" and not hides_a_huge_one(snapshot)
			and not snapshot.zones.any(func(zone: Dictionary) -> bool: return zone.likely_size >= HUGE))


## The largest that the slag of a zone may turn out to be, as far as the player can know.
static func worst_size(zone: Dictionary, snapshot: Dictionary) -> int:
	if is_certain(zone) or not hides_a_huge_one(snapshot):
		return zone.likely_size
	return maxi(zone.likely_size, snapshot.next_fall.hidden_size)


## How far slag of that size hurts crews, from where it lands.
static func worst_blast(zone: Dictionary, snapshot: Dictionary) -> int:
	return zone.blast_radius * worst_size(zone, snapshot) / zone.likely_size


## Whether the place and the size of a landing zone are beyond doubt, as once a beacon called it.
static func is_certain(zone: Dictionary) -> bool:
	return zone.radius == 0 and not zone.has("drifts_to")


## The place nearest to `at` that a gale may carry the middle of a landing zone to. Without one,
## that is always the middle itself. All in the simulation's units.
static func nearest(zone: Dictionary, at: Vector2) -> Vector2:
	var from := Vector2(zone.x, zone.y)
	if not zone.has("drifts_to"):
		return from
	return Geometry2D.get_closest_point_to_segment(at, from, Vector2(zone.drifts_to.x, zone.drifts_to.y))


## Whether nobody can tell the size, as in a dust storm. The zone then shows the worst case.
static func is_unknown(zone: Dictionary) -> bool:
	return zone.get("size_unknown", false)


static func _has_huge(snapshot: Dictionary) -> bool:
	var fall: Dictionary = snapshot.next_fall
	# So much slag in so few pieces cannot do without one.
	return (fall.total_size > (HUGE - 1) * fall.pieces
			or snapshot.zones.any(func(zone: Dictionary) -> bool: return zone.likely_size >= HUGE and not is_unknown(zone)))


## Whether no shield would hold, with the parts that they have.
static func _breaks_full_shield(snapshot: Dictionary) -> bool:
	return not snapshot.shields.is_empty() and snapshot.shields.all(func(shield: Dictionary) -> bool:
		return HUGE * UpgradeParts.shield_damage(snapshot, shield.id) >= shield.max_health)


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)


static func _tr_n(key: String, many: String, count: int) -> String:
	return TranslationServer.translate_plural(key, many, count)
