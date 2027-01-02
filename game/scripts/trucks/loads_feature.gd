class_name LoadsFeature
extends RegionFeature
## Metal that crews carry home: how full each crew is, and the last moment to set off. Metal
## counts only once it is at the outpost.

## How long before a crew has to set off in calm a message says so, in seconds.
const SET_OFF_NOTICE := 15.0

var _snapshot := {}
var _steps_per_second := 1
## What was lost because the run ended first.
var _late := {"metal": 0, "rare": 0}
## Whether the player knows that metal must be carried home.
var _is_told := false
## Whether a truck has gone on to another pile by itself in this run, which needs telling once.
var _has_gone_on := false
## The crews that were told to set off before this warning.
var _told := {}


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.get("crews", []).any(func(crew: Dictionary) -> bool: return crew.has("load"))


func clear() -> void:
	_snapshot = {}
	_late = {"metal": 0, "rare": 0}
	_is_told = false
	_has_gone_on = false
	_told.clear()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	# The event `carrying_started` cannot tell it: a run without loads does not have this feature
	# yet when it comes, and a run that has them from its first step never sends it. In those, and
	# in one that goes on, the first load is the moment when the stores do not grow as expected.
	var began_now: bool = _snapshot.is_empty() and snapshot.step > 0 and not sim.was_continued
	if not _is_told and (began_now or snapshot.crews.any(func(crew: Dictionary) -> bool: return _total(crew) > 0)):
		_is_told = true
		notice_wanted.emit(tr("loads.started"))
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	_say_who_must_set_off()


## The last moment matters more than how full the crew is.
func crew_notes() -> Dictionary[int, String]:
	var notes: Dictionary[int, String] = {}
	for crew: Dictionary in _snapshot.crews:
		if crew.health == 0:
			continue
		var left := _seconds_to_leave(crew)
		if left < 0:
			notes[crew.id] = tr("loads.note.late")
		elif _goes_on(crew):
			notes[crew.id] = tr("loads.note.goes_on").format({"count": _total_of(_next_pile(crew))})
		elif left < INF:
			notes[crew.id] = tr("loads.note.leave").format({"seconds": int(left)})
		elif _total(crew) > 0:
			notes[crew.id] = tr("loads.note.load").format({"held": _total(crew), "most": crew.load.most})
	return notes


func short_notes() -> Dictionary[int, String]:
	var notes: Dictionary[int, String] = {}
	for crew: Dictionary in _snapshot.crews:
		var left := _seconds_to_leave(crew)
		if crew.health == 0 or left < 0:
			continue
		if _goes_on(crew):
			notes[crew.id] = tr("loads.note.goes_on.short").format({"count": _total_of(_next_pile(crew))})
		elif left < INF:
			notes[crew.id] = tr("loads.note.leave.short").format({"seconds": int(left)})
	return notes


func words_for_crew(id: int) -> String:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id != id or not crew.has("load") or crew.health == 0:
			continue
		var lines: Array[String] = []
		if _total(crew) > 0:
			lines.append(tr("loads.carries").format({"metal": crew.load.metal, "rare": crew.load.rare_metal, "most": crew.load.most}))
		var left := _seconds_to_leave(crew)
		if left < 0:
			lines.append(tr("loads.is_late"))
		elif crew.load.has("fills_up_at"):
			var pile := _next_pile(crew)
			lines.append(tr("loads.fills_up").format({"metal": pile.get("metal", 0), "rare": pile.get("rare_metal", 0)}))
		elif left < INF:
			lines.append(tr("loads.must_leave").format({"seconds": int(left)}))
		return "\n".join(lines)
	return ""


func show_event(event: Dictionary) -> void:
	match event.type:
		"load_set_off":
			_say_if_half_empty(event)
		"load_goes_on":
			# How much its truck holds is only in the snapshot that follows, if it has just got in.
			_say_why_it_goes_on.call_deferred(event)
		"load_too_late":
			_late.metal += event.metal
			_late.rare += event.rare_metal


func report(whole_run: bool) -> String:
	if not whole_run or _late.metal + _late.rare == 0:
		return ""
	return tr("loads.report.late").format(_late)


## The button and the map show it from then on.
func _say_why_it_goes_on(event: Dictionary) -> void:
	if not _has_gone_on:
		var crew := _find_crew(event.crew)
		if not crew.is_empty():
			_has_gone_on = true
			news_wanted.emit(tr("loads.goes_on").format(
					{"crew": crew.name, "room": crew.load.most - event.metal - event.rare_metal}))


## A truck that turns back with little in it wastes a long way, and there may be more metal close by.
## Nobody should go further in a warning or a fall, and where trucks fill up by themselves, what
## they leave is the player's to choose.
func _say_if_half_empty(event: Dictionary) -> void:
	var held: int = event.metal + event.rare_metal
	var crew := _find_crew(event.crew)
	if event.back_to_pile != null or crew.is_empty() or not _snapshot.has("trucks"):
		return
	if _snapshot.trucks.get("fill_up", false) or _snapshot.phase in ["warning", "fall"]:
		return
	var drives: bool = _snapshot.trucks.placed.any(func(truck: Dictionary) -> bool: return truck.driver == crew.id)
	# With a last moment to leave, going home is right.
	if not drives or crew.load.leave_by_step != null or held * 2 > crew.load.most:
		return
	var at := Vector2(event.x, event.y)
	var home := at.distance_to(Vector2(_snapshot.pad.x, _snapshot.pad.y))
	if _snapshot.piles.any(func(pile: Dictionary) -> bool:
			var away := at.distance_to(Vector2(pile.x, pile.y))
			return away > 0.0 and away < home):
		notice_wanted.emit(tr("loads.half_empty").format({"crew": crew.name, "held": held, "most": crew.load.most}))


## Crews only set off by themselves as the warning begins. For those so far out that this is too
## late, the message comes while there is still time.
func _say_who_must_set_off() -> void:
	if _snapshot.phase != "calm" or _snapshot.outcome != null:
		_told.clear()
		return
	var names: Array[String] = []
	var least := INF
	for crew: Dictionary in _snapshot.crews:
		var left := _seconds_to_leave(crew)
		if crew.id not in _told and left >= 0 and left <= SET_OFF_NOTICE:
			_told[crew.id] = true
			names.append(crew.name)
			least = minf(least, left)
	if not names.is_empty():
		notice_wanted.emit(tr("loads.must_set_off").format({"crews": Orders.names_of(names), "seconds": int(least)}))


## How long a crew can stay out, INF if being late costs nothing or it is on its way in time,
## and below 0 if it cannot be home in time any more.
func _seconds_to_leave(crew: Dictionary) -> float:
	var last: Variant = crew.load.leave_by_step
	if last == null or (_snapshot.phase == "salvage" and _total(crew) == 0):
		return INF
	var left: int = last - _snapshot.step
	if left < 0:
		return -1.0
	return INF if crew.task in ["shelter", "deliver"] or crew.load.has("fills_up_at") else floorf(float(left) / _steps_per_second)


## Whether its truck is on its way to a pile that the crew chose by itself.
func _goes_on(crew: Dictionary) -> bool:
	return crew.load.has("fills_up_at") and (crew.x != crew.target_x or crew.y != crew.target_y)


## That pile, or nothing once it is gone.
func _next_pile(crew: Dictionary) -> Dictionary:
	for pile: Dictionary in _snapshot.piles:
		if pile.id == crew.load.fills_up_at:
			return pile
	return {}


func _find_crew(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}


static func _total(crew: Dictionary) -> int:
	return _total_of(crew.load)


static func _total_of(held: Dictionary) -> int:
	return held.get("metal", 0) + held.get("rare_metal", 0)
