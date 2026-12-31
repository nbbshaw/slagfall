class_name OrderBar
extends HFlowContainer
## A button for each crew, and one for each order that needs no place on the map.

signal crew_pressed(crew: int)
signal shelter_pressed
signal treat_pressed
signal repair_pad_pressed
signal repair_shield_pressed
signal build_shield_pressed
signal cancel_pressed

## Wide enough for a crew's name at the normal text size.
const CREW_WIDTH := 104.0
## Below this width or height, in layout units, a feature's panel can take the place of the crews.
const SMALL_SCREEN := 480.0

## While true, the crews and New shield make room for a feature's panel on a small screen, so
## that the map does not have to. Cancel brings them back.
var makes_room := false:
	set(on):
		makes_room = on
		_make_room()

## A few signs for some crews by id, which stand before what the crew is doing.
var crew_notes: Dictionary[int, String] = {}

@onready var _crews: Container = %Crews
@onready var _actions: Container = %Actions
@onready var _shelter: Button = %Shelter
@onready var _treat: Button = %Treat
@onready var _repair_pad: Button = %RepairPad
@onready var _repair_shield: Button = %RepairShield
@onready var _build_shield: Button = %BuildShield
@onready var _cancel: Button = %Cancel


func _ready() -> void:
	_shelter.pressed.connect(shelter_pressed.emit)
	_treat.pressed.connect(treat_pressed.emit)
	_repair_pad.pressed.connect(repair_pad_pressed.emit)
	_repair_shield.pressed.connect(repair_shield_pressed.emit)
	_build_shield.pressed.connect(build_shield_pressed.emit)
	_cancel.pressed.connect(cancel_pressed.emit)
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(_make_room)


## Puts a feature's panel above the orders, below the crews.
func add_panel(panel: Control) -> void:
	add_child(panel)
	move_child(panel, _actions.get_index())


## Puts a feature's button after the others, before Cancel.
func add_button(button: Button) -> void:
	_actions.add_child(button)
	_actions.move_child(button, _cancel.get_index())


func _make_room() -> void:
	var screen := get_viewport_rect().size
	var roomy := not makes_room or minf(screen.x, screen.y) >= SMALL_SCREEN
	_crews.visible = roomy
	_build_shield.visible = roomy


func fit_text() -> void:
	for button: Button in _crews.get_children():
		button.custom_minimum_size.x = CREW_WIDTH * TextSize.factor


func show_snapshot(snapshot: Dictionary) -> void:
	_build_shield.text = tr("screen.order.new_shield").format(
			{"metal": snapshot.shield_metal_cost, "rare": snapshot.shield_rare_metal_cost})
	_treat.text = tr("screen.order.treat").format({"rare": snapshot.treatment_cost})
	# Greyed out while there is nothing to repair.
	_repair_pad.disabled = snapshot.pad.health >= snapshot.pad.max_health
	_repair_shield.disabled = not snapshot.shields.any(
			func(shield: Dictionary) -> bool: return shield.health < shield.max_health)
	_show_crews(snapshot.crews)


## A crew that is down can only be treated, and only at times. New shield comes first, so
## that it stays in place whatever is chosen.
func show_choice(crew: int, crew_down: bool, can_be_treated: bool, shield: int, building: bool,
		other: bool) -> void:
	for button: Button in _crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") == crew)
	_build_shield.set_pressed_no_signal(building)
	_cancel.visible = shield != 0 or building or other
	_treat.visible = can_be_treated
	for order: Button in [_shelter, _repair_pad, _repair_shield]:
		order.visible = crew != 0 and not crew_down


## One button for each crew, with its health and what it is doing.
func _show_crews(crews: Array) -> void:
	while _crews.get_child_count() > crews.size():
		var extra := _crews.get_child(-1)
		_crews.remove_child(extra)
		extra.queue_free()
	for index in crews.size():
		var crew: Dictionary = crews[index]
		if index == _crews.get_child_count():
			_crews.add_child(_new_crew_button())
		var button: Button = _crews.get_child(index)
		button.name = "Crew%d" % crew.id
		button.set_meta("crew", crew.id)
		var task := tr(_task(crew))
		if crew.id in crew_notes:
			# The note first, because a narrow button cuts off the end.
			task = tr("screen.crew.task.note").format({"note": crew_notes[crew.id], "task": task})
		button.text = tr("screen.crew.button").format(
				{"number": crew.id, "crew": crew.name, "health": crew.health, "task": task})


func _new_crew_button() -> Button:
	var button := Button.new()
	button.theme_type_variation = &"CrewButton"
	button.toggle_mode = true
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.custom_minimum_size = Vector2(CREW_WIDTH * TextSize.factor, 48)
	button.clip_text = true
	button.pressed.connect(func() -> void: crew_pressed.emit(button.get_meta("crew")))
	return button


func _task(crew: Dictionary) -> String:
	if crew.health == 0:
		return "screen.crew.task.down"
	if CrewShape.is_sheltered(crew):
		return "screen.crew.task.safe"
	return "screen.crew.task." + crew.task
