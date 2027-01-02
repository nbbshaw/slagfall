class_name WavesFeature
extends RegionFeature
## Waves of enemies on the region screen: which one comes next, the way it walks, every enemy
## and what it does. The simulation says all of that.

const PANEL := preload("res://scenes/waves/waves_panel.tscn")

var _panel: WavesPanel = PANEL.instantiate()
var _shapes := EnemyShapes.new()
var _route_here := WaveRoute.new()
var _route_coming := WaveRoute.new()

var _snapshot := {}
var _step := -1
var _targets := MapTargets.new()
## How far inside the map the arrow to a wave leads, in the simulation's units, so that pressing
## it shows the way too.
const WAY_IN := 768.0

## The step on which a wave set off, because what is said then matters more than the next one.
var _started_at := -1
## Whether the player was told that this wave has reached the pad.
var _told_of_pad := false
## The same since the last snapshot, and the crews that have gone to fight by themselves since then.
var _pad_just_told := false
## Whether the player was told in this run why a gun does so little to a roofback.
var _told_of_roof := false
var _defenders: Array[String] = []
## What the report says about the waves since the last one, and how many of these lines were
## in a report already. A wave can also be beaten between two falls.
var _report: Array[String] = []
var _told_lines := 0


func _ready() -> void:
	for part: Node3D in [_route_here, _route_coming, _shapes]:
		add_child(part)
	clear()


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("waves")


func clear() -> void:
	_snapshot = {}
	_step = -1
	_started_at = -1
	_told_of_pad = false
	_told_of_roof = false
	_report.clear()
	_told_lines = 0
	_shapes.clear()
	_route_here.hide()
	_route_coming.hide()
	_panel.show_words("", "")


func top_panel() -> Control:
	return _panel


func crowds() -> Dictionary[Mesh, Dictionary]:
	return _shapes.places


func labels() -> Array[MapLabel]:
	return [_route_here.label, _route_coming.label]


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_tell_who_defends()
	_pad_just_told = false
	for rules: Dictionary in snapshot.waves.get("kinds", []):
		_shapes.prepare(rules.kind)
	_shapes.show_enemies(_as_drawn(snapshot), snapshot.pad, snapshot.step != _step)
	_step = snapshot.step
	_panel.show_words(WaveWords.news(snapshot, true, true), WaveWords.news(snapshot, false, true))
	for part: Array in [[_route_here, snapshot.waves.here], [_route_coming, snapshot.waves.coming]]:
		var route: WaveRoute = part[0]
		route.visible = part[1] != null and snapshot.outcome == null
		if route.visible:
			var left: int = part[1].to_come
			route.lay(part[1].route, snapshot.pad.radius, tr_n("waves.map.comes", "waves.map.comes.many", left).format({"count": left}) if left > 0 else "")


## The enemies, with how high one stands on a wall, and a mark for each lobber.
func _as_drawn(snapshot: Dictionary) -> Array:
	return snapshot.waves.enemies.map(func(enemy: Dictionary) -> Dictionary:
		var lobber := WaveWords.lobber(snapshot, enemy.id)
		if not lobber.is_empty():
			return enemy.merged({"mark": "stands" if lobber.stands else "spent" if lobber.shells == 0 else ""})
		if enemy.get("on_wall") != null and snapshot.has("walls"):
			for side: Dictionary in snapshot.walls.sides:
				if side.side == enemy.on_wall:
					return enemy.merged({"lift": WallShape.top(side.health, snapshot.walls)})
		return enemy)


## Until the first of them is at the outpost, because then that is where to look. This does not go
## by where enemies are, since those that nobody sees are not in the snapshot.
func ways_in() -> Array[Vector3]:
	var here: Variant = _snapshot.waves.here
	if here == null or _snapshot.outcome != null or _snapshot.waves.enemies.any(func(enemy: Dictionary) -> bool: return enemy.at_pad):
		return []
	var place := WaveRoute.at(here.route, WAY_IN)
	return [Ground.to_world(place.x, place.y)]


func draw(part_step: float) -> void:
	_shapes.draw(part_step, get_process_delta_time())


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for enemy: Dictionary in snapshot.waves.enemies:
		# At the pad they are drawn beside each other, and are touched where they are drawn.
		var drawn: Variant = _shapes.place_of(enemy.id) if enemy.at_pad else null
		var at := Ground.to_units(drawn) if drawn != null else Vector2i(enemy.x, enemy.y)
		var kind := EnemyKinds.of(enemy.kind)
		found.append({"kind": "enemy", "id": enemy.id, "x": at.x, "y": at.y, "width": kind.width, "height": kind.height,
				"text": WaveWords.enemy(enemy, WaveWords.lobber(snapshot, enemy.id))})
	return found


## A crew fights whatever is in reach while it stands still. An enemy walks on, so the crew
## goes to a place that it reaches first.
func pick(target: Dictionary, crew: int) -> bool:
	var enemy := _find(_snapshot.waves.enemies, target.id)
	if enemy.is_empty():
		return false
	if crew == 0:
		notice_wanted.emit(WaveWords.enemy(enemy, WaveWords.lobber(_snapshot, enemy.id)) + " " + WaveWords.how_to_fight(enemy.kind))
		return true
	var to := Vector2(enemy.x, enemy.y)
	if not enemy.at_pad and _snapshot.waves.here != null:
		var from := _find(_snapshot.crews, crew)
		to = WaveRoute.ahead_of(_snapshot.waves.here.route, to, Vector2(from.x, from.y), _snapshot.pad.radius)
	order_given.emit({"type": "move_crew", "crew": crew, "x": roundi(to.x), "y": roundi(to.y)})
	return true


## Nobody is called out of the shelter while slag threatens, only told what hiding costs.
func _what_crews_can_do() -> String:
	var rigs: Array = _snapshot.get("fighters", {}).get("all", [])
	# One at the outpost shoots at all of them there by itself.
	var pad: Dictionary = _snapshot.pad
	if rigs.any(func(rig: Dictionary) -> bool: return not rig.sheltered and Vector2(rig.x - pad.x, rig.y - pad.y).length() <= pad.radius):
		return ""
	if _is_crew_fighting() or _snapshot.get("crews", []).any(func(crew: Dictionary) -> bool: return crew.task == "defend"):
		return ""
	if _snapshot.phase not in ["warning", "fall"]:
		return tr("waves.send_a_crew") if rigs.is_empty() else tr_n("rigs.send", "rigs.send.many", rigs.size())
	return tr("waves.sheltered_dont_fight") if _snapshot.get("crews", []).any(CrewShape.is_sheltered) else ""


## Only crews without orders fight, as in the rules. Those in the middle of the pad reach no
## enemy at its edge.
func _is_crew_fighting() -> bool:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.health > 0 and crew.task == "idle":
			for enemy: Dictionary in _snapshot.waves.enemies:
				if Vector2(crew.x - enemy.x, crew.y - enemy.y).length() <= _snapshot.waves.reach:
					return true
	return false


func words_at(kind: String, at: Vector2i) -> String:
	var lines: Array[String] = []
	var waves: Dictionary = _snapshot.waves
	if kind == "pad":
		var news := WaveWords.news(_snapshot)
		if not news.is_empty():
			lines.append(news)
		if waves.coming != null:
			lines.append(tr("waves.sets_off"))
			lines.append(_targets.where(waves.coming.route[0].x, waves.coming.route[0].y, _snapshot.pad))
	elif kind == "place":
		for wave: Variant in [waves.here, waves.coming]:
			if wave != null and lines.is_empty():
				var near := WaveRoute.at(wave.route, WaveRoute.way_to(wave.route, at))
				if near.distance_to(at) <= waves.reach:
					lines.append(tr("waves.passes_here"))
	return "\n".join(lines)


## Crews that went to fight by themselves since the last snapshot, in one message. It goes on from
## the one about the outpost if that came just before, because it takes its place.
func _tell_who_defends() -> void:
	if _defenders.is_empty():
		return
	var key := "waves.crews_go" if _pad_just_told else "waves.crews_go_later"
	var words := tr_n(key, key + ".many", _defenders.size()).format({"crew": Orders.names_of(_defenders)})
	notice_wanted.emit(tr("waves.at_pad") + " " + words if _pad_just_told else words)
	_defenders.clear()


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "salvage":
				_told_lines = _report.size()
			elif event.phase == "warning":
				_report = _report.slice(_told_lines)
				_told_lines = 0
		"wave_forecast":
			# One for this very fall comes only after something else that is told then: a call of the
			# last stand, or a factory that is gone. That matters more, and the panel has the wave.
			if event.step != _started_at and event.fall != _snapshot.get("fall"):
				notice_wanted.emit(WaveWords.coming(event, false))
		"waves_weakened":
			# It comes after the new forecast, so this is the message that stays.
			_report.append(tr("waves.weakened"))
			notice_wanted.emit(tr("waves.weakened"))
		"wave_started":
			_told_of_pad = false
			# As the warning begins, the message about slag matters more. The panel tells of the wave.
			if event.timing == "in_calm":
				_started_at = event.step
				# Later, because calm begins in the same step, and what is told of it matters less.
				var key := "waves.started.paused" if AccessOptions.pause_at_warning else "waves.started"
				var words := tr_n(key, key + ".many", event.count).format({"count": event.count})
				var kinds := WaveWords.kinds(event)
				if not kinds.is_empty():
					words += " " + tr("waves.among_them").format({"kinds": kinds})
				notice_wanted.emit.call_deferred(words)
		"enemy_reached_pad":
			if not _told_of_pad:
				_told_of_pad = true
				_pad_just_told = true
				notice_wanted.emit((tr("waves.at_pad") + " " + _what_crews_can_do()).strip_edges())
		"crew_defends":
			_defenders.append(_find(_snapshot.get("crews", []), event.crew).get("name", tr("screen.crew.unknown")))
		"enemy_hit_pad":
			show_hit("enemy %d" % event.enemy, _shapes.place_of(event.enemy), _edge_of_pad(event.enemy), true)
		"wall_struck":
			show_hit("enemy %d" % event.enemy, _shapes.place_of(event.enemy), Ground.to_world(event.x, event.y), true)
		"enemy_hit_building":
			show_hit("enemy %d" % event.enemy, _shapes.place_of(event.enemy), Ground.to_world(event.x, event.y), true)
		"gun_fired":
			show_hit("gun %d" % event.building, Ground.to_world(event.x, event.y), _shapes.place_of(event.enemy), false,
					event.get("loaded", false))
		"fighter_fired":
			var hit: Variant = _shapes.place_of(event.enemy)
			show_hit("rig %d" % event.fighter, Ground.to_world(event.x, event.y),
					hit if hit != null else Ground.to_world(event.enemy_x, event.enemy_y), false)
		"enemy_hit_fighter":
			show_hit("enemy %d" % event.enemy, _shapes.place_of(event.enemy), Ground.to_world(event.x, event.y), true)
		"enemy_hit_crew":
			show_hit("enemy %d" % event.enemy, _shapes.place_of(event.enemy), Ground.to_world(event.x, event.y), true)
			if event.health == 0:
				notice_wanted.emit(tr("waves.crew_down").format(
						{"crew": _find(_snapshot.get("crews", []), event.crew).get("name", tr("screen.crew.unknown"))}))
		"enemy_hurt":
			if event.crew != null:
				var crew := _find(_snapshot.get("crews", []), event.crew)
				if not crew.is_empty():
					show_hit("crew %d" % event.crew, Ground.to_world(crew.x, crew.y), _shapes.place_of(event.enemy), false)
		"shot_bounced":
			for building: Dictionary in _snapshot.get("buildings", {}).get("placed", []):
				if building.id == event.building:
					_shapes.show_bounce(Ground.to_world(building.x, building.y))
			if not _told_of_roof:
				_told_of_roof = true
				news_wanted.emit(tr("waves.roof"))
		"lobber_threw":
			_shapes.aim(event.enemy, Ground.to_world(event.target_x, event.target_y))
		"enemy_wrecked":
			show_wreck(event)
		"wave_beaten":
			var words := tr("waves.beaten.by_slag" if event.wrecked_by_slag > 0 else "waves.beaten").format(
					{"count": event.count, "slag": event.wrecked_by_slag})
			_report.append(words)
			notice_wanted.emit(words)
		"wave_left":
			# Without lobbers, a wave only leaves as the next one sets off or the run ends.
			if _snapshot.has("lobbers"):
				var words := tr_n("waves.left", "waves.left.many", event.left).format({"count": event.left})
				_report.append(words)
				notice_wanted.emit(words)


func report(whole_run: bool) -> String:
	return "" if whole_run else "\n".join(_report)


## What an enemy or a crew does to another. A finished effect would start here. `from` or `to`
## is null when it is not drawn.
func show_hit(who: String, from: Variant, to: Variant, by_enemy: bool, strong := false) -> void:
	# What a lobber hits, its shell has hit.
	if by_enemy and _snapshot.has("lobbers") and _shapes.kind_of(who.to_int()) == "lobber":
		return
	if from != null and to != null:
		_shapes.show_hit(who, from, to, by_enemy, strong)


## What is left of an enemy for a moment. A finished effect would start here.
func show_wreck(event: Dictionary) -> void:
	var drawn: Variant = _shapes.place_of(event.enemy)
	_shapes.show_wreck(drawn if drawn != null else Ground.to_world(event.x, event.y), event.enemy, event.kind)


## The part of the pad in front of an enemy, a few metres in.
func _edge_of_pad(id: int) -> Variant:
	var from: Variant = _shapes.place_of(id)
	return null if from == null else from.move_toward(Ground.to_world(_snapshot.pad.x, _snapshot.pad.y), 5.0)


func _find(things_there: Array, id: int) -> Dictionary:
	for thing: Dictionary in things_there:
		if thing.id == id:
			return thing
	return {}
