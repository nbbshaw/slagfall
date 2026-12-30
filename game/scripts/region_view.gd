class_name RegionView
extends Node3D
## Draws the simulation's snapshot and events in plain shapes. Decides nothing.

const ZONE_SHADER := preload("res://scenes/zone.gdshader")
const SIZE_NAMES: Dictionary[int, String] = {1: "Small", 2: "Medium", 3: "Large"}
## Heights that keep flat shapes from flickering into each other.
const CRATER_HEIGHT := 0.05
## The colour of a pile at each step of heat, from cold to just landed.
const HEAT_COLOURS: Array[Color] = [Palette.RUST, Palette.SLAG_DULL, Palette.SLAG, Palette.SLAG_CORE]
## The pad is sunk into the ground, so that landing zones show on top of it.
const PAD_HEIGHT := 0.1
const ZONE_HEIGHT := 0.25
const FLASH_HEIGHT := 0.35
## How long a glow stays after the last repair, which comes once a second at normal speed.
const GLOW_SECONDS := 1.6

var _crews: Dictionary[int, CrewShape] = {}
var _shields: Dictionary[int, ShieldShape] = {}
var _piles: Dictionary[int, MeshInstance3D] = {}
var _zones: Dictionary[int, Node3D] = {}
var _craters := Node3D.new()
var _pad: MeshInstance3D
var _pad_label: MapLabel
var _step := -1
var _part_step := 0.0
## Balls and rings that brighten and fade. FlashLimit allows each one.
var _flashes := Node3D.new()
## Steady rings where crews repair, by simulation position.
var _glows: Dictionary[Vector2i, MeshInstance3D] = {}


func _ready() -> void:
	add_child(_craters)
	add_child(_flashes)


## Draws moving things part of the way, from 0 to 1, between the last two steps.
func draw(part_step: float) -> void:
	_part_step = part_step
	for crew: CrewShape in _crews.values():
		crew.draw(part_step)


## Forgets everything drawn, for a new run.
func clear() -> void:
	var drawn: Array = _crews.values() + _shields.values() + _piles.values() + _zones.values()
	drawn += _craters.get_children() + _flashes.get_children() + _glows.values()
	if _pad != null:
		drawn.append(_pad)
	for node: Node in drawn:
		node.queue_free()
	_pad = null
	_step = -1
	_crews.clear()
	_shields.clear()
	_piles.clear()
	_zones.clear()
	_glows.clear()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	# The same step comes twice when an order is given while paused.
	var moved: bool = snapshot.step != _step
	_step = snapshot.step
	_show_pad(snapshot.pad)
	_match(_crews, snapshot.crews, "id", func(crew: Dictionary) -> Node3D: return CrewShape.new(crew))
	for crew: Dictionary in snapshot.crews:
		_crews[crew.id].update(crew, moved)
		_crews[crew.id].draw(_part_step)
	_match(_shields, snapshot.shields, "id", func(shield: Dictionary) -> Node3D: return ShieldShape.new(shield))
	for shield: Dictionary in snapshot.shields:
		_shields[shield.id].update(shield, _step, steps_per_second)
	_match(_piles, snapshot.piles, "id", _new_pile)
	for pile: Dictionary in snapshot.piles:
		_show_pile(pile)
	_match(_zones, snapshot.zones, "zone", _new_zone)


## Lights the ring under what is chosen. 0 means none.
func choose(crew: int, shield: int) -> void:
	for id in _crews:
		_crews[id].ring.visible = id == crew
	for id in _shields:
		_shields[id].ring.visible = id == shield


## Answers an event with something to see.
func show_event(event: Dictionary) -> void:
	if not (event.has("x") and event.has("y")):
		return
	var at := Ground.to_world(event.x, event.y)
	match event.type:
		"crew_ordered":
			_flash(at, 3.0, Palette.HULL_LIGHT, "On the way")
		"crew_arrived":
			_flash(at, 4.0, Palette.LAMP, "Arrived")
		"crew_recovered":
			_say(at, "Recovered", Palette.LAMP)
		"crew_awaits_treatment":
			_say(at, "Needs treatment", Palette.DANGER)
		"crew_hurt":
			_say(at, "-%d" % event.damage, Palette.DANGER)
			_flash(at, 5.0, Palette.DANGER)
		"pad_damaged":
			_say(at, "Pad -%d" % event.damage, Palette.DANGER)
			_flash(at, 14.0, Palette.DANGER)
		"pad_repaired", "shield_repaired":
			_glow(Vector2i(event.x, event.y))
		"metal_gathered":
			if event.rare_metal > 0:
				_say(at, "+%d rare" % event.rare_metal, Palette.SLAG_CORE)
			elif event.metal > 0:
				_say(at, "+%d" % event.metal, Palette.HULL_LIGHT)
		"slag_landed":
			_land_slag(at, event.size)
		"slag_cooled":
			var state := "Cooler" if event.heat > 0 else "Cold"
			_say(at, "%s: -%d rare" % [state, event.rare_metal_lost] if event.rare_metal_lost > 0 else state,
					Palette.HULL_LIGHT)
		"shield_placed":
			_flash(at, 16.0, Palette.SHIELD, "Shield placed")
		"shield_ready":
			_flash(at, 16.0, Palette.SHIELD, "Shield ready")
		"pad_saved", "crew_saved":
			_say(at, "Saved", Palette.SHIELD)
			_flash(at, 6.0, Palette.SHIELD)
		"shield_held":
			_burst(at, event.size, Palette.SHIELD)
			_say(at, "Stopped", Palette.SHIELD)
		"shield_failed":
			_say(at, "Shield broke", Palette.DANGER)
			_flash(at, 16.0, Palette.DANGER)


func _show_pad(pad: Dictionary) -> void:
	if _pad == null:
		var slab := CylinderMesh.new()
		slab.top_radius = pad.radius / Ground.UNITS_PER_METRE
		slab.bottom_radius = slab.top_radius
		slab.height = 0.6
		_pad = Shapes.shape(slab, Palette.HULL, true)
		_pad.position = Ground.to_world(pad.x, pad.y) + Vector3.UP * (PAD_HEIGHT - slab.height / 2.0)
		_pad_label = MapLabel.new("", 1.0)
		_pad.add_child(_pad_label)
		add_child(_pad)
	_pad_label.text = "Pad %d" % pad.health


func _new_pile(pile: Dictionary) -> MeshInstance3D:
	var lump := SphereMesh.new()
	lump.radial_segments = 6
	lump.rings = 2
	lump.radius = 1.5 + 0.7 * pile.size
	lump.height = lump.radius * 1.4
	var drawn := Shapes.shape(lump, Palette.RUST, true)
	drawn.position = Ground.to_world(pile.x, pile.y)
	drawn.add_child(MapLabel.new("", 5.0))
	return drawn


## Hot slag glows and says how much rare metal is left, and other metal how much there is. Its colour drops a step each time it cools.
func _show_pile(pile: Dictionary) -> void:
	var drawn := _piles[pile.id]
	var material: StandardMaterial3D = (drawn.mesh as PrimitiveMesh).material
	material.albedo_color = HEAT_COLOURS[clampi(pile.heat, 0, 3)]
	(drawn.get_child(0) as MapLabel).text = (
			"%d rare" % pile.rare_metal if pile.rare_metal > 0 else "%d metal" % pile.metal)


func _new_zone(zone: Dictionary) -> Node3D:
	var drawn := _zone_ring(zone.radius / Ground.UNITS_PER_METRE, 0.12 * zone.likely_size, false)
	drawn.position = Ground.to_world(zone.x, zone.y) + Vector3.UP * ZONE_HEIGHT
	drawn.add_child(MapLabel.new(SIZE_NAMES.get(int(zone.likely_size), "Huge"), 1.0))
	# How far from the ring's centre a crew is usually hurt.
	var reach: float = (zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE
	drawn.add_child(_zone_ring(reach, 1.2 / reach, true))
	return drawn


func _zone_ring(radius: float, thickness: float, dashed: bool) -> MeshInstance3D:
	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * 2.0 * radius
	var material := ShaderMaterial.new()
	material.shader = ZONE_SHADER
	material.set_shader_parameter("stripe_colour", Palette.DANGER)
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("thickness", thickness)
	material.set_shader_parameter("dashed", dashed)
	plane.material = material
	var drawn := MeshInstance3D.new()
	drawn.mesh = plane
	return drawn


func _land_slag(at: Vector3, size: int) -> void:
	var crater := CylinderMesh.new()
	crater.top_radius = 2.0 * size
	crater.bottom_radius = crater.top_radius
	crater.height = 0.02
	var scorch := Shapes.shape(crater, Palette.ASH_DARK)
	scorch.position = at + Vector3.UP * CRATER_HEIGHT
	_craters.add_child(scorch)

	_burst(at, size, Palette.SLAG_CORE, "Impact")


## A bright ball. Shows `instead`, if there is any, when there have been too many flashes.
func _burst(at: Vector3, size: int, colour: Color, instead := "") -> void:
	if not _may_flash(at, colour, instead):
		return
	var ball := SphereMesh.new()
	ball.radius = 2.0 * size
	ball.height = ball.radius * 2.0
	ball.radial_segments = 16
	ball.rings = 8
	var burst := Shapes.shape(ball, colour)
	burst.position = at
	_flashes.add_child(burst)
	var tween := burst.create_tween()
	tween.tween_property(burst, "scale", Vector3.ONE * 1.6, 0.15).from(Vector3.ONE * 0.3)
	tween.tween_property(burst, "scale", Vector3.ONE * 0.01, 0.6).set_ease(Tween.EASE_IN)
	tween.tween_callback(burst.queue_free)


## Words that rise from a place and disappear.
func _say(at: Vector3, text: String, colour: Color) -> void:
	var words := MapLabel.new(text, 0.0)
	words.modulate = colour
	words.position = at + Vector3.UP * 6.0
	add_child(words)
	var tween := words.create_tween()
	tween.tween_property(words, "position:y", 14.0, 1.2)
	tween.tween_callback(words.queue_free)


## A ring that spreads out and disappears. Shows `instead`, if there is any, when there have
## been too many flashes.
func _flash(at: Vector3, radius: float, colour: Color, instead := "") -> void:
	if not _may_flash(at, colour, instead):
		return
	var ring := Shapes.shape(Shapes.ring_mesh(0.85, 1.0), colour)
	ring.position = at + Vector3.UP * FLASH_HEIGHT
	_flashes.add_child(ring)
	var tween := ring.create_tween()
	tween.tween_property(ring, "scale", Vector3(radius, 1.0, radius), 0.5).from(Vector3(0.5, 1.0, 0.5))
	tween.parallel().tween_property(ring, "transparency", 1.0, 0.5)
	tween.tween_callback(ring.queue_free)


func _may_flash(at: Vector3, colour: Color, instead: String) -> bool:
	if FlashLimit.allow():
		return true
	if not instead.is_empty():
		_say(at, instead, colour)
	return false


## A ring that keeps the same brightness for as long as repairs go on, so it never flashes.
func _glow(place: Vector2i) -> void:
	var ring: MeshInstance3D = _glows.get(place)
	if ring == null:
		ring = Shapes.shape(Shapes.ring_mesh(4.25, 5.0), Palette.LAMP)
		ring.position = Ground.to_world(place.x, place.y) + Vector3.UP * FLASH_HEIGHT
		ring.transparency = 1.0
		_glows[place] = ring
		add_child(ring)
	if ring.has_meta("tween"):
		(ring.get_meta("tween") as Tween).kill()
	var tween := ring.create_tween()
	ring.set_meta("tween", tween)
	tween.tween_property(ring, "transparency", 0.0, 0.5)
	tween.tween_interval(GLOW_SECONDS)
	tween.tween_property(ring, "transparency", 1.0, 0.5)
	tween.tween_callback(func() -> void:
		_glows.erase(place)
		ring.queue_free())


## Makes a shape for each new thing, and removes those of things that are gone.
func _match(drawn: Dictionary, things: Array, key: String, make: Callable) -> void:
	var seen := {}
	for thing: Dictionary in things:
		seen[thing[key]] = true
		if thing[key] not in drawn:
			drawn[thing[key]] = make.call(thing)
			add_child(drawn[thing[key]])
	for id: int in drawn.keys():
		if id not in seen:
			drawn[id].queue_free()
			drawn.erase(id)
