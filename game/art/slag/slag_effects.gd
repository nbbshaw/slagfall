class_name SlagEffects
extends Node3D
## Test versions of slag landing, its crater and its cooling. Draws only what it is told.
##
## Impacts run in real time, so they look the same at every game speed and finish
## while paused.

## Shows the same facts without flashes, flying pieces or anything that spreads.
var reduced_motion := false

const MOST_CRATERS := 128
const MOST_PARTICLES := 200
const SMOKE_SECONDS := 1.5
const STILL_SECONDS := 1.5
const HEATS := 4
## Close to the ground, but above the pad and below the landing zones.
const RING_HEIGHT := 0.35
## The slag models are about this far from their middle to their edge.
const MODEL_RADIUS := 1.04

static var _shapes: Dictionary[StringName, Mesh] = {}

var _craters := _many(_shape(&"crater"), MOST_CRATERS)
var _crater_count := 0
## One of each for every step of heat, from cold to just landed.
var _lumps: Array[MultiMeshInstance3D] = []
var _puffs: Array[MultiMeshInstance3D] = []
var _impacts := Node3D.new()


func _ready() -> void:
	add_child(_craters)
	add_child(_impacts)
	for heat in HEATS:
		_lumps.append(_many(_slag_model(heat), 0))
		add_child(_lumps[heat])
		_puffs.append(_many(SlagShapes.heat_puffs(heat), 0) if heat > 0 else null)
		if heat > 0:
			add_child(_puffs[heat])


## Forgets everything drawn, for a new run.
func clear() -> void:
	for impact in _impacts.get_children():
		impact.free()
	_crater_count = 0
	_craters.multimesh.visible_instance_count = 0
	show_piles([])


## Slag of size 1 to 3 has reached the ground. `reach` is how far it did harm, in metres.
func land(at: Vector3, size: int, reach: float) -> void:
	_add_crater(at, size)
	var impact := _new_impact(at, size)
	if reduced_motion:
		_add_still_smoke(impact, size)
		return
	if FlashLimit.allow():
		_add_flash(impact, size)
	_add_ring(impact, reach)
	_add_smoke(impact, size)
	_add_chunks(impact, size)


## Draws the snapshot's piles.
func show_piles(piles: Array) -> void:
	var places: Array[Array] = [[], [], [], []]
	for pile: Dictionary in piles:
		var turn := Basis(Vector3.UP, pile.id * 2.4)
		var scaled := turn.scaled(Vector3.ONE * lump_radius(pile.size) / MODEL_RADIUS)
		places[clampi(pile.heat, 0, HEATS - 1)].append(Transform3D(scaled, Ground.to_world(pile.x, pile.y)))
	for heat in HEATS:
		_place(_lumps[heat].multimesh, places[heat])
		if heat > 0:
			# Puffs all lean the same way, as if in one wind.
			_place(_puffs[heat].multimesh, places[heat].map(func(place: Transform3D) -> Transform3D:
				return Transform3D(Basis.from_scale(place.basis.get_scale()), place.origin)))


## How wide a pile looks, in metres from its middle.
static func lump_radius(size: int) -> float:
	return 1.5 + 0.7 * size


## The crest of the crater's rim, in metres from its middle.
static func crater_radius(size: int) -> float:
	return 1.8 + 2.2 * size


func _add_crater(at: Vector3, size: int) -> void:
	var turn := Basis(Vector3.UP, _crater_count * 2.4).scaled(Vector3.ONE * crater_radius(size))
	# With no room left, the oldest crater goes.
	_craters.multimesh.set_instance_transform(_crater_count % MOST_CRATERS, Transform3D(turn, at))
	_crater_count += 1
	_craters.multimesh.visible_instance_count = mini(_crater_count, MOST_CRATERS)


## Starts an impact with its streak, which both kinds of motion show.
func _new_impact(at: Vector3, size: int) -> Node3D:
	var impact := Node3D.new()
	impact.position = at
	_impacts.add_child(impact)
	var streak := _drawn(_shape(&"streak"))
	var width := 0.5 + 0.35 * size
	streak.scale = Vector3(width, 1.0, width)
	impact.add_child(streak)
	var life := impact.create_tween()
	if reduced_motion:
		life.tween_interval(STILL_SECONDS)
	else:
		# It thins out where it hangs.
		life.tween_property(streak, "scale", Vector3(0.01, 1.0, 0.01), 0.45).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_QUAD)
		life.tween_callback(streak.hide)
		life.tween_interval(SMOKE_SECONDS - 0.4)
	life.tween_callback(impact.queue_free)
	return impact


## Brightens and darkens once.
func _add_flash(impact: Node3D, size: int) -> void:
	var ball := _drawn(_shape(&"flash"))
	impact.add_child(ball)
	var full := Vector3.ONE * (1.5 + 2.2 * size)
	var pulse := ball.create_tween()
	pulse.tween_property(ball, "scale", full, 0.08).from(full * 0.4)
	pulse.tween_property(ball, "scale", Vector3.ONE * 0.01, 0.25).set_ease(Tween.EASE_IN)
	pulse.tween_callback(ball.queue_free)


## Sweeps out once to where the blast did harm. Too thin to count as a flash.
func _add_ring(impact: Node3D, reach: float) -> void:
	var ring := _drawn(_shape(&"ring"))
	ring.position.y = RING_HEIGHT
	impact.add_child(ring)
	var sweep := ring.create_tween()
	sweep.tween_property(ring, "scale", Vector3(reach, 1.0, reach), 0.45).from(Vector3(1.0, 1.0, 1.0)) \
			.set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_QUAD)
	sweep.tween_interval(0.15)
	sweep.tween_callback(ring.queue_free)


func _add_still_smoke(impact: Node3D, size: int) -> void:
	var puff := _drawn(_shape(&"puff"))
	puff.scale = Vector3.ONE * (0.8 + 0.8 * size)
	puff.position = Vector3(3.0 + 1.5 * size, 1.5 + size, 0.0)
	impact.add_child(puff)


func _add_smoke(impact: Node3D, size: int) -> void:
	var smoke := _particles(&"puff", 3 + size, SMOKE_SECONDS)
	if smoke == null:
		return
	smoke.direction = Vector3.UP
	smoke.spread = 50.0
	smoke.initial_velocity_min = 4.0 + 1.5 * size
	smoke.initial_velocity_max = 6.0 + 3.0 * size
	smoke.damping_min = 3.0
	smoke.damping_max = 4.0
	smoke.gravity = Vector3.ZERO
	smoke.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE
	smoke.emission_sphere_radius = 1.0 + 0.6 * size
	smoke.scale_amount_min = 1.2 + 0.5 * size
	smoke.scale_amount_max = 1.8 + 0.8 * size
	var swell := Curve.new()
	swell.add_point(Vector2(0.0, 0.3))
	swell.add_point(Vector2(0.3, 1.0))
	swell.add_point(Vector2(1.0, 0.0))
	smoke.scale_amount_curve = swell
	impact.add_child(smoke)
	smoke.restart()


func _add_chunks(impact: Node3D, size: int) -> void:
	var chunks := _particles(&"chunk", 10 + 8 * size, 0.9)
	if chunks == null:
		return
	chunks.direction = Vector3.UP
	chunks.spread = 65.0
	chunks.initial_velocity_min = 8.0 + 2.0 * size
	chunks.initial_velocity_max = 14.0 + 5.0 * size
	chunks.gravity = Vector3.DOWN * 40.0
	chunks.scale_amount_min = 0.5 + 0.1 * size
	chunks.scale_amount_max = 0.9 + 0.3 * size
	chunks.angle_max = 360.0
	chunks.color_ramp = _cooling_colours()
	impact.add_child(chunks)
	chunks.restart()


## Pieces cool in the same steps as a pile, and never brighten again.
static func _cooling_colours() -> Gradient:
	var colours := Gradient.new()
	colours.interpolation_mode = Gradient.GRADIENT_INTERPOLATE_CONSTANT
	colours.offsets = [0.0, 0.2, 0.5, 0.75]
	colours.colors = [Palette.SLAG_CORE, Palette.SLAG, Palette.SLAG_DULL, Palette.ASH_DARK]
	return colours


## One burst of particles, or null when the screen already has as many as phones allow.
func _particles(shape: StringName, wanted: int, seconds: float) -> CPUParticles3D:
	var alive := 0
	for burst in _impacts.find_children("*", "CPUParticles3D", true, false):
		if burst.emitting:
			alive += burst.amount
	var amount := mini(wanted, MOST_PARTICLES - alive)
	if amount <= 0:
		return null
	var burst := CPUParticles3D.new()
	burst.mesh = _shape(shape)
	burst.amount = amount
	burst.lifetime = seconds
	burst.one_shot = true
	burst.explosiveness = 1.0
	burst.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return burst


static func _shape(name: StringName) -> Mesh:
	if name not in _shapes:
		match name:
			&"crater": _shapes[name] = SlagShapes.crater()
			&"streak": _shapes[name] = SlagShapes.streak()
			&"ring": _shapes[name] = SlagShapes.ring()
			&"puff": _shapes[name] = SlagShapes.puff()
			&"chunk": _shapes[name] = SlagShapes.chunk()
			&"flash": _shapes[name] = SlagShapes.flash()
	return _shapes[name]


static func _slag_model(heat: int) -> Mesh:
	var model: Node = load("res://art/kenney/slag_heat_%d.glb" % heat).instantiate()
	var mesh: Mesh = model.find_children("*", "MeshInstance3D", true, false)[0].mesh
	model.free()
	return mesh


static func _drawn(mesh: Mesh) -> MeshInstance3D:
	var drawn := MeshInstance3D.new()
	drawn.mesh = mesh
	drawn.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return drawn


## Draws one mesh in many places at the cost of one.
static func _many(mesh: Mesh, room: int) -> MultiMeshInstance3D:
	var drawn := MultiMeshInstance3D.new()
	drawn.multimesh = MultiMesh.new()
	drawn.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	drawn.multimesh.mesh = mesh
	drawn.multimesh.instance_count = room
	drawn.multimesh.visible_instance_count = 0
	return drawn


static func _place(mesh: MultiMesh, places: Array) -> void:
	if mesh.instance_count < places.size():
		mesh.instance_count = places.size() + 16
	mesh.visible_instance_count = places.size()
	for index in places.size():
		mesh.set_instance_transform(index, places[index])
