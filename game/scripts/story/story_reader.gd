class_name StoryReader
extends Node
## Shows what the ship's computer and the crews say. Holds no words and no game rules.
##
## Does nothing at all while `enabled` is false in res://text/voices.json.

## Tally opened the door.
signal door_opened

## How long a crew's reply stays, in seconds. The time stops while the game is paused.
const REPLY_TIME := 3.0
## Where a reply is: this many metres above its crew, as the crew's number is, and then this
## many layout units higher, to clear that number.
const REPLY_HEIGHT := CrewShape.NUMBER_HEIGHT
const REPLY_GAP := 38.0
## A longer reply wraps. In layout units, at the normal text size.
const REPLY_WIDTH := 320.0
## This many taps on the outpost within this many milliseconds ask for the door.
const KNOCKS := 5
const KNOCK_TIME := 4000

## Where the lines go. Set these before `watch`.
var opening: Label
var above_report: Label
var below_report: Label
## On the card for questions, which hides it together with the question.
var on_card: Label
## The one reply on the map. Only one crew talks at a time, so that replies never overlap. It
## is not a map label, because a screen reader cannot read those.
var reply: Label

## Gives the moving node of a crew by its id, or null. Its reply follows it.
var crew_node := Callable()

## Says whether somebody else speaks about a moment, which then gets no line here. See CommsDirector.
var is_taken := Callable()

var _sim: SimLink
var _lines: StoryLines
var _moments := StoryMoments.new()
var _crew_names: Dictionary[int, String] = {}
## The line in each label, kept so that it can change with the language.
var _shown: Dictionary[Label, Dictionary] = {}
## The lines on the card, for the same reason.
var _on_card: Array[Dictionary] = []
var _speaker: Node3D
var _reply_timer := Timer.new()
## When the outpost was last tapped, in milliseconds, newest last.
var _knocks: Array[int] = []


func _ready() -> void:
	# After the camera and the crews have moved.
	process_priority = 1
	_reply_timer.one_shot = true
	_reply_timer.timeout.connect(_remove_reply)
	add_child(_reply_timer)


func _process(_delta: float) -> void:
	_place_reply()


## Starts listening to a run. Tests pass their own `lines`.
func watch(sim: SimLink, lines := StoryLines.from_file()) -> void:
	for label: Label in [opening, above_report, below_report]:
		_show(label, {})
	_show_on_card([])
	if not lines.enabled:
		return
	_sim = sim
	_lines = lines
	StoryLines.load_words()
	for label: Label in [opening, above_report, below_report, reply, on_card]:
		if label != null:
			label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
			label.accessibility_live = AccessibilityServer.LIVE_POLITE
	sim.started.connect(_on_started)
	sim.event_received.connect(_on_event)
	sim.pace_changed.connect(_on_pace_changed)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		for label in _shown:
			label.text = StoryLines.words(_shown[label])
		_show_on_card(_on_card)
		_remove_reply()


## Tells of a tap that gave no order, at a place in the simulation's units. Returns what Tally
## says to a player who keeps tapping the outpost in a calm, or nothing.
func answer_tap(at: Vector2i, now := Time.get_ticks_msec()) -> String:
	if _lines == null or _lines.joke_percent.call() == 0:
		return ""
	var snapshot := _sim.snapshot()
	var pad: Dictionary = snapshot.pad
	if snapshot.phase != "calm" or Vector2(at.x - pad.x, at.y - pad.y).length() > pad.radius:
		_knocks.clear()
		return ""
	_knocks.append(now)
	_knocks = _knocks.filter(func(time: int) -> bool: return now - time <= KNOCK_TIME)
	if _knocks.size() < KNOCKS:
		return ""
	_knocks.clear()
	var line := _lines.pick(_moments.door(), _moments.fall)
	if not line.is_empty():
		door_opened.emit()
	return StoryLines.words(line)


func _on_started(_run_seed: int) -> void:
	_knocks.clear()
	_remove_reply()
	_crew_names.clear()
	_clear()
	_show_on_card([])
	_lines.start_run()
	if _sim.was_continued:
		_moments.continue_run(_sim.steps_per_second(), _sim.snapshot())
		return
	_moments.start_run(_sim.steps_per_second())
	_say(_moments.opening())


func _on_event(event: Dictionary) -> void:
	# Some events have a crew only sometimes, and say null when they have none.
	var known: Variant = event.get("crew")
	var crew: int = known if known != null else 0
	var crew_name := _name_of(crew) if crew != 0 else ""
	if event.type == "phase_started" and event.phase == "warning":
		_clear()
		_show_on_card([])
	elif event.type == "crew_ordered":
		# The opening line makes way as soon as the player gets to work.
		_show(opening, {})
	_say(_moments.for_tally(event, crew_name))
	_say_on_card(event, crew_name)
	if crew != 0:
		var moments := _leave_out_taken(_moments.for_crew(event, crew_name))
		# Good news does not talk over a crew that is hurt or answering an order.
		if event.type != "crew_saved" or _reply_timer.is_stopped():
			_reply(crew, _lines.pick(moments, _moments.fall))


func _on_pace_changed(paused: bool, _speed: int) -> void:
	_reply_timer.paused = paused


func _leave_out_taken(moments: Array[Dictionary]) -> Array[Dictionary]:
	if not is_taken.is_valid():
		return moments
	return moments.filter(func(moment: Dictionary) -> bool: return not is_taken.call(moment))


func _say(all: Array[Dictionary]) -> void:
	var moments := _leave_out_taken(all)
	if moments.is_empty():
		return
	var line := _lines.pick(moments, _moments.fall)
	if line.is_empty():
		return
	_clear()
	match moments[0].event:
		"run_opened":
			_show(opening, line)
		"first_report":
			_show(above_report, line)
		_:
			_show(below_report, line)


func _say_on_card(event: Dictionary, crew_name: String) -> void:
	var moments := _moments.for_card(event, crew_name)
	if moments.is_empty():
		return
	var said: Array[Dictionary] = []
	for moment in moments:
		var line := _lines.pick([moment], _moments.fall)
		if not line.is_empty():
			said.append(line)
	_show_on_card(said)


func _show_on_card(said: Array[Dictionary]) -> void:
	_on_card = said
	if on_card == null:
		return
	on_card.text = "\n".join(said.map(StoryLines.words))
	on_card.visible = not said.is_empty()


func _clear() -> void:
	for label: Label in [opening, above_report, below_report]:
		_show(label, {})


func _show(label: Label, line: Dictionary) -> void:
	if label == null:
		return
	_shown[label] = line
	label.text = StoryLines.words(line)
	label.visible = not line.is_empty()


func _reply(crew: int, line: Dictionary) -> void:
	if line.is_empty() or reply == null:
		return
	var text := StoryLines.words(line)
	reply.text = _with_name(_name_of(crew), text) if AccessOptions.has_screen_reader() else text
	reply.show()
	_speaker = crew_node.call(crew) if crew_node.is_valid() else null
	_reply_timer.start(REPLY_TIME)
	_place_reply()


## Someone who listens cannot see which crew the words hang over.
static func _with_name(crew_name: String, text: String) -> String:
	if crew_name in text:
		return text
	return str(TranslationServer.translate("story.reply")).format({"crew": crew_name, "words": text})


## Keeps the reply over its crew, and all of it on the screen.
func _place_reply() -> void:
	if not is_instance_valid(_speaker):
		return
	var room := (reply.get_parent() as Control).get_global_rect()
	TextSize.wrap(reply, minf(REPLY_WIDTH * TextSize.factor, room.size.x))
	reply.size = reply.get_combined_minimum_size()
	var camera := get_viewport().get_camera_3d()
	var above := _speaker.global_position + Vector3.UP * REPLY_HEIGHT
	var at := Vector2(room.get_center().x, room.end.y)
	if camera != null and not camera.is_position_behind(above):
		at = camera.unproject_position(above)
	at -= Vector2(reply.size.x / 2.0, reply.size.y + REPLY_GAP * TextSize.factor)
	reply.global_position = at.clamp(room.position, room.end - reply.size)


func _remove_reply() -> void:
	_reply_timer.stop()
	_speaker = null
	if reply != null:
		reply.hide()


func _name_of(crew: int) -> String:
	if crew not in _crew_names:
		for known: Dictionary in _sim.snapshot().crews:
			_crew_names[known.id] = known.name
	return _crew_names.get(crew, "")
