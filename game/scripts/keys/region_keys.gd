class_name RegionKeys
extends Node
## Plays the region screen from the keyboard. Each key does what its button or a tap does.

const SPEEDS: Dictionary[StringName, int] = {&"speed_1": 1, &"speed_2": 2, &"speed_4": 4}
const CREW_KEYS := 9
## How far one press moves the report, as a share of what is in view.
const REPORT_PAGE := 0.8
## The button that each key stands in for, by name.
const BUTTONS: Dictionary[StringName, StringName] = {
	&"pause": &"Pause", &"speed_1": &"Speed1", &"speed_2": &"Speed2", &"speed_4": &"Speed4",
	&"more": &"More", &"start_run": &"Start", &"report": &"ReportButton", &"shelter": &"Shelter",
	&"gather": &"Gather", &"treat": &"Treat", &"repair_pad": &"RepairPad", &"repair_shield": &"RepairShield",
	&"build_shield": &"BuildShield", &"cancel": &"Cancel", &"map_list": &"OpenList", &"question": &"Stake",
}

@export var sim: SimLink
@export var orders: Orders
@export var camera: MapCamera
@export var hud: Hud

@onready var _cross: MapCross = %Cross
@onready var _actions: Dictionary[StringName, Callable] = {
	&"shelter": orders.shelter, &"gather": orders.gather, &"treat": orders.treat, &"repair_pad": orders.repair_pad,
	&"repair_shield": orders.repair_shield, &"build_shield": orders.toggle_new_shield,
	&"map_choose": _choose_place,
}


func _ready() -> void:
	_cross.covered = hud.covered_parts
	for action in BUTTONS:
		KeyBindings.add_hint(hud.find_child(BUTTONS[action], true, false), action)


func _unhandled_key_input(event: InputEvent) -> void:
	# Something such as the settings lies on top.
	if not hud.visible or KeyBindings.presses_button(get_viewport(), event):
		return
	# Leaves shortcuts such as Ctrl+C alone.
	if event.ctrl_pressed or event.meta_pressed or event.alt_pressed or not event.is_pressed():
		return
	if event.is_action_pressed(&"cancel"):
		# The open list closes itself.
		if hud.targets.visible:
			return
		hud.orders.cancel()
	elif event.is_action_pressed(&"pause"):
		hud.pause_pressed.emit()
	elif event.is_action_pressed(&"more"):
		hud.pace.toggle_more()
	elif event.is_action_pressed(&"map_list"):
		_press_list()
	elif event.is_action_pressed(&"run_order"):
		if _can_order():
			hud.press_run_order()
	elif event.is_action_pressed(&"stores"):
		if _can_order():
			hud.status.stores_pressed.emit()
	elif event.is_action_pressed(&"ui_focus_next") and hud.setup.visible:
		# Godot only moves on from a control that already has the keys.
		hud.setup.focus_first()
	elif event.is_action_pressed(&"start_run"):
		_start_run()
	elif event.is_action_pressed(&"report"):
		_press_report()
	elif event.is_action_pressed(&"question"):
		_go_to_question()
	elif event.is_action_pressed(&"report_up"):
		hud.scroll_words(-REPORT_PAGE)
	elif event.is_action_pressed(&"report_down"):
		hud.scroll_words(REPORT_PAGE)
	else:
		for action in SPEEDS:
			if event.is_action_pressed(action):
				hud.speed_pressed.emit(SPEEDS[action])
		for action in _actions:
			if event.is_action_pressed(action) and _can_order():
				_actions[action].call()
		for number in range(1, CREW_KEYS + 1):
			if event.is_action_pressed("crew_%d" % number) and _can_order():
				_choose_crew(number)


## Makes sure that a run is on and its order buttons are in view.
func _can_order() -> bool:
	if not sim.is_running():
		hud.notice.show_notice(tr("screen.pause.nothing_runs"))
		return false
	hud.pace.open_more(false)
	return true


func _choose_crew(number: int) -> void:
	for crew: Dictionary in sim.snapshot().crews:
		if crew.id == number:
			hud.orders.crew_pressed.emit(number)
			return
	hud.notice.show_notice(tr("keys.no_crew").format({"number": number}))


## The first press only shows where the next one will choose.
func _choose_place() -> void:
	if _cross.visible:
		camera.ground_tapped.emit(camera.ground_at(_cross.spot))
	else:
		_cross.place()
		_cross.show()
		hud.notice.show_notice(tr("keys.cross").format({"key": _key_of(&"map_choose")}))


## Presses Start, which asks first when that would end a run or replace a saved one.
func _start_run() -> void:
	if sim.is_running() and sim.snapshot().outcome != null:
		hud.report.play_again_pressed.emit()
	else:
		hud.pace.open_more(true)
		hud.setup.press_start_button()


func _press_report() -> void:
	if hud.report.visible:
		hud.report.press_button()
	else:
		hud.notice.show_notice(tr("keys.no_report"))


## Works even while the setting for the list's button is off, because a key takes no room.
func _press_list() -> void:
	if hud.targets.visible:
		hud.targets.close()
	elif sim.is_running():
		hud.targets.open()
	else:
		hud.notice.show_notice(tr("screen.pause.nothing_runs"))


func _go_to_question() -> void:
	if hud.question.has_question():
		hud.question.focus_first()
	elif sim.snapshot().has("questions"):
		hud.notice.show_notice(tr("questions.none"))


func _key_of(action: StringName) -> String:
	return KeyBindings.label(KeyBindings.keys_of(action)[0])
