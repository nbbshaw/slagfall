class_name SlagEffects
extends Node3D
## Test versions of slag landing, its crater and its cooling. Draws only what it is told.
##
## Impacts run in real time, so they look the same at every game speed and finish
## while paused. Motion.reduced shows the same facts without flashes, flying pieces or
## anything that spreads.

const MOST_CRATERS := 128
const MOST_PARTICLES := 200
const MOST_CHUNKS := 40
## The largest slag. Height and glare stop growing at LARGE, to keep landing zones whole
## and impacts that may not flash dim.
const HUGE := 4
const LARGE := 3
const DIM := 0.09
const SMOKE_SECONDS := 1.5
const STILL_SECONDS := 1.5
const HEATS := 4
## How wide the streak of an impact that may not flash is, compared to a bright one.
const DIM_STREAK := 0.25
## Closer to the camera than this, in metres, the bright parts of an impact are drawn smaller,
## so that they never cover more of the screen than they do from here.
const NEAR := 60.0
## Close to the ground, but above the pad and below the landing zones.
const RING_HEIGHT := 0.35
const CRATER_HEIGHT := 0.11
## The slag models are about this far from their middle to their edge.
const MODEL_RADIUS := 1.05

## Every shape made so far, by name, for the usual colours and the colour-blind friendly ones.
static var _shapes: Dictionary[bool, Dictionary] = {false: {}, true: {}}

var _craters := _many(_shape(&"crater"), MOST_CRATERS)
var _crater_count := 0
## The heat of each pile in the last snapshot, by id.
var _heats: Dictionary[int, int] = {}
## Which colours the piles were last drawn in.
var _friendly := Palette.colour_blind_friendly
## One of each for every step of heat, from cold to just landed.
var _lumps: Array[MultiMeshInstance3D] = []
var _puffs: Array[MultiMeshInstance3D] = []
var _impacts := Node3D.new()
## The sparks that are in the air now, if any.
var _sparks: CPUParticles3D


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


## Slag of size 1 to 4 has reached the ground. `reach` is its exact blast radius in metres,
## because players read the ring as the edge of the blast. 0 draws no ring.
func land(at: Vector3, size: int, reach: float) -> void:
	_add_crater(at, size)
	var bright := _may_flash()
	var impact := _new_impact(at, size, bright)
	if reach > 0.0:
		var ring := &"ring" if size <= LARGE else &"huge_ring"
		_add_ring(impact, ring if bright or Motion.reduced else StringName("dim_" + ring), reach)
	if Motion.reduced:
		_add_still_smoke(impact, size)
	elif bright:
		_add_flash(impact, &"flash", size)
		_add_smoke(impact, size)
		_add_sparks(impact, size)


## A working shield has burnt up slag that came down at `at`. It bursts where it meets
## the dome, and leaves nothing on the ground.
func stop(at: Vector3, size: int, shield_at: Vector3, shield_radius: float) -> void:
	var aside := Vector2(at.x - shield_at.x, at.z - shield_at.z).length()
	var height := sqrt(maxf(shield_radius * shield_radius - aside * aside, 0.0))
	var bright := _may_flash()
	var impact := _new_impact(at + Vector3.UP * height, size, bright)
	# The burst is as white as hot metal, so that it never hides some and then shows it again. Its
	# ring sweeps past at the height of the camera, so a bright one would add a flash of its own.
	# From nearby it is also thinner, because many of them together darken the pale puffs over
	# hot metal and then uncover them again.
	var ring := &"dim_shield_ring" if _nearness(impact) == 1.0 else &"thin_shield_ring"
	_add_ring(impact, &"shield_ring" if Motion.reduced else ring, 2.0 + 2.0 * size)
	if bright:
		_add_flash(impact, &"flash", size)
		_add_sparks(impact, size)


## Draws the snapshot's piles. Crust breaks off each one that is cooler than last time.
func show_piles(piles: Array) -> void:
	var places: Array[Array] = [[], [], [], []]
	for pile: Dictionary in piles:
		places[clampi(pile.heat, 0, HEATS - 1)].append(lump_place(pile))
	_drop_crust(piles)
	if _friendly != Palette.colour_blind_friendly:
		_friendly = Palette.colour_blind_friendly
		for heat in HEATS:
			_lumps[heat].multimesh.mesh = _slag_model(heat)
	for heat in HEATS:
		_place(_lumps[heat].multimesh, places[heat])
		if heat > 0:
			# Puffs all lean the same way, as if in one wind.
			_place(_puffs[heat].multimesh, places[heat].map(func(place: Transform3D) -> Transform3D:
				return Transform3D(Basis.from_scale(place.basis.get_scale()), place.origin)))


func _drop_crust(piles: Array) -> void:
	var heats: Dictionary[int, int] = {}
	for pile: Dictionary in piles:
		heats[pile.id] = pile.heat
		if not Motion.reduced and pile.heat < _heats.get(pile.id, 0):
			_add_crust(pile)
	_heats = heats


## Where a pile's model stands, how it is turned and how large it is.
static func lump_place(pile: Dictionary) -> Transform3D:
	var turn := Basis(Vector3.UP, pile.id * 2.4)
	return Transform3D(turn.scaled(Vector3.ONE * lump_radius(pile.size) / MODEL_RADIUS), Ground.to_world(pile.x, pile.y))


## The model of a pile at each step of heat.
func lump_meshes() -> Array[Mesh]:
	var meshes: Array[Mesh] = []
	for lump in _lumps:
		meshes.append(lump.multimesh.mesh)
	return meshes


## How wide a pile looks, in metres from its middle.
static func lump_radius(size: int) -> float:
	return 1.5 + 0.7 * size


## The crest of the crater's rim, in metres from its middle.
static func crater_radius(size: int) -> float:
	return 1.8 + 2.2 * size


func _add_crater(at: Vector3, size: int) -> void:
	# Only a small turn, because the painted light must keep coming from the sun.
	var turn := Basis(Vector3.UP, 0.4 * sin(_crater_count * 2.4)).scaled(
			Vector3(crater_radius(size), crater_radius(mini(size, LARGE)), crater_radius(size)))
	# With no room left, the oldest crater goes.
	_craters.multimesh.set_instance_transform(_crater_count % MOST_CRATERS, 
			Transform3D(turn, at + Vector3.UP * CRATER_HEIGHT))
	_crater_count += 1
	_craters.multimesh.visible_instance_count = mini(_crater_count, MOST_CRATERS)


## A bright impact is one flash. Any other shows only a dim ring, a thin dim streak and
## what stays on the ground. Those never brighten the screen and darken it again, so any
## number of them can land together. Smoke and flying pieces would: they cover white-hot
## metal for a moment.
func _may_flash() -> bool:
	return not Motion.reduced and FlashLimit.allow()


## Starts an impact with its streak, which both kinds of motion show.
func _new_impact(at: Vector3, size: int, bright: bool) -> Node3D:
	var impact := Node3D.new()
	impact.position = at
	_impacts.add_child(impact)
	var streak := _drawn(_shape(&"streak" if bright or Motion.reduced else &"dim_streak"))
	var width := 0.5 + 0.35 * size if bright else (0.5 + 0.35 * mini(size, LARGE)) * DIM_STREAK
	width *= _nearness(impact)
	streak.scale = Vector3(width, 1.0, width)
	impact.add_child(streak)
	var life := impact.create_tween()
	if Motion.reduced:
		life.tween_interval(STILL_SECONDS)
	else:
		# It thins out where it hangs.
		life.tween_property(streak, "scale", Vector3(0.01, 1.0, 0.01), 0.45).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_QUAD)
		life.tween_callback(streak.hide)
		life.tween_interval(SMOKE_SECONDS - 0.4)
	life.tween_callback(impact.queue_free)
	return impact


## How large to draw the bright parts of an impact, from 1 where the camera is far away.
func _nearness(impact: Node3D) -> float:
	var camera := get_viewport().get_camera_3d() if is_inside_tree() else null
	if camera == null or Motion.reduced:
		return 1.0
	return minf(camera.global_position.distance_to(impact.global_position) / NEAR, 1.0)


## Brightens and darkens once.
func _add_flash(impact: Node3D, shape: StringName, size: int) -> void:
	var ball := _drawn(_shape(shape))
	impact.add_child(ball)
	var full := Vector3.ONE * (1.5 + 2.2 * size) * _nearness(impact)
	var pulse := ball.create_tween()
	pulse.tween_property(ball, "scale", full, 0.08).from(full * 0.4)
	pulse.tween_property(ball, "scale", Vector3.ONE * 0.01, 0.25).set_ease(Tween.EASE_IN)
	pulse.tween_callback(ball.queue_free)


## Sweeps out once to `reach`, or stands there in reduced motion. Too thin to count as a flash.
func _add_ring(impact: Node3D, shape: StringName, reach: float) -> void:
	var ring := _drawn(_shape(shape))
	ring.position.y = RING_HEIGHT
	impact.add_child(ring)
	var full := Vector3(reach, 1.0, reach)
	if Motion.reduced:
		ring.scale = full
		return
	var sweep := ring.create_tween()
	sweep.tween_property(ring, "scale", full, 0.45).from(Vector3.ONE) \
			.set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_QUAD)
	sweep.tween_interval(0.25)
	sweep.tween_callback(ring.queue_free)


func _add_still_smoke(impact: Node3D, size: int) -> void:
	var puff := _drawn(_shape(&"puff"))
	puff.scale = Vector3.ONE * (0.8 + 0.8 * size)
	puff.position = Vector3(3.0 + 1.5 * size, 1.5 + size, 0.0)
	impact.add_child(puff)


## Rises from the crater's rim, to leave the hot metal in sight.
func _add_smoke(impact: Node3D, size: int) -> void:
	var smoke := _particles(&"puff", 3 + size, SMOKE_SECONDS)
	if smoke == null:
		return
	smoke.direction = Vector3.UP
	smoke.spread = 50.0
	smoke.initial_velocity_min = 3.0
	smoke.initial_velocity_max = 6.0
	smoke.damping_min = 3.0
	smoke.damping_max = 4.0
	smoke.gravity = Vector3.ZERO
	smoke.emission_shape = CPUParticles3D.EMISSION_SHAPE_RING
	smoke.emission_ring_axis = Vector3.UP
	smoke.emission_ring_height = 0.0
	smoke.emission_ring_radius = 1.2 * crater_radius(size)
	smoke.emission_ring_inner_radius = crater_radius(size)
	var near := _nearness(impact)
	smoke.scale_amount_min = (1.2 + 0.25 * size) * near
	smoke.scale_amount_max = (1.8 + 0.4 * size) * near
	var swell := Curve.new()
	swell.add_point(Vector2(0.0, 0.3))
	swell.add_point(Vector2(0.3, 1.0))
	swell.add_point(Vector2(1.0, 0.0))
	smoke.scale_amount_curve = swell
	impact.add_child(smoke)
	smoke.restart()


## Small, and from one impact at a time, because more of them brighten the screen again after
## the flash.
func _add_sparks(impact: Node3D, size: int) -> void:
	if is_instance_valid(_sparks) and not _sparks.is_queued_for_deletion():
		return
	var chunks := _particles(&"chunk", mini(10 + 8 * size, MOST_CHUNKS), 0.9)
	if chunks == null:
		return
	chunks.direction = Vector3.UP
	chunks.spread = 65.0
	chunks.initial_velocity_min = 8.0 + 2.0 * size
	chunks.initial_velocity_max = 14.0 + 5.0 * size
	chunks.gravity = Vector3.DOWN * 40.0
	var near := _nearness(impact)
	chunks.scale_amount_min = (0.3 + 0.05 * size) * near
	chunks.scale_amount_max = (0.5 + 0.1 * size) * near
	chunks.angle_max = 360.0
	chunks.color_ramp = _cooling_colours()
	impact.add_child(chunks)
	chunks.restart()
	_sparks = chunks


## Pieces of the hotter outside fall away, to draw the eye to what was lost.
func _add_crust(pile: Dictionary) -> void:
	var crust := _particles(&"chunk", 5 + 2 * pile.size, 0.7)
	if crust == null:
		return
	var radius := lump_radius(pile.size)
	crust.position = Ground.to_world(pile.x, pile.y) + Vector3.UP * radius
	crust.emission_shape = CPUParticles3D.EMISSION_SHAPE_SPHERE_SURFACE
	crust.emission_sphere_radius = radius
	crust.direction = Vector3.UP
	crust.spread = 80.0
	crust.initial_velocity_min = 5.0
	crust.initial_velocity_max = 9.0
	crust.gravity = Vector3.DOWN * 30.0
	# Small, because many piles that landed together also cool together.
	crust.scale_amount_min = 0.4
	crust.scale_amount_max = 0.7
	crust.angle_max = 360.0
	crust.color = Palette.slag(pile.heat + 1)
	_impacts.add_child(crust)
	crust.finished.connect(crust.queue_free)
	crust.restart()


## Pieces cool in the same steps as a pile, and never brighten again.
static func _cooling_colours() -> Gradient:
	var colours := Gradient.new()
	colours.interpolation_mode = Gradient.GRADIENT_INTERPOLATE_CONSTANT
	colours.offsets = [0.0, 0.2, 0.5, 0.75]
	colours.colors = [Palette.slag(3), Palette.slag(2), Palette.slag(1), Palette.ASH_DARK]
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
	var made := _shapes[Palette.colour_blind_friendly]
	if name not in made:
		match name:
			&"crater": made[name] = SlagShapes.crater()
			&"streak": made[name] = SlagShapes.streak(Palette.SLAG, Palette.slag(1))
			&"dim_streak": made[name] = SlagShapes.streak(dimmed(Palette.SLAG), dimmed(Palette.slag(1)))
			&"dim_ring": made[name] = SlagShapes.ring(dimmed(Palette.SLAG))
			&"dim_huge_ring": made[name] = SlagShapes.ring(dimmed(Palette.SLAG), 0.03 * LARGE / HUGE)
			&"dim_shield_ring": made[name] = SlagShapes.ring(dimmed(Palette.shown(Palette.SHIELD)))
			&"thin_shield_ring": made[name] = SlagShapes.ring(dimmed(Palette.shown(Palette.SHIELD)), 0.012)
			&"ring": made[name] = SlagShapes.ring(Palette.SLAG)
			# As wide on the ground as the ring of a large landing.
			&"huge_ring": made[name] = SlagShapes.ring(Palette.SLAG, 0.03 * LARGE / HUGE)
			&"shield_ring": made[name] = SlagShapes.ring(Palette.shown(Palette.SHIELD))
			&"puff": made[name] = SlagShapes.puff()
			&"chunk": made[name] = SlagShapes.chunk()
			&"flash": made[name] = SlagShapes.flash(Palette.SLAG_CORE)
	return made[name]


## The colour, no brighter than DIM. A flash is a change of 0.1 or more in brightness, so
## nothing in this colour can be part of one on darker ground.
static func dimmed(colour: Color) -> Color:
	var light := colour.srgb_to_linear()
	return (light * minf(DIM / light.get_luminance(), 1.0)).linear_to_srgb()


static func _slag_model(heat: int) -> Mesh:
	var model: Node = load("res://art/slag/lump_%d.glb" % heat).instantiate()
	var mesh: Mesh = model.find_children("*", "MeshInstance3D", true, false)[0].mesh
	model.free()
	if not Palette.colour_blind_friendly:
		return mesh
	# The model reads its colours from textures it shares with everything else, so give
	# a copy of it textures of its own. The copy keeps the shader, which costs the most memory.
	mesh = mesh.duplicate()
	var material: ShaderMaterial = mesh.surface_get_material(0).duplicate()
	for colours: StringName in [&"palette", &"glow"]:
		material.set_shader_parameter(colours, _friendly_texture(material.get_shader_parameter(colours)))
	mesh.surface_set_material(0, material)
	return mesh


static func _friendly_texture(texture: Texture2D) -> Texture2D:
	var image := texture.get_image()
	var changed: Dictionary[Color, Color] = {Palette.SLAG_COLD: Palette.slag(0), Palette.SLAG_DULL: Palette.slag(1)}
	for y in image.get_height():
		for x in image.get_width():
			var colour := image.get_pixel(x, y)
			for old in changed:
				if colour.is_equal_approx(old):
					image.set_pixel(x, y, changed[old])
	return ImageTexture.create_from_image(image)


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
