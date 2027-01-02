class_name RoughArea
extends MeshInstance3D
## A rough landing area, or several that overlap as one shape with one outline. A dozen circles over
## the outpost would only hide each other, and nobody could tell one from the next.
## An area fades in, and glides each time it narrows down. On the way it always holds the place where
## the slag lands, because each new area lies inside the one before.

const SHADER := preload("res://scenes/region/rough_area.gdshader")
const HIDDEN_SHADER := preload("res://scenes/region/land/rough_area_behind.gdshader")
## As many as the shader takes.
const MOST_PARTS := 32
## Between its dots, in metres.
const DOTS_APART := 3.0

## How long an area takes to show fully, in seconds. It plays on in a pause, as other effects do.
const FADE_TIME := 0.8
## How long it takes to narrow down, in seconds of the game. The next change comes after 5.
const GLIDE_TIME := 4.0

## How many pieces of slag land in it.
var pieces := 0

## The area of each zone: where it was, where it goes, from which step on, and what is drawn now.
var _glides: Dictionary[int, Dictionary] = {}
## What it is drawn on, in units of the map. Nothing outside shows.
var _drawn_on := Rect2()
var _materials: Array[ShaderMaterial] = []


## The zones of a snapshot to draw. Rough ones that overlap are one, with the zones in `parts` and
## an id below 0, which no zone has. `shown` is what is drawn of each until now, because areas that
## have just parted still overlap while they glide.
static func joined(zones: Array, shown: Dictionary[int, Dictionary] = {}) -> Array:
	var found: Array = zones.filter(func(zone: Dictionary) -> bool: return not zone.get("rough", false))
	var left: Array = zones.filter(func(zone: Dictionary) -> bool: return zone.get("rough", false))
	while not left.is_empty():
		var group: Array = [left.pop_front()]
		var next := 0
		while next < group.size():
			for other: Dictionary in left.duplicate():
				if group.size() < MOST_PARTS and _overlap(_drawn(group[next], shown), _drawn(other, shown)):
					group.append(other)
					left.erase(other)
			next += 1
		found.append(group[0] if group.size() == 1 else {"zone": -group[0].zone, "rough": true, "parts": group})
	return found


static func _drawn(zone: Dictionary, shown: Dictionary[int, Dictionary]) -> Dictionary:
	return shown[zone.zone].now if zone.zone in shown else zone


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


## `before` is what was drawn of each of these zones until now, from `shown`. Areas that it lacks fade in.
func _init(parts: Array, before: Dictionary[int, Dictionary] = {}) -> void:
	pieces = parts.size()
	var is_new: Array[float] = []
	for part: Dictionary in parts:
		var was: Dictionary = before.get(part.zone, {})
		is_new.append(1.0 if was.is_empty() else 0.0)
		_glides[part.zone] = was if not was.is_empty() else _still(part)
	_drawn_on = _around(parts).merge(_around(_glides.values().map(func(glide: Dictionary) -> Dictionary: return glide.now)))
	var middle := Ground.to_world(roundi(_drawn_on.get_center().x), roundi(_drawn_on.get_center().y))
	var half_width := maxf(_drawn_on.size.x, _drawn_on.size.y) / 2.0 / Ground.UNITS_PER_METRE
	position = middle
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("dots_apart", DOTS_APART)
	# So that the dots stay where they are when areas join or part.
	material.set_shader_parameter("dots_from", Vector2(middle.x, middle.z).posmod(DOTS_APART))
	material_override = material
	_materials.append(material)
	if Ground.land == null:
		var plane := PlaneMesh.new()
		plane.size = Vector2.ONE * 2.0 * half_width
		mesh = plane
	else:
		mesh = Ground.land.patch(middle, half_width, 0.0)
		var behind := ShaderMaterial.new()
		behind.shader = HIDDEN_SHADER
		material.next_pass = behind
		_materials.append(behind)
	_set_all("stripe_colour", Palette.shown(Palette.DANGER))
	_set_all("parts", parts.size())
	_set_all("drawn_to", half_width)
	_set_all("is_new", PackedFloat32Array(is_new))
	_set_all("shown", 1.0)
	if 1.0 in is_new:
		_set_all("shown", 0.0)
		ready.connect(_fade_in, CONNECT_ONE_SHOT)


func _fade_in() -> void:
	create_tween().tween_method(func(shown: float) -> void: _set_all("shown", shown), 0.0, 1.0, FADE_TIME)


func _set_all(setting: String, value: Variant) -> void:
	for material in _materials:
		material.set_shader_parameter(setting, value)


## Whether it can show these parts as it is. Otherwise it has to be made anew.
func fits(parts: Array) -> bool:
	return _glides.size() == parts.size() and parts.all(func(part: Dictionary) -> bool: return part.zone in _glides) \
			and _drawn_on.grow(1.0).encloses(_around(parts))


## Goes on gliding. Returns the middle for its words, in units of the map.
func follow(parts: Array, step: int, steps_per_second: int) -> Vector2:
	var ends := PackedVector4Array()
	var radii := PackedFloat32Array()
	var drawn: Array = []
	for part: Dictionary in parts:
		var glide := _glides[part.zone]
		if _from(glide.to) != _from(part) or _to(glide.to) != _to(part) or glide.to.radius != part.radius:
			# With less motion it jumps. So does an area that is not inside the last one, which would
			# leave out the place for a while.
			var at := _at(glide, step, steps_per_second)
			glide = _still(part) if Motion.reduced or not _holds(at, part) else {"from": at, "to": part, "since": step, "now": at}
			_glides[part.zone] = glide
		var now := _at(glide, step, steps_per_second)
		glide.now = now
		drawn.append(now)
		var from := (_from(now) - _drawn_on.get_center()) / Ground.UNITS_PER_METRE
		var to := (_to(now) - _drawn_on.get_center()) / Ground.UNITS_PER_METRE
		ends.append(Vector4(from.x, from.y, to.x, to.y))
		radii.append(now.radius / Ground.UNITS_PER_METRE)
	_set_all("ends", ends)
	_set_all("radii", radii)
	return heart(drawn)


## What is drawn of each zone, for the shape that takes its place.
func shown() -> Dictionary[int, Dictionary]:
	return _glides


static func _still(part: Dictionary) -> Dictionary:
	return {"from": part, "to": part, "since": 0, "now": part}


static func _at(glide: Dictionary, step: int, steps_per_second: int) -> Dictionary:
	var done := clampf(float(step - glide.since) / steps_per_second / GLIDE_TIME, 0.0, 1.0)
	if done == 1.0 or glide.from == glide.to:
		return glide.to
	var from := _from(glide.from).lerp(_from(glide.to), done)
	var to := _to(glide.from).lerp(_to(glide.to), done)
	return {"x": from.x, "y": from.y, "drifts_to": {"x": to.x, "y": to.y},
			"radius": lerpf(glide.from.radius, glide.to.radius, done)}


## Whether one area lies inside the other. Whole numbers may be off by a little.
static func _holds(outer: Dictionary, inner: Dictionary) -> bool:
	var room: float = outer.radius - inner.radius + 2.0
	return _from(outer).distance_to(_from(inner)) <= room and _to(outer).distance_to(_to(inner)) <= room


static func _around(parts: Array) -> Rect2:
	var around := Rect2(_from(parts[0]), Vector2.ZERO)
	for part: Dictionary in parts:
		for end: Vector2 in [_from(part), _to(part)]:
			around = around.merge(Rect2(end, Vector2.ZERO).grow(part.radius))
	return around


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
