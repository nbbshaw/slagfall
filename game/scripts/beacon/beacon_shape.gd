class_name BeaconShape
extends Node3D
## A plain mast with a lamp, or one that is only planned. Dots lead to it from every landing
## zone it would call, and a ring shows how far the slag it calls can do harm. With Looks.models,
## one that stands shows its finished model instead of the mast.

const HEIGHT := 7.0
## Keeps it clear of the flat ground and of landing zones, in metres.
const BASE := 0.45
## Between two dots of a trail, in metres.
const DOTS_APART := 3.5
const MODEL := "res://art/defences/beacon.glb"

## How far a planned one calls slag, in the simulation's units. 0 for one that stands.
var reach := 0
var label := MapLabel.new("", HEIGHT + 2.0)

var _parts := Node3D.new()
var _cross := Node3D.new()
var _reach_ring: MeshInstance3D
var _blast_ring: MeshInstance3D
## How far the ring was drawn, from where to where, and in which colour.
var _blast_drawn := []
var _trail := MultiMeshInstance3D.new()
## What the trail was last drawn for.
var _trail_for := []


func _init(calls_from := 0) -> void:
	reach = calls_from
	if reach == 0 and Looks.models:
		var model := FinishedModel.new()
		model.show_model(MODEL)
		_parts.add_child(model)
		label.position.y = model.height() + 2.0
	else:
		_add_mast(reach == 0)
	_add_cross()
	if reach > 0:
		var far := reach / Ground.UNITS_PER_METRE
		_reach_ring = LandMarking.ring(far - 0.5, far, Palette.LAMP)
		_reach_ring.position.y = BASE
		add_child(_reach_ring)
	var dot := SphereMesh.new()
	dot.radius = 1.0
	dot.height = 2.0
	dot.radial_segments = 6
	dot.rings = 3
	var drawn := Shapes.shape(dot, Palette.LAMP)
	_trail.multimesh = MultiMesh.new()
	_trail.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_trail.multimesh.mesh = drawn.mesh
	drawn.free()
	# The dots have places of their own on the map.
	_trail.top_level = true
	for part: Node3D in [_parts, _cross, label, _trail]:
		add_child(part)


func _add_mast(is_standing: bool) -> void:
	var mast := CylinderMesh.new()
	mast.top_radius = 0.35
	mast.bottom_radius = 0.9
	mast.height = HEIGHT
	mast.radial_segments = 6
	var lamp := SphereMesh.new()
	lamp.radius = 1.1
	lamp.height = 2.2
	lamp.radial_segments = 8
	lamp.rings = 4
	var pole := Shapes.shape(mast, Palette.HULL if is_standing else Color(Palette.HULL_LIGHT, 0.55), is_standing)
	pole.position.y = HEIGHT / 2.0
	var light := Shapes.shape(lamp, Palette.LAMP)
	light.position.y = HEIGHT
	_parts.add_child(pole)
	_parts.add_child(light)


## Takes `standing` from the snapshot, or the answer to `beacon_spot`. `from` holds the places
## of the landing zones that it calls. `blast` is how far to draw the harm, or 0 for not at all.
func show_call(beacon: Dictionary, from: Array[Vector2i], blast: int, words: String) -> void:
	position = Ground.to_world(beacon.x, beacon.y)
	label.text = words
	# These words decide the most, so they go as far as they need to be read.
	label.hides_others = not words.is_empty()
	_show_blast(blast, beacon)
	_show_trail(Vector2i(beacon.x, beacon.y), from)


## What stands on the ground and throws a shadow.
func solid() -> Node3D:
	return _parts


## Whether a planned beacon may stand here. A cross says that it may not.
func show_allowed(allowed: bool) -> void:
	_parts.visible = allowed
	_cross.visible = not allowed


func _show_blast(blast: int, beacon: Dictionary) -> void:
	var colour := Palette.shown(Palette.DANGER)
	# Only in a gale, which carries the slag on from here.
	var strip := [beacon.x, beacon.y, beacon.drifts_to] if beacon.has("drifts_to") else []
	if _blast_drawn == [blast, colour, strip]:
		return
	_blast_drawn = [blast, colour, strip]
	if _blast_ring != null:
		_blast_ring.queue_free()
		_blast_ring = null
	if blast > 0:
		var far := blast / Ground.UNITS_PER_METRE
		if strip.is_empty():
			_blast_ring = LandMarking.ring(far - 0.8, far, colour)
		else:
			var to := Ground.to_world(beacon.drifts_to.x, beacon.drifts_to.y)
			_blast_ring = ZoneRing.new(position, to, far, 1.2 / far, true)
			_blast_ring.position = ZoneRing.middle(position, to) - position
		_blast_ring.position.y += BASE
		add_child(_blast_ring)


func _show_trail(to: Vector2i, from: Array[Vector2i]) -> void:
	if _trail_for == [to, from]:
		return
	_trail_for = [to, from.duplicate()]
	var end := Ground.to_world(to.x, to.y)
	var dots: Array[Transform3D] = []
	for one in from:
		var start := Ground.to_world(one.x, one.y)
		var count := int(start.distance_to(end) / DOTS_APART)
		for index in count:
			var part := float(index) / count
			var at := start.lerp(end, part)
			at.y = BASE + (0.0 if Ground.land == null else Ground.land.height_at(at.x, at.z))
			# They grow towards the beacon, so that still dots also say which way.
			dots.append(Transform3D(Basis.from_scale(Vector3.ONE * lerpf(0.4, 1.2, part)), at))
	_trail.multimesh.instance_count = dots.size()
	for index in dots.size():
		_trail.multimesh.set_instance_transform(index, dots[index])


func _add_cross() -> void:
	for side: float in [-1.0, 1.0]:
		var bar := BoxMesh.new()
		bar.size = Vector3(7.0, 0.3, 0.8)
		var drawn := Shapes.shape(bar, Palette.ASH_DARK)
		drawn.rotation.y = side * PI / 4.0
		drawn.position.y = BASE + 0.3
		_cross.add_child(drawn)
	_cross.hide()
