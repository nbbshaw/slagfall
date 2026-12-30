class_name RegionView
extends Node3D
## Draws the simulation's snapshot and events in plain shapes. Decides nothing.

## Loaded when first drawn, so that it takes no memory while Looks.models is off.
const PAD_MODEL := "res://art/crews/landing_pad_low.glb"
## How far the pad model reaches from its middle, in metres.
const PAD_MODEL_RADIUS := 10.0
const ZONE_SHADER := preload("res://scenes/region/zone.gdshader")
const HIDDEN_ZONE_SHADER := preload("res://scenes/region/land/zone_behind.gdshader")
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
var _pad: Node3D
var _pad_label: MapLabel
var _step := -1
var _crew_chosen := false
var _part_step := 0.0
## Balls and rings that brighten and fade. FlashLimit allows each one.
var _flashes := Node3D.new()
## Steady rings where crews repair, by simulation position.
var _glows: Dictionary[Vector2i, MeshInstance3D] = {}
## Draws landings, craters and piles instead of the plain shapes. Null while Looks.models is off.
var _slag: SlagEffects
## How far slag of size 1 does harm, in metres. Every size does harm that many times as far.
var _blast_per_size := 0.0


func _ready() -> void:
	add_child(_craters)
	add_child(_flashes)
	# Made with the map, because loading its models at the first landing would be felt.
	if Looks.models:
		_slag = SlagEffects.new()
		add_child(_slag)


## Draws moving things part of the way, from 0 to 1, between the last two steps.
func draw(part_step: float) -> void:
	_part_step = part_step
	for crew: CrewShape in _crews.values():
		crew.draw(part_step)
	_spread_labels()


## Keeps the words that a player decides by from covering each other. Crews outside the pad
## are left out, because their numbers would push the others about as they walk.
func _spread_labels() -> void:
	var camera := get_viewport().get_camera_3d()
	if camera == null or _pad == null:
		return
	var labels: Array = _crews.values().filter(func(crew: CrewShape) -> bool: return crew.sheltered).map(
			func(crew: CrewShape) -> MapLabel: return crew.number)
	labels += _shields.values().map(func(shield: ShieldShape) -> MapLabel: return shield.label)
	labels.append(_pad_label)
	labels += _zones.values().map(func(zone: Node) -> Node: return zone.get_child(0))
	labels += _piles.values().map(func(pile: Node) -> Node: return pile.get_child(0)).filter(
			func(label: Node) -> bool: return not label.get_meta("metal_only", true))
	MapLabel.spread(labels, camera)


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
	if _slag != null:
		_slag.clear()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	# The same step comes twice when an order is given while paused.
	var moved: bool = snapshot.step != _step
	_step = snapshot.step
	_show_pad(snapshot.pad)
	_match(_crews, snapshot.crews, "id", func(crew: Dictionary) -> Node3D: return CrewShape.new(crew))
	for crew: Dictionary in snapshot.crews:
		_crews[crew.id].update(crew, moved)
		_crews[crew.id].fit(UpgradeParts.on(snapshot, "crew", crew.id))
		_crews[crew.id].draw(_part_step)
	_match(_shields, snapshot.shields, "id", func(shield: Dictionary) -> Node3D: return ShieldShape.new(shield))
	for shield: Dictionary in snapshot.shields:
		_shields[shield.id].update(shield, _step, steps_per_second)
		_shields[shield.id].fit(UpgradeParts.on(snapshot, "shield", shield.id))
	_match(_piles, snapshot.piles, "id", _new_pile)
	for pile: Dictionary in snapshot.piles:
		_show_pile(pile)
	if _slag != null:
		_slag.show_piles(snapshot.piles)
	_match(_zones, snapshot.zones, "zone", _new_zone)
	for zone: Dictionary in snapshot.zones:
		_blast_per_size = zone.blast_radius / Ground.UNITS_PER_METRE / zone.likely_size


## The part of a crew that moves, for hanging things on it. Null when the crew is not drawn.
func crew_body(id: int) -> Node3D:
	return _crews[id].body if id in _crews else null


## Lights the ring under what is chosen. 0 means none.
func choose(crew: int, shield: int) -> void:
	_crew_chosen = crew != 0
	for label: MapLabel in _amounts():
		label.visible = _crew_chosen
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
			_flash(at, 3.0, Palette.HULL_LIGHT, tr("screen.map.on_the_way"))
		"crew_arrived":
			_flash(at, 4.0, Palette.LAMP, tr("screen.map.arrived"))
		"crew_recovered":
			_say(at, tr("screen.map.recovered"), Palette.LAMP)
		"crew_awaits_treatment":
			_say(at, tr("screen.map.needs_treatment"), Palette.DANGER)
		"crew_hurt":
			_say(at, "-%d" % event.damage, Palette.DANGER)
			_flash(at, 5.0, Palette.DANGER)
		"pad_damaged":
			_say(at, tr("screen.map.pad_hurt").format({"damage": event.damage}), Palette.DANGER)
			_flash(at, 14.0, Palette.DANGER)
		"pad_repaired", "shield_repaired":
			_glow(Vector2i(event.x, event.y))
		"metal_gathered":
			if event.rare_metal > 0:
				_say(at, tr("screen.map.rare_gained").format({"count": event.rare_metal}), Palette.SLAG_CORE)
			elif event.metal > 0:
				_say(at, "+%d" % event.metal, Palette.HULL_LIGHT)
		"slag_landed":
			_land_slag(at, event.size)
		"slag_cooled":
			var key := "screen.map.cooler" if event.heat > 0 else "screen.map.cold"
			if event.rare_metal_lost > 0:
				key += "_with_loss"
			_say(at, tr(key).format({"count": event.rare_metal_lost}), Palette.HULL_LIGHT)
		"shield_placed":
			_flash(at, 16.0, Palette.SHIELD, tr("screen.map.shield_placed"))
		"shield_ready":
			_flash(at, 16.0, Palette.SHIELD, tr("screen.map.shield_ready"))
		"pad_saved", "crew_saved":
			_say(at, tr("screen.map.saved"), Palette.SHIELD)
			_flash(at, 6.0, Palette.SHIELD)
		"shield_held":
			var shield: ShieldShape = _shields.get(event.shield)
			if _slag != null and shield != null:
				_slag.stop(at, event.size, shield.position, shield.radius)
			else:
				_burst(at, event.size, Palette.SHIELD)
			_say(at, tr("screen.map.stopped"), Palette.SHIELD)
		"shield_failed":
			_say(at, tr("screen.map.shield_broke"), Palette.DANGER)
			_flash(at, 16.0, Palette.DANGER)
		"shield_took_blast":
			# The slag has landed beside the shield, so this is no burst and does not say "Stopped".
			# Its words go above the shield's own, clear of "Saved" on a pad in its middle.
			var above: float = _shields[event.shield].label.home.y + 50.0 if event.shield in _shields else 50.0
			if event.health > 0:
				_say(at, tr("screen.map.shield_paid").format({"damage": event.damage}), Palette.SHIELD, above)
			else:
				_say(at, tr("screen.map.shield_broke"), Palette.DANGER, above)
				_flash(at, 16.0, Palette.DANGER)


func _show_pad(pad: Dictionary) -> void:
	if _pad == null:
		_pad = Node3D.new()
		_pad.position = Ground.to_world(pad.x, pad.y)
		var radius: float = pad.radius / Ground.UNITS_PER_METRE
		if Ground.land != null:
			# The landing site is not quite level. The pad stands on its highest part, and on a
			# base that fills the gap where the ground falls away.
			_pad.position.y = Ground.land.highest_around(_pad.position, radius)
			var base := _new_slab(radius, 3.0)
			base.position.y = -1.51
			_pad.add_child(base)
		_pad.add_child(_new_pad(radius))
		_pad_label = MapLabel.new("", 0.8)
		# Below the middle, clear of a shield on the pad and of the crews in it.
		_pad_label.home.y = -40.0
		_pad.add_child(_pad_label)
		add_child(_pad)
	_pad_label.text = tr("screen.map.pad").format({"health": pad.health})


func _new_pad(radius: float) -> Node3D:
	if Looks.models:
		var model: Node3D = (load(PAD_MODEL) as PackedScene).instantiate()
		model.scale = Vector3(radius / PAD_MODEL_RADIUS, 1.0, radius / PAD_MODEL_RADIUS)
		return model
	var drawn := _new_slab(radius, 0.6)
	drawn.position.y = PAD_HEIGHT - 0.3
	return drawn


func _new_slab(radius: float, height: float) -> MeshInstance3D:
	var slab := CylinderMesh.new()
	slab.top_radius = radius
	slab.bottom_radius = radius
	slab.height = height
	return Shapes.shape(slab, Palette.HULL, true)


func _new_pile(pile: Dictionary) -> MeshInstance3D:
	if _slag != null:
		# Only the words. SlagEffects draws the pile.
		var words := MeshInstance3D.new()
		words.position = Ground.to_world(pile.x, pile.y)
		words.add_child(MapLabel.new("", 0.0, true))
		# In front of the pile, so that its colour and puffs stay in sight.
		words.get_child(0).position.z = SlagEffects.lump_radius(pile.size) + 3.0
		return words
	var lump := SphereMesh.new()
	lump.radial_segments = 6
	lump.rings = 2
	lump.radius = 1.5 + 0.7 * pile.size
	lump.height = lump.radius * 1.4
	var drawn := Shapes.shape(lump, Palette.RUST, true)
	drawn.position = Ground.to_world(pile.x, pile.y)
	drawn.add_child(MapLabel.new("", 5.0, true))
	return drawn


## Hot slag glows and says how much rare metal is left, and other metal how much there is. Its colour drops a step each time it cools.
func _show_pile(pile: Dictionary) -> void:
	var drawn := _piles[pile.id]
	if drawn.mesh != null:
		var material: StandardMaterial3D = (drawn.mesh as PrimitiveMesh).material
		material.albedo_color = HEAT_COLOURS[clampi(pile.heat, 0, 3)]
	var label: MapLabel = drawn.get_child(0)
	# Ordinary metal is always there, so its amount shows only while a crew waits for an order.
	label.set_meta("metal_only", pile.rare_metal == 0)
	label.visible = pile.rare_metal > 0 or _crew_chosen
	label.text = (
			tr("screen.map.rare").format({"count": pile.rare_metal}) if pile.rare_metal > 0
			else tr("screen.map.metal").format({"count": pile.metal}))


## The labels of piles that hold only ordinary metal.
func _amounts() -> Array:
	return _piles.values().map(func(pile: Node) -> Node: return pile.get_child(0)).filter(
			func(label: Node) -> bool: return label.get_meta("metal_only", true))


func _new_zone(zone: Dictionary) -> Node3D:
	var at := Ground.to_world(zone.x, zone.y)
	var drawn := _zone_ring(at, zone.radius / Ground.UNITS_PER_METRE, 0.12 * zone.likely_size, false)
	drawn.position = at + Vector3.UP * ZONE_HEIGHT
	var words := MapLabel.new(tr("screen.map.size.%d" % zone.likely_size), 1.0)
	drawn.add_child(words)
	# How far from the ring's centre a crew is usually hurt.
	var reach: float = (zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE
	drawn.add_child(_zone_ring(at, reach, 1.2 / reach, true))
	return drawn


func _zone_ring(at: Vector3, radius: float, thickness: float, dashed: bool) -> MeshInstance3D:
	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * 2.0 * radius
	var material := ShaderMaterial.new()
	material.shader = ZONE_SHADER
	material.set_shader_parameter("stripe_colour", Palette.DANGER)
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("thickness", thickness)
	material.set_shader_parameter("dashed", dashed)
	material.set_shader_parameter("speed", 0.0 if Motion.reduced else 0.5)
	plane.material = material
	var drawn := MeshInstance3D.new()
	drawn.mesh = plane
	if Ground.land != null:
		drawn.mesh = Ground.land.patch(at, radius, 0.0)
		drawn.material_override = material
		var behind := ShaderMaterial.new()
		behind.shader = HIDDEN_ZONE_SHADER
		for name: String in ["stripe_colour", "thickness", "dashed"]:
			behind.set_shader_parameter(name, material.get_shader_parameter(name))
		material.next_pass = behind
	return drawn


func _land_slag(at: Vector3, size: int) -> void:
	if _slag != null:
		_slag.land(at, size, _blast_per_size * size)
		return
	if Ground.land != null:
		var mark := LandMarking.new(0.0, 2.0 * size, Palette.ASH_DARK, LandMarking.DISC_LIFT)
		mark.position = at
		_craters.add_child(mark)
		_burst(at, size, Palette.SLAG_CORE, tr("screen.map.impact"))
		return
	var crater := CylinderMesh.new()
	crater.top_radius = 2.0 * size
	crater.bottom_radius = crater.top_radius
	crater.height = 0.02
	var scorch := Shapes.shape(crater, Palette.ASH_DARK)
	scorch.position = at + Vector3.UP * CRATER_HEIGHT
	_craters.add_child(scorch)

	_burst(at, size, Palette.SLAG_CORE, tr("screen.map.impact"))


## A bright ball. Shows `instead`, if there is any, when there have been too many flashes.
func _burst(at: Vector3, size: int, colour: Color, instead := "") -> void:
	if Motion.reduced:
		_flash(at, 4.0 * size, colour, instead)
		return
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
func _say(at: Vector3, text: String, colour: Color, above := 0.0) -> void:
	var words := MapLabel.new(text, 0.0)
	words.home.y = above
	words.modulate = colour
	words.position = at + Vector3.UP * 6.0
	add_child(words)
	var tween := words.create_tween()
	if Motion.reduced:
		tween.tween_interval(1.2)
	else:
		tween.tween_property(words, "position:y", at.y + 14.0, 1.2)
	tween.tween_callback(words.queue_free)


## A ring that spreads out and disappears. Shows `instead`, if there is any, when there have
## been too many flashes.
func _flash(at: Vector3, radius: float, colour: Color, instead := "") -> void:
	if not _may_flash(at, colour, instead):
		return
	var ring := LandMarking.ring(0.85, 1.0, colour)
	ring.position = at + Vector3.UP * FLASH_HEIGHT
	_flashes.add_child(ring)
	var tween := ring.create_tween()
	ring.scale = Vector3(radius, 1.0, radius)
	if not Motion.reduced:
		tween.tween_property(ring, "scale", ring.scale, 0.5).from(Vector3(0.5, 1.0, 0.5))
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
		ring = LandMarking.ring(4.25, 5.0, Palette.LAMP)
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
