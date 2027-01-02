class_name EnemyShapes
extends Node3D
## Draws every enemy of a wave, its health, its hits and its wreck. There can be 40 at once, so
## each kind of shape is one MultiMesh. EnemyKinds says what each kind of enemy looks like.

const BAR_SHADER := preload("res://scenes/waves/health_bar.gdshader")
## How far apart enemies stand at the pad, in metres. The simulation lets them share a place.
const APART := 4.4
## How fast one goes to its place at the pad, in metres a second.
const TO_PLACE := 8.0
## How far it leans from side to side as it walks, in radians.
const SWAY := 0.05
## How fast one gets onto a wall and down again, in metres a second.
const CLIMBS := 9.0
## How fast the top of one turns that has such a part, in radians a second.
const TURNS := 3.0
## The second ring around one that stands still to throw, counted in its first.
const STANDS_RING := 1.35
## The sign of a roof hangs this far above a health bar, and this high above a gun.
const SIGN_ABOVE_BAR := 1.5
const SIGN_ABOVE_GUN := 6.0
## A gun shoots once a second, so the sign above it stays while it goes on hitting a roof.
const SIGN_SECONDS := 1.3
## How a roofback stands whose roof is down: its front this low, and all of it a little lower.
const DROPPED_TILT := 0.2
const DROPPED_BY := 0.5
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

## Where each enemy stands, by what it looks like and a name for each. Without its swaying, which
## its shadow leaves out.
var places: Dictionary[Mesh, Dictionary] = {}

## By kind. Those without a part that turns are not in `_tops`.
var _bodies: Dictionary[String, MultiMeshInstance3D] = {}
var _tops: Dictionary[String, MultiMeshInstance3D] = {}
var _wrecks: Dictionary[String, MultiMeshInstance3D] = {}
var _rings := many()
## Under those that do no harm any more.
var _spent_rings := many()
var _bars := many(true)
## A small roof above each enemy that one covers, and above each gun that has just hit one.
var _signs := many()
var _hits_by_enemies := many()
var _hits_by_crews := many()
var _hit_edges := many()

var _pad := Vector3.ZERO
var _pad_radius := 10.0
## By id: its kind, where each was and is, `slot` at the pad or -1, and where it was last drawn.
var _enemies: Dictionary[int, Dictionary] = {}
## By who hits: from, to, starts, by_enemy. Times are in seconds since the start of the game.
var _hits: Dictionary[String, Dictionary] = {}
## Each has a kind, a place and when it goes.
var _wrecked: Array[Dictionary] = []
## When the sign above a gun goes, by where the gun stands.
var _bounced: Dictionary[Vector3, float] = {}
var _covered: Array[Transform3D] = []
var _now := 0.0
var _part_step := -1.0
var _settling := false
var _made_with := []


func _ready() -> void:
	for part: MultiMeshInstance3D in [_rings, _spent_rings, _bars, _signs, _hits_by_enemies, _hits_by_crews, _hit_edges]:
		add_child(part)
	prepare("marcher")
	_make_shapes()
	set_process(false)


func clear() -> void:
	_enemies.clear()
	_hits.clear()
	_wrecked.clear()
	_bounced.clear()
	_part_step = -1.0
	_draw_enemies(1.0, 0.0)
	_draw_effects()


## Gets ready to draw a kind. Its models are loaded then, which would be felt in the middle of a wave.
func prepare(kind: String) -> void:
	if kind in _bodies:
		return
	_bodies[kind] = many()
	_wrecks[kind] = many()
	add_child(_bodies[kind])
	add_child(_wrecks[kind])
	if EnemyKinds.of(kind).has("top"):
		_tops[kind] = many()
		add_child(_tops[kind])
	_make_kind(kind)


## `moved` is false when it is for the same step as the last. Besides what is in the snapshot, an
## enemy can have `lift`, how high it stands above the ground, and `mark`: "stands" for one that
## stands still to throw, or "spent" for one that does no harm any more.
func show_enemies(enemies: Array, pad: Dictionary, moved: bool) -> void:
	if _made_with != _look():
		_make_shapes()
	_pad = Ground.to_world(pad.x, pad.y)
	_pad_radius = pad.radius / Ground.UNITS_PER_METRE
	var here := {}
	for enemy: Dictionary in enemies:
		here[enemy.id] = true
		prepare(enemy.kind)
		var to := Ground.to_world(enemy.x, enemy.y)
		if enemy.id not in _enemies:
			var ahead := to.direction_to(_pad)
			_enemies[enemy.id] = {"kind": enemy.kind, "from": to, "to": to, "drawn": to, "slot": -1, "heading": ahead,
					"lifted": enemy.get("lift", 0.0), "top": atan2(ahead.x, ahead.z), "aim": null}
		var shown := _enemies[enemy.id]
		shown.lift = enemy.get("lift", 0.0)
		shown.mark = enemy.get("mark", "")
		shown.covered = enemy.get("covered", false)
		shown.dropped = enemy.get("roof_dropped", false)
		if shown.mark != "stands":
			shown.aim = null
		if moved:
			shown.from = shown.to
		shown.to = to
		shown.health = float(enemy.health) / enemy.max_health
		if shown.from.distance_squared_to(to) > 0.0001:
			shown.heading = shown.from.direction_to(to)
		if enemy.at_pad and shown.slot < 0:
			shown.slot = _free_slot(to, enemy.kind)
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


## One that stands still to throw turns its top there.
func aim(id: int, at: Vector3) -> void:
	if id in _enemies:
		_enemies[id].aim = at


## Where an enemy is drawn, or null when there is none of this id.
func place_of(id: int) -> Variant:
	return _enemies[id].drawn if id in _enemies else null


## Empty when there is none of this id.
func kind_of(id: int) -> String:
	return _enemies[id].kind if id in _enemies else ""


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
func show_wreck(at: Vector3, id: int, kind := "marcher") -> void:
	prepare(kind)
	_wrecked.append({"kind": kind, "at": Transform3D(Basis(Vector3.UP, id * 2.4), at), "ends": _now + WRECK_SECONDS})
	set_process(true)
	_draw_effects()


## The sign of a roof above a gun that has hit one, because it does little harm.
func show_bounce(gun: Vector3) -> void:
	_bounced[gun] = _now + SIGN_SECONDS
	_draw_signs()
	set_process(true)


func _process(delta: float) -> void:
	_now += delta
	for who: String in _hits.keys():
		if _now >= _hits[who].starts + HIT_SECONDS:
			_hits.erase(who)
	_wrecked = _wrecked.filter(func(wreck: Dictionary) -> bool: return _now < wreck.ends)
	for gun: Vector3 in _bounced.keys():
		if _now >= _bounced[gun]:
			_bounced.erase(gun)
			_draw_signs()
	_draw_effects()
	set_process(not _hits.is_empty() or not _wrecked.is_empty() or not _bounced.is_empty())


func _draw_enemies(part_step: float, delta: float) -> void:
	_settling = false
	places.clear()
	_covered.clear()
	var bodies := _by_kind()
	var tops := _by_kind()
	var rings: Array[Transform3D] = []
	var spent_rings: Array[Transform3D] = []
	_make_room(_bars.multimesh, _enemies.size())
	var index := 0
	for id in _enemies:
		var enemy := _enemies[id]
		var kind := EnemyKinds.of(enemy.kind)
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
		enemy.lifted = move_toward(enemy.lifted, enemy.lift, CLIMBS * delta)
		_settling = _settling or enemy.lifted != enemy.lift
		at += Vector3.UP * enemy.lifted
		heading.y = 0.0
		var faces := atan2(heading.x, heading.z)
		var turned := Basis(Vector3.UP, faces)
		if enemy.dropped:
			turned *= Basis(Vector3.RIGHT, DROPPED_TILT)
			at += Vector3.DOWN * DROPPED_BY
		var leaning := Basis(Vector3.BACK, lean)
		_stand(_bodies[enemy.kind], "enemy %d" % id, Transform3D(turned, at))
		bodies[enemy.kind].append(Transform3D(turned * leaning, at))
		if enemy.kind in _tops:
			if enemy.aim != null:
				var way: Vector3 = enemy.aim - at
				faces = atan2(way.x, way.z)
			enemy.top = faces if Motion.reduced else rotate_toward(enemy.top, faces, TURNS * delta)
			_settling = _settling or not is_zero_approx(angle_difference(enemy.top, faces))
			var top := Transform3D(Basis(Vector3.UP, enemy.top), at + Vector3.UP * EnemyKinds.TOP_HEIGHT)
			_stand(_tops[enemy.kind], "enemy %d top" % id, top)
			tops[enemy.kind].append(top * Transform3D(leaning, Vector3.ZERO))
		var ring := Transform3D(Basis.from_scale(Vector3(kind.ring, 1.0, kind.ring)), at + Vector3.UP * 0.35)
		if enemy.mark == "spent":
			spent_rings.append(ring)
		else:
			rings.append(ring)
			if enemy.mark == "stands":
				rings.append(ring * Transform3D(Basis.from_scale(Vector3(STANDS_RING, 1.0, STANDS_RING)), Vector3.ZERO))
		_bars.multimesh.set_instance_transform(index, Transform3D(Basis.IDENTITY, at + Vector3.UP * kind.bar))
		_bars.multimesh.set_instance_custom_data(index, Color(enemy.health, 0.0, 0.0))
		if enemy.covered:
			_covered.append(Transform3D(Basis.IDENTITY, at + Vector3.UP * (kind.bar + SIGN_ABOVE_BAR)))
		index += 1
	for kind in _bodies:
		place_all(_bodies[kind].multimesh, bodies[kind])
	for kind in _tops:
		place_all(_tops[kind].multimesh, tops[kind])
	place_all(_rings.multimesh, rings)
	place_all(_spent_rings.multimesh, spent_rings)
	_draw_signs()


func _draw_signs() -> void:
	place_all(_signs.multimesh, _covered + _bounced.keys().map(
			func(gun: Vector3) -> Transform3D: return Transform3D(Basis.IDENTITY, gun + Vector3.UP * SIGN_ABOVE_GUN)))


## An empty list for each kind that can be drawn.
func _by_kind() -> Dictionary[String, Array]:
	var lists: Dictionary[String, Array] = {}
	for kind in _bodies:
		lists[kind] = []
	return lists


func _stand(drawn: MultiMeshInstance3D, called: String, at: Transform3D) -> void:
	places.get_or_add(drawn.multimesh.mesh, {})[called] = at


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
		place_all((_hits_by_enemies if by_enemy else _hits_by_crews).multimesh, lines)
	place_all(_hit_edges.multimesh, edges)
	var lying := _by_kind()
	for wreck in _wrecked:
		var sunk := 0.0 if Motion.reduced else clampf(1.0 - (wreck.ends - _now) / SINK_SECONDS, 0.0, 1.0)
		lying[wreck.kind].append(wreck.at.translated(Vector3.DOWN * sunk * WRECK_DEPTH))
	for kind in _wrecks:
		place_all(_wrecks[kind].multimesh, lying[kind])


## The free place at the pad that is nearest to where an enemy came in.
func _free_slot(at: Vector3, kind: String) -> int:
	var in_ring := _slots_in_ring()
	var middle := roundi(Vector2(at.x - _pad.x, at.z - _pad.z).angle() / TAU * in_ring)
	var there := _enemies.values().filter(func(enemy: Dictionary) -> bool: return enemy.slot >= 0)
	var ring := 0
	while true:
		for step in in_ring:
			var aside := (step + 1) / 2 * (1 if step % 2 == 1 else -1)
			var slot := ring * in_ring + posmod(middle + aside, in_ring)
			if there.all(_leaves_room.bind(slot, EnemyKinds.of(kind).room)):
				return slot
		ring += 1
	return -1


## Whether something that needs this much `room` can stand in a place beside an enemy.
func _leaves_room(enemy: Dictionary, slot: int, room: float) -> bool:
	return enemy.slot != slot and _slot_place(slot).distance_to(_slot_place(enemy.slot)) >= room + EnemyKinds.of(enemy.kind).room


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
	for kind in _bodies:
		_make_kind(kind)
	_rings.multimesh.mesh = coloured(Shapes.ring_mesh(2.1, 2.6), colour)
	_spent_rings.multimesh.mesh = coloured(Shapes.ring_mesh(2.1, 2.6), Palette.HULL_DARK)
	_signs.multimesh.mesh = _roof_sign(colour)
	_hits_by_enemies.multimesh.mesh = coloured(BoxMesh.new(), colour)
	_hits_by_crews.multimesh.mesh = coloured(BoxMesh.new(), Palette.HULL_LIGHT)
	# Only its far sides are drawn, so that it lies behind the line from everywhere.
	var edge := BoxMesh.new()
	edge.flip_faces = true
	_hit_edges.multimesh.mesh = coloured(edge, Palette.ASH_DARK)
	var bar := QuadMesh.new()
	bar.size = Vector2(2.0, 2.0)
	var material := ShaderMaterial.new()
	material.shader = BAR_SHADER
	material.render_priority = 1
	material.set_shader_parameter("colour", colour)
	material.set_shader_parameter("empty_colour", Palette.ASH_DARK)
	bar.material = material
	_bars.multimesh.mesh = bar


func _make_kind(kind: String) -> void:
	_bodies[kind].multimesh.mesh = EnemyKinds.body(kind)
	_wrecks[kind].multimesh.mesh = EnemyKinds.wreck(kind)
	if kind in _tops:
		_tops[kind].multimesh.mesh = EnemyKinds.top(kind)


## Two slopes that meet, seen from above as well as from the side.
static func _roof_sign(colour: Color) -> Mesh:
	var made := SurfaceTool.new()
	for side: float in [-1.0, 1.0]:
		var slope := BoxMesh.new()
		slope.size = Vector3(2.0, 0.45, 0.5)
		made.append_from(slope, 0, Transform3D(Basis(Vector3.BACK, -side * PI / 4.0), Vector3(side * 0.6, 0.0, 0.0)))
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = colour
	made.set_material(material)
	return made.commit()


static func many(with_custom := false) -> MultiMeshInstance3D:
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


static func place_all(mesh: MultiMesh, places: Array) -> void:
	_make_room(mesh, places.size())
	for index in places.size():
		mesh.set_instance_transform(index, places[index])


## Only the mesh with its colour. Its node would never be freed.
static func coloured(mesh: PrimitiveMesh, colour: Color) -> Mesh:
	Shapes.shape(mesh, colour).free()
	return mesh
