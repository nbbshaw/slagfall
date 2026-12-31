class_name KeyPanel
extends VBoxContainer
## Lists every action with its keys, and changes them. A settings screen shows this inside
## its own scroll area.

## The action and slot that wait for a key, or nothing.
var _waiting := &""
var _slot := 0
## The buttons of each action, one for each slot.
var _buttons: Dictionary[StringName, Array] = {}

## Stands under the row that was changed last, because the rows scroll.
@onready var _message: Label = %Message
@onready var _reset: Button = %Reset
@onready var _rows: Container = %Rows


## Puts saved keys into effect, when the game starts.
static func apply_saved(tree: SceneTree) -> void:
	KeyBindings.apply_saved(tree)


func _ready() -> void:
	for action in KeyBindings.actions():
		if KeyBindings.is_used(action):
			_add_row(action)
	_reset.pressed.connect(_on_reset_pressed)
	visibility_changed.connect(_stop_waiting)
	_show_keys()


# Reads the key before anything else can, so that a new key never also does its old job.
func _input(event: InputEvent) -> void:
	if _waiting.is_empty():
		return
	if event is InputEventMouseButton and event.pressed or event is InputEventScreenTouch and event.pressed:
		_stop_waiting()
	elif event is InputEventKey:
		get_viewport().set_input_as_handled()
		if event.pressed and not event.echo:
			_take(event)


func _take(event: InputEventKey) -> void:
	var action := _waiting
	# Escape always leaves things as they are, except for the action that starts with it.
	if event.physical_keycode == KEY_ESCAPE and action != &"cancel":
		_stop_waiting()
		return
	if not KeyBindings.can_use(event.physical_keycode):
		return
	_waiting = &""
	var loser := KeyBindings.change(get_tree(), action, _slot, event.physical_keycode)
	var words := {"key": KeyBindings.label(event.physical_keycode), "action": KeyBindings.action_name(action)}
	# An action that is not in the list has nothing to miss yet.
	if loser.is_empty() or not KeyBindings.is_used(loser):
		_say(tr("keys.changed").format(words))
	else:
		words["other"] = KeyBindings.action_name(loser)
		var left := KeyBindings.keys_of(loser)
		_say(tr("keys.taken_last" if left.is_empty() else "keys.taken").format(words))
	_show_keys()


func _add_row(action: StringName) -> void:
	var row := HFlowContainer.new()
	var name_label := Label.new()
	name_label.text = KeyBindings.action_name(action)
	name_label.custom_minimum_size = Vector2(240, 48)
	name_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	name_label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	row.add_child(name_label)
	_buttons[action] = []
	for slot in KeyBindings.SLOTS:
		var button := Button.new()
		button.name = "%s_%d" % [action, slot + 1]
		button.custom_minimum_size = Vector2(128, 48)
		button.pressed.connect(_wait_for_key.bind(action, slot))
		row.add_child(button)
		_buttons[action].append(button)
	_rows.add_child(row)


func _wait_for_key(action: StringName, slot: int) -> void:
	_waiting = action
	_slot = slot
	_rows.move_child(_message, -1)
	_rows.move_child(_message, (_buttons[action][slot] as Button).get_parent().get_index() + 1)
	_say(tr("keys.press").format({"action": KeyBindings.action_name(action)}))
	_show_keys()


func _stop_waiting() -> void:
	if _waiting.is_empty():
		return
	_waiting = &""
	_say(tr("keys.unchanged"))
	_show_keys()


func _on_reset_pressed() -> void:
	KeyBindings.reset(get_tree())
	_rows.move_child(_message, -1)
	_say(tr("keys.reset_done"))
	_show_keys()


## Shows a message, and scrolls to it once the rows have made room.
func _say(text: String) -> void:
	_message.text = text
	_message.show()
	await get_tree().process_frame
	if not is_inside_tree():
		return
	var above := get_parent()
	while above != null and above is not ScrollContainer:
		above = above.get_parent()
	if above != null:
		(above as ScrollContainer).ensure_control_visible(_message)


func _show_keys() -> void:
	for action in _buttons:
		var keys := KeyBindings.keys_of(action)
		for slot in KeyBindings.SLOTS:
			var button: Button = _buttons[action][slot]
			var key := KeyBindings.label(keys[slot]) if slot < keys.size() else tr("keys.none")
			button.text = tr("keys.waiting") if action == _waiting and slot == _slot else key
			button.accessibility_name = tr("keys.button.%d" % (slot + 1)).format(
					{"action": KeyBindings.action_name(action), "key": key})
