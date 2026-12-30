class_name StoryReader
extends Node
## Shows what the ship's computer and the crews say. Holds no words and no game rules.
##
## Does nothing at all while `enabled` is false in res://text/voices.json.

## A crew said something. For a log or a screen reader, because map labels cannot be read out.
signal crew_replied(crew: int, text: String)

## How long a crew's reply stays, in seconds. The time stops while the game is paused.
const REPLY_TIME := 3.0
## How far above a crew its reply is, in the label's own pixels, to clear the crew's number.
const REPLY_GAP := 70.0

## Where the lines go. Set these before `watch`.
var opening: Label
var above_report: Label
var below_report: Label

## Gives the moving node of a crew by its id, or null. Replies hang from it.
var crew_node := Callable()

var _sim: SimLink
var _lines: StoryLines
var _moments := StoryMoments.new()
var _crew_names: Dictionary[int, String] = {}
## The line in each label, kept so that it can change with the language.
var _shown: Dictionary[Label, Dictionary] = {}
## The one reply on the map. Only one crew talks at a time, so that replies never overlap.
var _reply_label: MapLabel


## Starts listening to a run. Tests pass their own `lines`.
func watch(sim: SimLink, lines := StoryLines.from_file()) -> void:
	for label: Label in [opening, above_report, below_report]:
		_show(label, {})
	if not lines.enabled:
		return
	_sim = sim
	_lines = lines
	StoryLines.load_words()
	for label: Label in [opening, above_report, below_report]:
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


func _on_started(_run_seed: int) -> void:
	_remove_reply()
	_crew_names.clear()
	_clear()
	_lines.start_run()
	if _sim.was_continued:
		_moments.continue_run(_sim.steps_per_second(), _sim.snapshot())
		return
	_moments.start_run(_sim.steps_per_second())
	_say(_moments.opening())


func _on_event(event: Dictionary) -> void:
	var crew: int = event.get("crew", 0)
	var crew_name := _name_of(crew) if crew != 0 else ""
	if event.type == "phase_started" and event.phase == "warning":
		_clear()
	elif event.type == "crew_ordered":
		# The opening line makes way as soon as the player gets to work.
		_show(opening, {})
	_say(_moments.for_tally(event, crew_name))
	if crew != 0:
		var moments := _moments.for_crew(event, crew_name)
		# Good news does not talk over a crew that is hurt or answering an order.
		if event.type != "crew_saved" or not is_instance_valid(_reply_label):
			_reply(crew, _lines.pick(moments, _moments.fall))


func _on_pace_changed(paused: bool, _speed: int) -> void:
	if is_instance_valid(_reply_label):
		(_reply_label.get_child(0) as Timer).paused = paused


func _say(moments: Array[Dictionary]) -> void:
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
	if line.is_empty():
		return
	var text := StoryLines.words(line)
	crew_replied.emit(crew, text)
	var node: Node3D = crew_node.call(crew) if crew_node.is_valid() else null
	if node == null:
		return
	_remove_reply()
	var label := MapLabel.new(text, 9.0)
	label.offset.y = REPLY_GAP
	# In front of other words on the map.
	label.render_priority = 2
	label.outline_render_priority = 1
	var timer := Timer.new()
	timer.one_shot = true
	timer.autostart = true
	timer.wait_time = REPLY_TIME
	timer.paused = _sim.paused
	timer.timeout.connect(label.queue_free)
	label.add_child(timer)
	node.add_child(label)
	_reply_label = label


func _remove_reply() -> void:
	if is_instance_valid(_reply_label):
		_reply_label.queue_free()
	_reply_label = null


func _name_of(crew: int) -> String:
	if crew not in _crew_names:
		for known: Dictionary in _sim.snapshot().crews:
			_crew_names[known.id] = known.name
	return _crew_names.get(crew, "")
