class_name RegionView
extends Node3D
## Draws the simulation's snapshot and events in plain shapes. Decides nothing.

const ZONE_SHADER := preload("res://scenes/zone.gdshader")
const SIZE_NAMES: Dictionary[int, String] = {1: "Small", 2: "Medium", 3: "Large"}
## Heights that keep flat shapes from flickering into each other.
const CRATER_HEIGHT := 0.05
const ZONE_HEIGHT := 0.1
const FLASH_HEIGHT := 0.15

var _crews: Dictionary[int, CrewShape] = {}
var _zones: Dictionary[int, Node3D] = {}
var _craters := Node3D.new()
var _chosen := 0
var _step := -1
var _part_step := 0.0


func _ready() -> void:
	add_child(_craters)


## Draws moving things part of the way, from 0 to 1, between the last two steps.
func draw(part_step: float) -> void:
	_part_step = part_step
	for crew: CrewShape in _crews.values():
		crew.draw(part_step)


## Forgets everything drawn, for a new run.
func clear() -> void:
	for node: Node in _crews.values() + _zones.values() + _craters.get_children():
		node.queue_free()
	_step = -1
	_crews.clear()
	_zones.clear()


func show_snapshot(snapshot: Dictionary) -> void:
	# The same step comes twice when an order is given while paused.
	var moved: bool = snapshot.step != _step
	_step = snapshot.step
	var seen: Array[int] = []
	for crew: Dictionary in snapshot.crews:
		seen.append(crew.id)
		_show_crew(crew, moved)
	_drop_missing(_crews, seen)
	seen.clear()
	for zone: Dictionary in snapshot.zones:
		seen.append(zone.zone)
		if zone.zone not in _zones:
			_add_zone(zone)
	_drop_missing(_zones, seen)


## Lights the ring under one crew. 0 lights none.
func choose_crew(id: int) -> void:
	_chosen = id
	for crew in _crews:
		_crews[crew].ring.visible = crew == id


func crew_position(id: int) -> Vector3:
	return _crews[id].body.position


## Answers an event with something to see.
func show_event(event: Dictionary) -> void:
	match event.type:
		"crew_ordered":
			_flash(Ground.to_world(event.x, event.y), 3.0, Palette.HULL_LIGHT)
		"crew_arrived":
			_flash(Ground.to_world(event.x, event.y), 4.0, Palette.LAMP)
		"slag_landed":
			_land_slag(Ground.to_world(event.x, event.y), event.size)


func _show_crew(crew: Dictionary, moved: bool) -> void:
	var at := Ground.to_world(crew.x, crew.y)
	var drawn: CrewShape = _crews.get(crew.id)
	if drawn == null:
		drawn = CrewShape.new(crew.id)
		drawn.from = at
		drawn.to = at
		drawn.ring.visible = crew.id == _chosen
		add_child(drawn)
		_crews[crew.id] = drawn
	if moved:
		drawn.from = drawn.to
	drawn.to = at
	drawn.target = Ground.to_world(crew.target_x, crew.target_y)
	drawn.draw(_part_step)


func _add_zone(zone: Dictionary) -> void:
	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * 2.0 * zone.radius / Ground.UNITS_PER_METRE
	var material := ShaderMaterial.new()
	material.shader = ZONE_SHADER
	material.set_shader_parameter("stripe_colour", Palette.DANGER)
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("thickness", 0.12 * zone.likely_size)
	plane.material = material
	var drawn := MeshInstance3D.new()
	drawn.mesh = plane
	drawn.position = Ground.to_world(zone.x, zone.y) + Vector3.UP * ZONE_HEIGHT
	drawn.add_child(MapLabel.new(SIZE_NAMES.get(int(zone.likely_size), "Huge"), 1.0))
	add_child(drawn)
	_zones[zone.zone] = drawn


func _land_slag(at: Vector3, size: int) -> void:
	var crater := CylinderMesh.new()
	crater.top_radius = 2.0 * size
	crater.bottom_radius = crater.top_radius
	crater.height = 0.02
	var scorch := Shapes.shape(crater, Palette.ASH_DARK)
	scorch.position = at + Vector3.UP * CRATER_HEIGHT
	_craters.add_child(scorch)

	var ball := SphereMesh.new()
	ball.radius = 2.0 * size
	ball.height = ball.radius * 2.0
	var burst := Shapes.shape(ball, Palette.SLAG_CORE)
	burst.position = at
	add_child(burst)
	var tween := burst.create_tween()
	tween.tween_property(burst, "scale", Vector3.ONE * 1.6, 0.15).from(Vector3.ONE * 0.3)
	tween.tween_property(burst, "scale", Vector3.ONE * 0.01, 0.6).set_ease(Tween.EASE_IN)
	tween.tween_callback(burst.queue_free)
	_flash(at, 8.0 * size, Palette.SLAG)


## A ring that spreads out and disappears.
func _flash(at: Vector3, radius: float, colour: Color) -> void:
	var ring := Shapes.shape(Shapes.ring_mesh(0.85, 1.0), colour)
	ring.position = at + Vector3.UP * FLASH_HEIGHT
	add_child(ring)
	var tween := ring.create_tween()
	tween.tween_property(ring, "scale", Vector3(radius, 1.0, radius), 0.5).from(Vector3(0.5, 1.0, 0.5))
	tween.parallel().tween_property(ring, "transparency", 1.0, 0.5)
	tween.tween_callback(ring.queue_free)


func _drop_missing(drawn: Dictionary, seen: Array[int]) -> void:
	for id: int in drawn.keys():
		if id not in seen:
			drawn[id].queue_free()
			drawn.erase(id)
