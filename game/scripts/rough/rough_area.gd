class_name RoughArea
extends MeshInstance3D
## Rough landing areas that overlap, as one shape with one outline. A dozen circles over the outpost
## would only hide each other, and nobody could tell one from the next.

const SHADER := preload("res://scenes/region/rough_area.gdshader")
const HIDDEN_SHADER := preload("res://scenes/region/land/rough_area_behind.gdshader")
## As many as the shader takes.
const MOST_PARTS := 32

## How many pieces of slag land in it.
var pieces := 0


## The zones of a snapshot to draw. Rough ones that overlap are one, with the zones in `parts` and
## an id below 0, which no zone has.
static func joined(zones: Array) -> Array:
	var found: Array = zones.filter(func(zone: Dictionary) -> bool: return not zone.get("rough", false))
	var left: Array = zones.filter(func(zone: Dictionary) -> bool: return zone.get("rough", false))
	while not left.is_empty():
		var group: Array = [left.pop_front()]
		var next := 0
		while next < group.size():
			for other: Dictionary in left.duplicate():
				if group.size() < MOST_PARTS and _overlap(group[next], other):
					group.append(other)
					left.erase(other)
			next += 1
		found.append(group[0] if group.size() == 1 else {"zone": -group[0].zone, "rough": true, "parts": group})
	return found


static func _overlap(one: Dictionary, other: Dictionary) -> bool:
	var nearest := Geometry2D.get_closest_points_between_segments(_from(one), _to(one), _from(other), _to(other))
	return nearest[0].distance_to(nearest[1]) < one.radius + other.radius


static func _from(zone: Dictionary) -> Vector2:
	return Vector2(zone.x, zone.y)


static func _to(zone: Dictionary) -> Vector2:
	return Vector2(zone.drifts_to.x, zone.drifts_to.y) if zone.has("drifts_to") else _from(zone)


## The largest size that slag may turn out to have, from the one that is likely, as in the words for
## a single area.
static func may_reach(likely: int) -> int:
	return likely + 1 if likely in [1, 2] else mini(likely, FallForecast.HUGE)


## What the map says of all of them. `largest` is the largest size that is likely, or 0 if nobody
## knows. `in_one_line` is for where there is no room for more.
static func words(count: int, largest: int, in_one_line := false) -> String:
	if largest == 0:
		if in_one_line:
			return TranslationServer.translate("rough.zone.unknown.short")
		return str(TranslationServer.translate("rough.joined.unknown")).format({"count": count})
	var says := TranslationServer.translate("rough.joined.short" if in_one_line else "rough.joined")
	return str(says).format(
			{"count": count, "size": TranslationServer.translate("rough.size.%d" % may_reach(largest))})


func _init(parts: Array) -> void:
	pieces = parts.size()
	var around := Rect2(_from(parts[0]), Vector2.ZERO)
	for part: Dictionary in parts:
		for end: Vector2 in [_from(part), _to(part)]:
			around = around.merge(Rect2(end, Vector2.ZERO).grow(part.radius))
	var middle := Ground.to_world(roundi(around.get_center().x), roundi(around.get_center().y))
	var half_width := maxf(around.size.x, around.size.y) / 2.0 / Ground.UNITS_PER_METRE
	position = middle
	var ends := PackedVector4Array()
	var radii := PackedFloat32Array()
	for part: Dictionary in parts:
		var from := (_from(part) - around.get_center()) / Ground.UNITS_PER_METRE
		var to := (_to(part) - around.get_center()) / Ground.UNITS_PER_METRE
		ends.append(Vector4(from.x, from.y, to.x, to.y))
		radii.append(part.radius / Ground.UNITS_PER_METRE)
	var material := ShaderMaterial.new()
	material.shader = SHADER
	var settings := {"stripe_colour": Palette.shown(Palette.DANGER), "ends": ends, "radii": radii,
			"parts": parts.size(), "drawn_to": half_width}
	for setting: String in settings:
		material.set_shader_parameter(setting, settings[setting])
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("dots_apart", ZoneRing.DOTS_APART)
	material_override = material
	if Ground.land == null:
		var plane := PlaneMesh.new()
		plane.size = Vector2.ONE * 2.0 * half_width
		mesh = plane
		return
	mesh = Ground.land.patch(middle, half_width, 0.0)
	var behind := ShaderMaterial.new()
	behind.shader = HIDDEN_SHADER
	for setting: String in settings:
		behind.set_shader_parameter(setting, settings[setting])
	material.next_pass = behind


## Where its words go: the middle of the part that is closest to the middle of the whole.
static func heart(parts: Array) -> Vector2:
	var sum := Vector2.ZERO
	for part: Dictionary in parts:
		sum += (_from(part) + _to(part)) / 2.0
	var middle := sum / parts.size()
	var best := _from(parts[0])
	for part: Dictionary in parts:
		var place := (_from(part) + _to(part)) / 2.0
		if place.distance_to(middle) < best.distance_to(middle):
			best = place
	return best
