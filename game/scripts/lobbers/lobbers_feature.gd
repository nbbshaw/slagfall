class_name LobbersFeature
extends RegionFeature
## What lobbers throw: each shell in the air, the mark where it will land, and the dust when it
## does. WavesFeature draws the lobbers themselves, like every enemy.

## Where a shell leaves the lobber, in metres above the ground.
const THROWN_FROM := 5.0
## How high it flies above a straight line, counted in how far it goes.
const ARC := 0.3
const SHELL_RADIUS := 0.8
const LINE_WIDTH := 0.6
const DUST_RADIUS := 1.8
const DUST_SECONDS := 0.5

## In the air, by who threw it and when it lands: from, to, starts, lands. Times are in steps.
var _flying: Dictionary[Vector2i, Dictionary] = {}
## One where each of those will land. Those that are not needed now are hidden.
var _targets: Array[MeshInstance3D] = []
var _targets_look := []
var _shells := EnemyShapes.many()
var _shell_places: Array[Transform3D] = []
var _dust := EnemyShapes.many()
## Where shells have just landed, and how many seconds ago.
var _landed: Array[Dictionary] = []
var _snapshot := {}
var _told_of_throwing := false
var _told_of_spent := false


func _ready() -> void:
	var dust := SphereMesh.new()
	dust.radius = DUST_RADIUS
	dust.height = DUST_RADIUS
	dust.is_hemisphere = true
	dust.radial_segments = 12
	dust.rings = 4
	_dust.multimesh.mesh = EnemyShapes.coloured(dust, Palette.ASH_LIGHT)
	add_child(_shells)
	add_child(_dust)
	set_process(false)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("lobbers")


func clear() -> void:
	_snapshot = {}
	_flying.clear()
	_landed.clear()
	_told_of_throwing = false
	_told_of_spent = false
	for target in _targets:
		target.hide()
	draw(0.0)
	_draw_dust()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	var flight: int = snapshot.lobbers.flight_seconds * steps_per_second
	var here := {}
	for shell: Dictionary in snapshot.lobbers.shells:
		var key := Vector2i(shell.enemy, shell.lands_at_step)
		here[key] = true
		if key not in _flying:
			_flying[key] = {"from": _place_of(shell.enemy), "to": Ground.to_world(shell.x, shell.y),
					"starts": shell.lands_at_step - flight, "lands": shell.lands_at_step}
	for key: Vector2i in _flying.keys():
		if key not in here:
			_flying.erase(key)
	_show_targets(snapshot.lobbers.hits_within / Ground.UNITS_PER_METRE)


func draw(part_step: float) -> void:
	_shell_places.clear()
	for shell: Dictionary in _flying.values():
		# After a saved run is opened, whoever threw it can be out of view.
		if shell.from != null:
			# What is drawn is on its way from the last step to this one.
			var now: float = _snapshot.step - 1.0 + part_step
			_shell_places.append(Transform3D(Basis.IDENTITY, _on_way(shell, inverse_lerp(shell.starts, shell.lands, now))))
	EnemyShapes.place_all(_shells.multimesh, _shell_places)


func show_event(event: Dictionary) -> void:
	match event.type:
		"lobber_threw":
			# The lobber may be wrecked before the next snapshot comes.
			_flying[Vector2i(event.enemy, event.lands_at_step)] = {"from": Ground.to_world(event.x, event.y),
					"to": Ground.to_world(event.target_x, event.target_y), "starts": event.step, "lands": event.lands_at_step}
			if not _told_of_throwing:
				_told_of_throwing = true
				notice_wanted.emit(tr("lobbers.throws") + " " + tr("lobbers.send_crew" if _snapshot.get("fighters", {}).get("all", []).is_empty() else "lobbers.send_rig"))
		"lobber_shell_landed":
			_landed.append({"at": Ground.to_world(event.x, event.y), "seconds": 0.0})
			_draw_dust()
			set_process(true)
		"lobber_turned":
			if not _told_of_spent:
				_told_of_spent = true
				news_wanted.emit(tr("lobbers.spent"))


func _process(delta: float) -> void:
	for one in _landed:
		one.seconds += delta
	_landed = _landed.filter(func(one: Dictionary) -> bool: return one.seconds < DUST_SECONDS)
	_draw_dust()
	set_process(not _landed.is_empty())


## Dark and still, so that it is never a flash.
func _draw_dust() -> void:
	EnemyShapes.place_all(_dust.multimesh, _landed.map(func(one: Dictionary) -> Transform3D: return Transform3D(Basis.IDENTITY, one.at)))


func _show_targets(radius: float) -> void:
	var look := [Palette.colour_blind_friendly, Ground.land, radius]
	if look != _targets_look:
		_targets_look = look
		for target in _targets:
			target.queue_free()
		_targets.clear()
		var shell := SphereMesh.new()
		shell.radius = SHELL_RADIUS
		shell.height = SHELL_RADIUS * 2.0
		shell.radial_segments = 12
		shell.rings = 6
		_shells.multimesh.mesh = EnemyShapes.coloured(shell, Palette.shown(Palette.MACHINE))
	while _targets.size() < _flying.size():
		var target := LandMarking.target(radius, LINE_WIDTH, Palette.shown(Palette.MACHINE))
		target.hide()
		_targets.append(target)
		add_child(target)
	var shells := _flying.values()
	for index in _targets.size():
		_targets[index].visible = index < shells.size()
		if _targets[index].visible:
			_targets[index].position = shells[index].to


## `part` is how much of its way it has behind it.
static func _on_way(shell: Dictionary, part: float) -> Vector3:
	part = clampf(part, 0.0, 1.0)
	var from: Vector3 = shell.from + Vector3.UP * THROWN_FROM
	var high: float = from.distance_to(shell.to) * ARC
	return from.lerp(shell.to, part) + Vector3.UP * high * 4.0 * part * (1.0 - part)


## Where an enemy stands, or null when the player does not see it.
func _place_of(id: int) -> Variant:
	for enemy: Dictionary in _snapshot.get("waves", {}).get("enemies", []):
		if enemy.id == id:
			return Ground.to_world(enemy.x, enemy.y)
	return null
