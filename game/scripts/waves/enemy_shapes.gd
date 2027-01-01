class_name EnemyShapes
extends Node3D
## Draws every enemy of a wave, its health, its hits and its wreck. There can be 40 at once, so
## each kind of shape is one MultiMesh.

## Used when finished models are on. The first one that is there is taken.
const MODELS: Array[String] = ["res://art/machines/marcher.glb", "res://art/machines/sentry.glb"]
const WRECKS: Array[String] = ["res://art/machines/marcher_dark.glb", "res://art/machines/sentry_dark.glb"]
const BAR_SHADER := preload("res://scenes/waves/health_bar.gdshader")
const BAR_HEIGHT := 4.4
## How far apart enemies stand at the pad, in metres. The simulation lets them share a place.
const APART := 4.4
## How fast one goes to its place at the pad, in metres a second.
const TO_PLACE := 8.0
## How far it leans from side to side as it walks, in radians.
const SWAY := 0.05
const HIT_SECONDS := 0.3
## Everyone hits at the same moment, but not all lines may come and go at once.
const HIT_SPREAD := 0.7
const HIT_WIDTH := 0.22
const HIT_HEIGHT := 1.4
## A gun that is loaded with powder has a wider line with a dark edge.
const STRONG_HIT := 2.0
const EDGE := 0.12
const WRECK_SECONDS := 4.0
const SINK_SECONDS := 0.6
const WRECK_DEPTH := 2.0

## Where each enemy stands, by a name for each. Without its swaying, which its shadow leaves out.
var places: Dictionary[String, Transform3D] = {}

var _bodies := _many()
var _rings := _many()
var _bars := _many(true)
var _hits_by_enemies := _many()
var _hits_by_crews := _many()
var _hit_edges := _many()
var _wrecks := _many()

var _pad := Vector3.ZERO
var _pad_radius := 10.0
## By id: where each was and is, `slot` at the pad or -1, and where it was last drawn.
var _enemies: Dictionary[int, Dictionary] = {}
## By who hits: from, to, starts, by_enemy. Times are in seconds since the start of the game.
var _hits: Dictionary[String, Dictionary] = {}
## Each has a place and when it goes.
var _wrecked: Array[Dictionary] = []
var _now := 0.0
var _part_step := -1.0
var _settling := false
var _made_with := []


func _ready() -> void:
	for part: MultiMeshInstance3D in [_bodies, _rings, _bars, _hits_by_enemies, _hits_by_crews, _hit_edges, _wrecks]:
		add_child(part)
	_make_shapes()
	set_process(false)


func clear() -> void:
	_enemies.clear()
	_hits.clear()
	_wrecked.clear()
	_part_step = -1.0
	_draw_enemies(1.0, 0.0)
	_draw_effects()


## `moved` is false when it is for the same step as the last.
func show_enemies(enemies: Array, pad: Dictionary, moved: bool) -> void:
	if _made_with != _look():
		_make_shapes()
	_pad = Ground.to_world(pad.x, pad.y)
	_pad_radius = pad.radius / Ground.UNITS_PER_METRE
	var here := {}
	for enemy: Dictionary in enemies:
		here[enemy.id] = true
		var to := Ground.to_world(enemy.x, enemy.y)
		if enemy.id not in _enemies:
			_enemies[enemy.id] = {"from": to, "to": to, "drawn": to, "slot": -1, "heading": to.direction_to(_pad)}
		var shown := _enemies[enemy.id]
		if moved:
			shown.from = shown.to
		shown.to = to
		shown.health = float(enemy.health) / enemy.max_health
		if shown.from.distance_squared_to(to) > 0.0001:
			shown.heading = shown.from.direction_to(to)
		if enemy.at_pad and shown.slot < 0:
			shown.slot = _free_slot(to)
	for id: int in _enemies.keys():
		if id not in here:
			_enemies.erase(id)
	_part_step = -1.0


## Draws them part of the way between the last two steps. Costs nothing while nothing moves.
func draw(part_step: float, delta: float) -> void:
	if part_step == _part_step and not _settling:
		return
	_part_step = part_step
	_draw_enemies(part_step, delta)


## What every enemy looks like.
func mesh() -> Mesh:
	return _bodies.multimesh.mesh


## Where an enemy is drawn, or null when there is none of this id.
func place_of(id: int) -> Variant:
	return _enemies[id].drawn if id in _enemies else null


## A steady thin line from who hits to what is hit. Never bright or large enough to be a flash.
func show_hit(who: String, from: Vector3, to: Vector3, by_enemy: bool, strong := false) -> void:
	# At high speed the next hit comes before this line is gone.
	if who in _hits:
		return
	var later := fposmod(hash(who) * 0.618, 1.0) * HIT_SPREAD
	_hits[who] = {"from": from + Vector3.UP * HIT_HEIGHT, "to": to + Vector3.UP * HIT_HEIGHT,
			"starts": _now + later, "by_enemy": by_enemy, "strong": strong}
	set_process(true)


## The machine falls on its side, lies there for a moment and is gone.
func show_wreck(at: Vector3, id: int) -> void:
	_wrecked.append({"at": Transform3D(Basis(Vector3.UP, id * 2.4), at), "ends": _now + WRECK_SECONDS})
	set_process(true)
	_draw_effects()


func _process(delta: float) -> void:
	_now += delta
	for who: String in _hits.keys():
		if _now >= _hits[who].starts + HIT_SECONDS:
			_hits.erase(who)
	_wrecked = _wrecked.filter(func(wreck: Dictionary) -> bool: return _now < wreck.ends)
	_draw_effects()
	set_process(not _hits.is_empty() or not _wrecked.is_empty())


func _draw_enemies(part_step: float, delta: float) -> void:
	_settling = false
	places.clear()
	for part: MultiMeshInstance3D in [_bodies, _rings, _bars]:
		_make_room(part.multimesh, _enemies.size())
	var index := 0
	for id in _enemies:
		var enemy := _enemies[id]
		var at: Vector3 = enemy.from.lerp(enemy.to, part_step)
		var heading: Vector3 = enemy.heading
		var lean := 0.0
		if enemy.slot >= 0:
			at = enemy.drawn.move_toward(_slot_place(enemy.slot), TO_PLACE * delta)
			_settling = _settling or at != _slot_place(enemy.slot)
			heading = at.direction_to(_pad)
		elif Looks.models and not Motion.reduced:
			lean = sin((at.x + at.z) * 1.6 + id) * SWAY
		enemy.drawn = at
		heading.y = 0.0
		var turned := Basis(Vector3.UP, atan2(heading.x, heading.z))
		places["enemy %d" % id] = Transform3D(turned, at)
		_bodies.multimesh.set_instance_transform(index, Transform3D(turned * Basis(Vector3.BACK, lean), at))
		_rings.multimesh.set_instance_transform(index, Transform3D(Basis.IDENTITY, at + Vector3.UP * 0.35))
		_bars.multimesh.set_instance_transform(index, Transform3D(Basis.IDENTITY, at + Vector3.UP * BAR_HEIGHT))
		_bars.multimesh.set_instance_custom_data(index, Color(enemy.health, 0.0, 0.0))
		index += 1


func _draw_effects() -> void:
	var edges: Array[Transform3D] = []
	for by_enemy: bool in [true, false]:
		var lines: Array[Transform3D] = []
		for hit: Dictionary in _hits.values():
			if hit.by_enemy == by_enemy and _now >= hit.starts:
				var width := HIT_WIDTH * STRONG_HIT if hit.strong else HIT_WIDTH
				lines.append(_line(hit.from, hit.to, width))
				if hit.strong:
					edges.append(_line(hit.from, hit.to, width + 2.0 * EDGE))
		_place((_hits_by_enemies if by_enemy else _hits_by_crews).multimesh, lines)
	_place(_hit_edges.multimesh, edges)
	var lying: Array[Transform3D] = []
	for wreck in _wrecked:
		var sunk := 0.0 if Motion.reduced else clampf(1.0 - (wreck.ends - _now) / SINK_SECONDS, 0.0, 1.0)
		lying.append(wreck.at.translated(Vector3.DOWN * sunk * WRECK_DEPTH))
	_place(_wrecks.multimesh, lying)


## The free place at the pad that is nearest to where an enemy came in.
func _free_slot(at: Vector3) -> int:
	var in_ring := _slots_in_ring()
	var middle := roundi(Vector2(at.x - _pad.x, at.z - _pad.z).angle() / TAU * in_ring)
	var taken := _enemies.values().map(func(enemy: Dictionary) -> int: return enemy.slot)
	var ring := 0
	while true:
		for step in in_ring:
			var aside := (step + 1) / 2 * (1 if step % 2 == 1 else -1)
			var slot := ring * in_ring + posmod(middle + aside, in_ring)
			if slot not in taken:
				return slot
		ring += 1
	return -1


func _slots_in_ring() -> int:
	return maxi(floori(TAU * (_pad_radius + 1.0) / APART), 1)


func _slot_place(slot: int) -> Vector3:
	var in_ring := _slots_in_ring()
	var way := Vector2.from_angle(TAU * (slot % in_ring) / in_ring) * (_pad_radius + 1.0 + slot / in_ring * APART)
	var at := _pad + Vector3(way.x, 0.0, way.y)
	if Ground.land != null:
		at.y = Ground.land.height_at(at.x, at.z)
	return at


static func _line(from: Vector3, to: Vector3, width := HIT_WIDTH) -> Transform3D:
	var way := to - from
	var length := maxf(way.length(), 0.01)
	var up := Vector3.UP if absf(way.y) < length * 0.99 else Vector3.RIGHT
	return Transform3D(Basis.looking_at(way / length, up).scaled_local(Vector3(width, width, length)), from + way / 2.0)


func _look() -> Array:
	return [Palette.colour_blind_friendly, Looks.models]


func _make_shapes() -> void:
	_made_with = _look()
	var colour := Palette.shown(Palette.MACHINE)
	_bodies.multimesh.mesh = _model(MODELS) if Looks.models else _plain_machine()
	_wrecks.multimesh.mesh = _model(WRECKS) if Looks.models else _plain_wreck()
	_rings.multimesh.mesh = _mesh(Shapes.ring_mesh(2.1, 2.6), colour)
	_hits_by_enemies.multimesh.mesh = _mesh(BoxMesh.new(), colour)
	_hits_by_crews.multimesh.mesh = _mesh(BoxMesh.new(), Palette.HULL_LIGHT)
	# Only its far sides are drawn, so that it lies behind the line from everywhere.
	var edge := BoxMesh.new()
	edge.flip_faces = true
	_hit_edges.multimesh.mesh = _mesh(edge, Palette.ASH_DARK)
	var bar := QuadMesh.new()
	bar.size = Vector2(2.0, 2.0)
	var material := ShaderMaterial.new()
	material.shader = BAR_SHADER
	material.render_priority = 1
	material.set_shader_parameter("colour", colour)
	material.set_shader_parameter("empty_colour", Palette.ASH_DARK)
	bar.material = material
	_bars.multimesh.mesh = bar


static func _model(paths: Array[String]) -> Mesh:
	for path in paths:
		if ResourceLoader.exists(path):
			var model: Node = (load(path) as PackedScene).instantiate()
			var mesh: Mesh = model.find_children("*", "MeshInstance3D", true, false)[0].mesh
			model.free()
			if Palette.colour_blind_friendly:
				return Repainted.copy(mesh, {Palette.MACHINE: Palette.shown(Palette.MACHINE)})
			return mesh
	return _plain_machine()


## Sharp, unlike everything that is ours.
static func _plain_machine() -> Mesh:
	var made := SurfaceTool.new()
	_add(made, _spike(), Transform3D(Basis.IDENTITY, Vector3.UP * 1.5), Palette.shown(Palette.MACHINE))
	return made.commit()


## Lies on its side, dark, with a small rusty part, so that it does not look like cold slag.
static func _plain_wreck() -> Mesh:
	var made := SurfaceTool.new()
	_add(made, _spike(), Transform3D(Basis(Vector3.RIGHT, PI / 2.0), Vector3.UP * 0.8), Palette.ASH_DARK)
	var plate := BoxMesh.new()
	plate.size = Vector3(1.2, 0.5, 0.3)
	return _joined(made.commit(), plate, Transform3D(Basis.IDENTITY, Vector3(0.0, 0.8, -1.55)), Palette.OLD_RUST)


static func _spike() -> Mesh:
	var spike := CylinderMesh.new()
	spike.top_radius = 0.0
	spike.bottom_radius = 1.5
	spike.height = 3.0
	spike.radial_segments = 4
	spike.rings = 0
	return spike


static func _joined(mesh: ArrayMesh, more: Mesh, at: Transform3D, colour: Color) -> ArrayMesh:
	var made := SurfaceTool.new()
	_add(made, more, at, colour)
	return made.commit(mesh)


static func _add(made: SurfaceTool, mesh: Mesh, at: Transform3D, colour: Color) -> void:
	made.append_from(mesh, 0, at)
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	made.set_material(material)


static func _many(with_custom := false) -> MultiMeshInstance3D:
	var drawn := MultiMeshInstance3D.new()
	drawn.multimesh = MultiMesh.new()
	drawn.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	drawn.multimesh.use_custom_data = with_custom
	drawn.multimesh.visible_instance_count = 0
	drawn.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return drawn


static func _make_room(mesh: MultiMesh, count: int) -> void:
	if mesh.instance_count < count:
		mesh.instance_count = count + 8
	mesh.visible_instance_count = count


static func _place(mesh: MultiMesh, places: Array[Transform3D]) -> void:
	_make_room(mesh, places.size())
	for index in places.size():
		mesh.set_instance_transform(index, places[index])


## Only the mesh with its colour. Its node would never be freed.
func _mesh(mesh: PrimitiveMesh, colour: Color) -> Mesh:
	Shapes.shape(mesh, colour).free()
	return mesh
