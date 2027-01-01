class_name HiveFeature
extends RegionFeature
## The hive on the region screen: its nests and pods, the watcher with its way home, and what it
## has learned about the player. The simulation says all of that.

const NEST_HEIGHT := 7.0
const FIRST_NEST_HEIGHT := 12.0
## Where guns hit a nest, above the ground.
const SHOT_AT := 3.0
const NEST_WIDTH := 4.7
const FIRST_NEST_WIDTH := 7.0
## How long the number of a nest says that it got some health back.
const HEALED_SECONDS := 8
## The message that a warning has begun comes first, for this long.
const WARNING_FIRST_SECONDS := 4
const PODS_WIDTH := 2.6
## How high the watcher flies, in metres.
const FLIES_AT := 8.0
## Pods grow in this many steps, so that nothing pulses.
const SIZES := 5
## How far they have grown as the calm ends. They hatch when the fall is over.
const GROWN_BY_WARNING := 0.6

var _panel := HivePanel.new()
var _snapshot := {}
var _steps_per_second := 1
var _step := -1
var _nests: Dictionary[int, HivePart] = {}
var _pods: HivePart
var _watcher: HivePart
var _way: WatcherWay
## Where the watcher was and is, on the ground.
var _from := Vector3.ZERO
var _to := Vector3.ZERO
## From a nest to the pile that it is about to eat, by the id of the nest.
var _meals: Dictionary[int, Node3D] = {}
var _made_with := []
## What each nest got back as the calm began, by its id, and until when its number says so.
var _healed: Dictionary[int, int] = {}
var _healed_until := 0
## The step at which this warning began, and whether the player knows how to stop the watcher.
var _warned_at := -1
var _knows_watcher := false
## What the report says since the last one, and how many of these lines were in one already.
var _report: Array[String] = []
## The tactic that new pods grow against, until the snapshot says whether anybody can see them.
var _pods_to_tell := ""
## The tactic that pods have hatched against, until the snapshot has the harm that each does now.
var _hatched := ""
var _told_lines := 0
var _losses := 0
var _told_losses := 0
## Only for the lines of guns that shoot at nests, because a region with a hive may have no waves.
var _shots := EnemyShapes.new()


func _ready() -> void:
	add_child(_shots)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("hive")


func clear() -> void:
	_snapshot = {}
	_step = -1
	_forget_shapes()
	_shots.clear()
	_report.clear()
	_pods_to_tell = ""
	_hatched = ""
	_healed.clear()
	_warned_at = -1
	_knows_watcher = false
	_told_lines = 0
	_losses = 0
	_told_losses = 0
	_panel.show_words("", "")


func top_panel() -> Control:
	return _panel


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	var look := [Palette.colour_blind_friendly, Ground.land, Looks.models]
	if look != _made_with:
		_made_with = look
		_forget_shapes()
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	_show_nests()
	_show_pods()
	_show_watcher(snapshot.step != _step)
	_tell_of_watcher()
	_step = snapshot.step
	if not _hatched.is_empty():
		_tell("hive.hatched" + ("." + _hatched if _hatched in ["breaking", "guns"] else ""), {"shares": HiveWords.changed_harm(snapshot.hive)})
		_hatched = ""
	if not _pods_to_tell.is_empty():
		notice_wanted.emit(HiveWords.growing(_pods_to_tell) + (". " + tr("hive.growing.in_sight")
				if snapshot.hive.pods != null else tr("hive.growing.out_of_sight")))
		_pods_to_tell = ""
	# A wave that is here matters more than what the hive does.
	var wave: Variant = snapshot.get("waves", {}).get("here")
	if _is_gone(snapshot):
		_panel.show_words("", "")
	else:
		_panel.show_words(HiveWords.answers(snapshot.hive), HiveWords.short_answer(snapshot.hive) if wave == null else "")


## Whether every nest is broken, so that nothing can hurt the hive any more. While the region has
## to be scouted, there may be nests that nobody has found, unless the stage says otherwise.
static func _is_gone(snapshot: Dictionary) -> bool:
	if snapshot.has("scouting") and snapshot.get("stages", {}).get("stage") not in ["secure", "settle"]:
		return false
	return snapshot.hive.nests.all(func(nest: Dictionary) -> bool: return nest.health == 0)


func draw(part_step: float) -> void:
	if _watcher != null:
		_watcher.position = _from.lerp(_to, part_step)


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for nest: Dictionary in snapshot.hive.nests:
		# A tap on a broken nest is for the metal that still lies in it.
		if nest.health == 0 and snapshot.piles.any(
				func(pile: Dictionary) -> bool: return pile.x == nest.x and pile.y == nest.y):
			continue
		found.append({"kind": "nest", "id": nest.id, "x": nest.x, "y": nest.y, "width": _nest_width(nest),
				"height": 2.0 if nest.health == 0 else NEST_HEIGHT, "text": HiveWords.nest(nest, snapshot.step, _steps_per_second)})
	var pods: Variant = snapshot.hive.pods
	if pods != null:
		found.append({"kind": "pods", "id": 1, "x": pods.x, "y": pods.y, "width": PODS_WIDTH, "height": 3.0,
				"text": HiveWords.pods(snapshot.hive)})
	var watcher: Variant = snapshot.hive.watcher
	if watcher != null:
		found.append({"kind": "watcher", "id": 1, "x": watcher.x, "y": watcher.y, "width": 2.5, "height": FLIES_AT + 1.0,
				"text": HiveWords.watcher(watcher)})
	return found


func pick(target: Dictionary, crew: int) -> bool:
	var found: Array = things(_snapshot).filter(
			func(thing: Dictionary) -> bool: return thing.kind == target.kind and thing.id == target.id)
	if found.is_empty():
		return false
	if crew == 0:
		var how: String = "" if _is_over(target) or target.kind == "watcher" and not _can_be_stopped() else " " + tr("hive.how." + target.kind)
		notice_wanted.emit(found[0].text + how)
		return true
	match target.kind:
		"nest":
			order_given.emit({"type": "break_nest", "crew": crew, "nest": target.id})
		"pods":
			order_given.emit({"type": "break_pods", "crew": crew})
		"watcher":
			if _snapshot.hive.watcher.flight == null or not _can_be_stopped():
				notice_wanted.emit(found[0].text)
			else:
				var at := _where_to_wait(crew)
				order_given.emit({"type": "move_crew", "crew": crew, "x": roundi(at.x), "y": roundi(at.y)})
	return true


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "salvage":
				_told_lines = _report.size()
				_told_losses = _losses
			elif event.phase == "warning":
				_warned_at = event.step
				_report = _report.slice(_told_lines)
				_losses -= _told_losses
				_told_lines = 0
				_told_losses = 0
		"nest_found":
			notice_wanted.emit(tr("hive.found.first" if event.first else "hive.found"))
		"nest_shot":
			_shots.show_hit("gun %d" % event.building, Ground.to_world(event.x, event.y),
					Ground.to_world(event.nest_x, event.nest_y) + Vector3.UP * SHOT_AT, false, _is_loaded(event.building))
		"nest_hit_by_slag":
			if event.health > 0:
				_tell("hive.hit_by_slag")
		"nest_broken":
			var left := HiveWords.left(event, "hive.left")
			if event.building != null:
				_tell("hive.broken_by_gun", {}, left)
			elif event.crew == null:
				_tell("hive.broken_by_slag", {}, left)
			else:
				_tell("hive.broken_by_crew", {"crew": _crew(event.crew)}, left)
		"nest_healed":
			if event.step >= _healed_until:
				_healed.clear()
			var before := _find(_snapshot.get("hive", {}).get("nests", []), event.nest)
			if not before.is_empty() and event.health > before.health:
				_healed[event.nest] = event.health - before.health
				_healed_until = event.step + HEALED_SECONDS * _steps_per_second
		"nest_ate":
			notice_wanted.emit(tr("hive.ate"))
		"hive_hurt_crew":
			if event.health == 0:
				_losses += 1
				_tell("hive.crew_down", {"crew": _crew(event.crew)})
		"crew_ordered":
			if _is_in_its_way(event):
				notice_wanted.emit(tr("hive.crew_will_wait").format({"crew": _crew(event.crew)}))
		"hive_crew_waits":
			_knows_watcher = true
			notice_wanted.emit(tr("hive.crew_waits" if event.back_in_time else "hive.crew_waits.late").format({"crew": _crew(event.crew)}))
		"hive_watcher_stopped":
			_knows_watcher = true
			_tell("hive.watcher_stopped", {"crew": _crew(event.crew)})
		"hive_learned":
			_tell("hive.learned", {"shares": HiveWords.shares(event.shares)})
		"hive_saw_nothing":
			_report.append(tr("hive.saw_nothing"))
		"hive_growing":
			_pods_to_tell = event.tactic
		"hive_grows_nothing":
			notice_wanted.emit(HiveWords.nothing_grows(event.tactic, event.answered))
		"hive_pods_broken":
			_tell("hive.pods_broken", {"crew": _crew(event.crew)})
		"hive_hatched":
			_hatched = event.tactic


func width_at(place: Vector2i, snapshot: Dictionary) -> float:
	for nest: Dictionary in snapshot.hive.nests:
		if nest.x == place.x and nest.y == place.y:
			return _nest_width(nest)
	var pods: Variant = snapshot.hive.pods
	return PODS_WIDTH if pods != null and pods.x == place.x and pods.y == place.y else 0.0


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for part in _parts():
		found.append(part.label)
	return found


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for id in _nests:
		found["%s %d" % [_nests[id].look, id]] = _nests[id].body()
	if _pods != null:
		found["pods"] = _pods.body()
	if _watcher != null:
		found["watcher"] = _watcher.body()
	return found


func report(_whole_run: bool) -> String:
	return "" if _whole_run else "\n".join(_report)


func losses() -> int:
	return _losses


func _parts() -> Array[HivePart]:
	var found: Array[HivePart] = []
	found.assign(_nests.values())
	for part: HivePart in [_pods, _watcher]:
		if part != null:
			found.append(part)
	return found


func _forget_shapes() -> void:
	for part: Node in _parts() + _meals.values() + [_way]:
		if part != null:
			part.queue_free()
	_nests.clear()
	_meals.clear()
	_pods = null
	_watcher = null
	_way = null


func _show_nests() -> void:
	for nest: Dictionary in _snapshot.hive.nests:
		if nest.id not in _nests:
			_nests[nest.id] = HivePart.new(_nest_width(nest) + 1.5)
			add_child(_nests[nest.id])
			_nests[nest.id].position = Ground.to_world(nest.x, nest.y)
		var part := _nests[nest.id]
		var is_broken: bool = nest.health == 0
		var high := 4.5 if is_broken else FIRST_NEST_HEIGHT if nest.first else NEST_HEIGHT
		part.show_look(("first_nest" if nest.first else "nest") + ("_broken" if is_broken else ""),
				HiveLook.broken_nest.bind(nest.first) if is_broken else HiveLook.nest.bind(nest.first), high)
		part.show_ring(not is_broken)
		part.label.text = _nest_label(nest)
		_show_meal(nest)


func _nest_width(nest: Dictionary) -> float:
	return FIRST_NEST_WIDTH if nest.first else NEST_WIDTH


## Few words: that it is the First Nest, and its health once it is hurt.
func _nest_label(nest: Dictionary) -> String:
	if nest.health == 0:
		return ""
	var lines: Array[String] = []
	if nest.first:
		lines.append(tr("hive.map.first"))
	if nest.health < nest.max_health:
		var gain := " +%d" % _healed[nest.id] if nest.id in _healed and _snapshot.step < _healed_until else ""
		lines.append("%d/%d%s" % [nest.health, nest.max_health, gain])
	# In the same line if it can be, because crews stand around a nest and their badges need room too.
	var harm := _harm_at(nest)
	if harm.size() == 1 and nest.health < nest.max_health:
		lines[-1] += ", " + tr("hive.map.harm").format(harm[0])
	else:
		for one in harm:
			lines.append(one.tactic + ": " + tr("hive.map.harm").format(one))
	if nest.eats_pile != null:
		lines.append(tr("hive.map.eats").format({"seconds": MapTargets.seconds(nest.eats_at_step - _snapshot.step, _steps_per_second)}))
	return "\n".join(lines)


## How much harm crews and guns do at a nest where either is at work, in percent. Once the hive has
## an answer both are told, even if only one is there, so that the player can compare them.
func _harm_at(nest: Dictionary) -> Array[Dictionary]:
	var at_work := {
		"breaking": _snapshot.crews.any(func(crew: Dictionary) -> bool:
				return crew.task == "break_nest" and crew.x == nest.x and crew.y == nest.y),
		"guns": _snapshot.get("buildings", {}).get("placed", []).any(func(gun: Dictionary) -> bool:
				return gun.get("nest") == nest.id),
	}
	var found: Array[Dictionary] = []
	var compare: bool = at_work.values().has(true) and _snapshot.hive.tactics.any(
			func(one: Dictionary) -> bool: return one.answered)
	for one: Dictionary in _snapshot.hive.tactics:
		if at_work.get(one.tactic, false) or compare and one.tactic in at_work:
			found.append({"tactic": HiveWords.tactic(one.tactic), "percent": one.harm_percent})
	return found


func _show_meal(nest: Dictionary) -> void:
	var pile := _find(_snapshot.piles, nest.eats_pile) if nest.eats_pile != null else {}
	var was: Node3D = _meals.get(nest.id)
	if was != null and (pile.is_empty() or was.get_meta("pile") != pile.id):
		was.queue_free()
		_meals.erase(nest.id)
	if pile.is_empty() or nest.id in _meals:
		return
	var colour := Palette.shown(Palette.MACHINE)
	var meal := Node3D.new()
	meal.set_meta("pile", pile.id)
	var ring := LandMarking.ring(3.0, 3.5, colour)
	ring.position = Ground.to_world(pile.x, pile.y) + Vector3.UP * 0.3
	meal.add_child(ring)
	var line := WatcherWay.new_line(colour)
	meal.add_child(line)
	add_child(meal)
	WatcherWay.lay_line(line, Vector2(pile.x, pile.y), Vector2(nest.x, nest.y))
	_meals[nest.id] = meal


func _show_pods() -> void:
	var pods: Variant = _snapshot.hive.pods
	if pods == null:
		if _pods != null:
			_pods.queue_free()
			_pods = null
		return
	if _pods == null:
		_pods = HivePart.new(PODS_WIDTH + 1.5, HiveLook.pod_places())
		_pods.show_look("pod", HiveLook.pods, 4.5)
		add_child(_pods)
	_pods.position = Ground.to_world(pods.x, pods.y)
	_pods.body().scale = Vector3.ONE * lerpf(0.4, 1.0, _growth())
	_pods.label.text = tr("hive.map.pods") + ("" if pods.health == pods.max_health else " %d/%d" % [pods.health, pods.max_health])


## How far the pods have grown, from 0 to 1, in steps.
func _growth() -> float:
	if _snapshot.phase != "calm" or _snapshot.get("calm") == null:
		return 1.0
	var left: float = float(_snapshot.phase_ends_at_step - _snapshot.step) / (_snapshot.calm.seconds * _steps_per_second)
	return floorf(clampf(1.0 - left, 0.0, 1.0) * GROWN_BY_WARNING * SIZES) / SIZES


func _show_watcher(moved: bool) -> void:
	var watcher: Variant = _snapshot.hive.watcher
	if watcher == null or watcher.state == "stopped" or watcher.state == "home":
		for part: Node in [_watcher, _way]:
			if part != null:
				part.queue_free()
		_watcher = null
		_way = null
		return
	var near: int = watcher.stopped_within
	var at := Ground.to_world(watcher.x, watcher.y)
	if _watcher == null:
		_watcher = HivePart.new(maxf(near / Ground.UNITS_PER_METRE, 1.0))
		_watcher.show_ring(near > 0)
		_watcher.show_look("watcher", HiveLook.watcher, FLIES_AT + 2.0)
		_watcher.body().position.y = FLIES_AT
		_watcher.label.text = tr("hive.map.watcher")
		add_child(_watcher)
		_to = at
		_way = WatcherWay.new()
		add_child(_way)
	if moved:
		_from = _to
	_to = at
	_watcher.position = _from
	_way.visible = watcher.flight != null and _snapshot.outcome == null
	if watcher.flight != null:
		var from := Vector2(watcher.x, watcher.y)
		var to := _end_of_flight(watcher)
		_way.lay(from, to, near)
		_watcher.body().rotation.y = atan2(to.x - from.x, to.y - from.y)


## Whether any crew can stop the watcher. Where the rules let nobody do it, nothing may suggest it.
func _can_be_stopped() -> bool:
	return _snapshot.hive.watcher.stopped_within > 0


## Says once, in the first warning with a watcher, what it does and what stops it.
func _tell_of_watcher() -> void:
	var watcher: Variant = _snapshot.hive.watcher
	if _knows_watcher or _snapshot.phase != "warning" or _warned_at < 0 or watcher == null or watcher.flight == null:
		return
	if _snapshot.step >= _warned_at + WARNING_FIRST_SECONDS * _steps_per_second:
		_knows_watcher = true
		notice_wanted.emit(tr("hive.watcher_leaves" if _can_be_stopped() else "hive.watcher_leaves.only"))


## Whether an order sends a crew where the watcher will come by, while it still sits there.
func _is_in_its_way(order: Dictionary) -> bool:
	var watcher: Variant = _snapshot.get("hive", {}).get("watcher")
	if order.task != "move" or _snapshot.phase != "calm" or watcher == null or watcher.flight == null \
			or not _can_be_stopped():
		return false
	var to := Vector2(order.x, order.y)
	var near := Geometry2D.get_closest_point_to_segment(to, Vector2(watcher.x, watcher.y), _end_of_flight(watcher))
	return near.distance_to(to) <= watcher.stopped_within


## Where it flies, or only some way in that direction while nobody has found the nest.
func _end_of_flight(watcher: Dictionary) -> Vector2:
	var from := Vector2(watcher.x, watcher.y)
	var to := Vector2(watcher.flight.x, watcher.flight.y)
	if watcher.flight.nest != null:
		return to
	return from + from.direction_to(to) * WatcherWay.ONLY_A_DIRECTION * Ground.UNITS_PER_METRE


## Where a crew is to wait: under the watcher while it sits, because it always sets off from
## there, and at the nearest place on its way once it flies.
func _where_to_wait(crew: int) -> Vector2:
	var watcher: Dictionary = _snapshot.hive.watcher
	var at := Vector2(watcher.x, watcher.y)
	if watcher.state == "watching":
		return at
	var from := _find(_snapshot.crews, crew)
	return Geometry2D.get_closest_point_to_segment(Vector2(from.x, from.y), at, _end_of_flight(watcher))


## Whether there is nothing left to do about it.
func _is_over(target: Dictionary) -> bool:
	match target.kind:
		"nest":
			return _find(_snapshot.hive.nests, target.id).health == 0
		"watcher":
			return _snapshot.hive.watcher.flight == null
	return false


## As a message now, and as a line in the next report.
func _tell(key: String, with := {}, and_then := "") -> void:
	var words := tr(key).format(with) + and_then
	_report.append(words)
	notice_wanted.emit(words)


func _crew(id: int) -> String:
	return _find(_snapshot.get("crews", []), id).get("name", tr("screen.crew.unknown"))


func _is_loaded(gun: int) -> bool:
	return GunWords.is_loaded(_find(_snapshot.get("buildings", {}).get("placed", []), gun))


static func _find(list: Array, id: int) -> Dictionary:
	for one: Dictionary in list:
		if one.id == id:
			return one
	return {}
