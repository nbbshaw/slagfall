class_name ScoutingFeature
extends RegionFeature
## What the player has seen of the region, and what is still hidden. The simulation decides
## both, and leaves everything hidden out of its snapshot and events.

const PANEL := preload("res://scenes/scouting/scouting_panel.tscn")
## How long the mark on metal that was found stays, in seconds.
const MARK_SECONDS := 2.5
const FADE_SECONDS := 0.5
## Within this many metres, only one of the marks says "Found".
const SAME_WORDS_APART := 16.0

var _panel: ScoutingPanel = PANEL.instantiate()
var _unseen := UnseenGround.new()
var _snapshot := {}
## What had been seen, and which ground was in view, when the ground was last drawn.
var _seen_tiles := -1
var _view_number := -1
var _marks: Array[MeshInstance3D] = []
## The step on which the latest warning started, or -1 when that was before the game was opened.
var _warned_at := -1
## Slag of this fall that came down out of sight.
var _landed_unseen := 0


func _ready() -> void:
	_unseen.hide()
	_unseen.name = "Unseen"
	add_child(_unseen)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("scouting")


func top_panel() -> Control:
	return _panel


func clear() -> void:
	_snapshot = {}
	_seen_tiles = -1
	_view_number = -1
	_warned_at = -1
	_landed_unseen = 0
	for mark in _marks:
		mark.queue_free()
	_marks.clear()
	_unseen.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	# With region stages, their panel says all of this beside the goal.
	if not snapshot.has("stages"):
		_panel.show_snapshot(snapshot)
	if snapshot.scouting.seen_tiles != _seen_tiles or snapshot.scouting.view_number != _view_number:
		if _seen_tiles < 0:
			_unseen.cover_map(snapshot.map_size)
		_seen_tiles = snapshot.scouting.seen_tiles
		_view_number = snapshot.scouting.view_number
		_unseen.show_ground(sim.ask(&"seen"), sim.ask(&"in_view"))


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_warned_at = event.step
				_landed_unseen = 0
		"zone_forecast":
			# Those that come with the warning itself are what the warning is about.
			if event.step != _warned_at:
				notice_wanted.emit(tr("scouting.zone_in_view"))
		"slag_landed_unseen":
			_landed_unseen += 1
			if _landed_unseen == 1:
				notice_wanted.emit(tr("scouting.landed_unseen"))
		"pile_found":
			_mark(Ground.to_world(event.x, event.y), event.rare_metal > 0)
			if event.rare_metal > 0:
				notice_wanted.emit(tr("scouting.rare_found").format({"rare": event.rare_metal}))


func words_at(kind: String, at: Vector2i) -> String:
	if kind == "pad":
		return "" if _snapshot.has("stages") else "\n".join(ScoutingPanel.lines(_snapshot))
	if not _unseen.is_seen(at):
		return tr("scouting.unseen_place")
	return "" if _unseen.is_in_view(at) else tr("scouting.not_in_view")


func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for mark in _marks:
		if mark.get_child_count() > 0:
			found.append(mark.get_child(0))
	return found


func report(whole_run: bool) -> String:
	if whole_run:
		return tr("scouting.report.seen").format({"percent": _snapshot.scouting.seen_percent})
	if _landed_unseen == 0:
		return ""
	return tr_n("scouting.report.unseen", "scouting.report.unseen.many", _landed_unseen).format({"count": _landed_unseen})


## A ring on metal that has just been found. It comes and goes slowly and only once, so it is no flash.
func _mark(at: Vector3, rare: bool) -> void:
	var said := _marks.any(func(other: MeshInstance3D) -> bool:
		return other.get_child_count() > 0 and other.position.distance_to(at) < SAME_WORDS_APART)
	var ring := LandMarking.ring(3.4, 4.0, Palette.SLAG_CORE if rare else Palette.HULL_LIGHT)
	ring.position = at + Vector3.UP * RegionView.FLASH_HEIGHT
	ring.transparency = 1.0
	if not said:
		var words := MapLabel.new(tr("scouting.found"), 0.0)
		# Above the metal's own words.
		words.home.y = 40.0
		ring.add_child(words)
	add_child(ring)
	_marks.append(ring)
	var tween := ring.create_tween()
	tween.tween_property(ring, "transparency", 0.0, FADE_SECONDS)
	tween.tween_interval(MARK_SECONDS)
	tween.tween_property(ring, "transparency", 1.0, FADE_SECONDS)
	tween.tween_callback(func() -> void:
		_marks.erase(ring)
		ring.queue_free())
