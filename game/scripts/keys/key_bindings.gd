class_name KeyBindings
## Which keys do what. The keys a new player starts with are the actions in the project
## settings. This changes them, saves the changes on the device and puts them back.
##
## To add an action: add it to the project settings, and its name to text/keys.csv. The
## key settings then list it by themselves.

## Each action has room for this many keys.
const SLOTS := 2
## Buttons that show their key join this group and have the action's name as "action".
const HINTS := &"key_hints"
const SECTION := "keys"
## Actions that do nothing while their feature is off, with the file in `data/` that says so,
## and after a slash the part of it, if that is not the whole file.
const FEATURES: Dictionary[StringName, String] = {
	&"build": "buildings",
	&"remove_building": "buildings",
	&"move_gun": "guns",
	&"load_gun": "guns/powder",
	&"question": "questions",
	&"beacon": "beacon",
	&"belt": "chains",
	&"belt_first": "splits",
	&"road": "roads",
	&"walls": "walls",
	&"upgrade": "upgrades",
	&"fit_upgrade": "upgrades",
	&"level_up": "levels",
	&"level_with_goods": "levels/goods_discount",
	&"order_metal": "supply_orders",
	&"order_relief": "supply_orders",
	&"order_shield": "supply_orders",
	&"truck": "trucks",
	&"ride": "trucks",
	&"repair_truck": "trucks",
	&"hire": "hiring",
	&"fetch": "fetching",
	&"charge": "charges",
	&"memorial": "loss",
	&"rigs": "fighters",
	&"buy_rig": "fighters",
}


## Every action a player can change, in the order of the project settings.
static func actions() -> Array[StringName]:
	var found: Array[StringName] = []
	for property in ProjectSettings.get_property_list():
		var name: String = property.name
		if name.begins_with("input/") and not name.begins_with("input/ui_"):
			found.append(StringName(name.trim_prefix("input/")))
	return found


## Whether an action belongs in the key settings. One of a feature that is off does not.
static func is_used(action: StringName) -> bool:
	if action not in FEATURES:
		return true
	var parts := FEATURES[action].split("/")
	var data: Variant = JSON.parse_string(FileAccess.get_file_as_string("res://data/%s.json" % parts[0]))
	for part in parts.slice(1):
		if data is not Dictionary or not data.get("on", true):
			return false
		data = data.get(part)
	return data is Dictionary and data.get("on", true)


## The keys of an action, by their place on the keyboard.
static func keys_of(action: StringName) -> Array[Key]:
	var keys: Array[Key] = []
	for event in InputMap.action_get_events(action):
		if event is InputEventKey:
			keys.append(event.physical_keycode)
	return keys


## Puts saved keys into effect, when the game starts.
static func apply_saved(tree: SceneTree) -> void:
	InputMap.load_from_project_settings()
	var saved := {}
	var taken: Array[Key] = []
	for action in actions():
		var value: Variant = Settings.read(SECTION, action, null)
		if value is not Array:
			continue
		var keys := _sound_keys(value, taken)
		# An empty entry is an action that lost its key. One with nothing sound in it is damaged.
		if keys.is_empty() and not value.is_empty():
			continue
		saved[action] = true
		taken.append_array(keys)
		_set_keys(action, keys)
	# An update may bring an action whose first keys the player already uses for another.
	for action in actions():
		if action in saved:
			for other in actions():
				if other not in saved:
					_set_keys(other, keys_of(other).filter(
							func(key: Key) -> bool: return key not in keys_of(action)))
	show_hints(tree)


## Gives an action a key in one of its slots. Returns the action that lost this key, or
## nothing. A key never does two things.
static func change(tree: SceneTree, action: StringName, slot: int, key: Key) -> StringName:
	var loser := &""
	for other in actions():
		if other != action and key in keys_of(other):
			loser = other
			_set_keys(other, keys_of(other).filter(func(old: Key) -> bool: return old != key))
	var keys := keys_of(action)
	if key not in keys:
		if slot < keys.size():
			keys[slot] = key
		else:
			keys.append(key)
		_set_keys(action, keys)
	_save()
	show_hints(tree)
	return loser


## Puts back the keys that a new player starts with.
static func reset(tree: SceneTree) -> void:
	InputMap.load_from_project_settings()
	_save()
	show_hints(tree)


## Whether an action can have this key. Keys that only change other keys cannot be used, and
## neither can the back button of a phone.
static func can_use(key: Key) -> bool:
	return key == key & KEY_CODE_MASK and not OS.get_keycode_string(key).is_empty() and key not in [
			KEY_NONE, KEY_SHIFT, KEY_CTRL, KEY_ALT, KEY_META, KEY_CAPSLOCK, KEY_NUMLOCK, KEY_SCROLLLOCK,
			KEY_BACK, KEY_UNKNOWN]


## Whether a key press goes to the button in focus. Godot passes it on afterwards, so
## whoever reads keys must ask this, or the key does its other job too.
static func presses_button(viewport: Viewport, event: InputEvent) -> bool:
	return viewport.gui_get_focus_owner() is BaseButton and event.is_action(&"ui_accept")


## What is printed on a key, on the player's own keyboard.
static func label(key: Key) -> String:
	var printed := key
	var on_number_pad := key == KEY_KP_ENTER or (key >= KEY_KP_MULTIPLY and key <= KEY_KP_9)
	# Phones, and tests without a window, cannot tell which layout a keyboard has.
	if not on_number_pad and not OS.has_feature("mobile") and DisplayServer.get_name() != "headless":
		printed = DisplayServer.keyboard_get_label_from_physical(key)
	var name := OS.get_keycode_string(printed if printed != KEY_NONE else key)
	var text_key := "keys.key." + name.to_lower().replace(" ", "_")
	var text := TranslationServer.translate(text_key)
	return name if text == text_key else String(text)


static func action_name(action: StringName) -> String:
	return TranslationServer.translate("keys.action." + action)


## Shows an action's key when the mouse rests on its button.
static func add_hint(button: Button, action: StringName) -> void:
	button.set_meta(&"action", action)
	button.add_to_group(HINTS)
	_show_hint(button)


static func show_hints(tree: SceneTree) -> void:
	for button: Button in tree.get_nodes_in_group(HINTS):
		_show_hint(button)


static func _show_hint(button: Button) -> void:
	var keys := keys_of(button.get_meta(&"action"))
	button.tooltip_text = "" if keys.is_empty() or OS.has_feature("mobile") else (
			String(TranslationServer.translate("keys.hint")).format({"key": label(keys[0])}))


static func _set_keys(action: StringName, keys: Array[Key]) -> void:
	InputMap.action_erase_events(action)
	for key in keys:
		var event := InputEventKey.new()
		event.physical_keycode = key
		InputMap.action_add_event(action, event)


## Leaves out anything in a saved entry that is not a key, or that another action has.
static func _sound_keys(saved: Array, taken: Array[Key]) -> Array[Key]:
	var keys: Array[Key] = []
	for value: Variant in saved:
		if value is int and can_use(value) and value not in taken and value not in keys and keys.size() < SLOTS:
			keys.append(value as Key)
	return keys


static func _starting_keys(action: StringName) -> Array[Key]:
	var keys: Array[Key] = []
	for event: InputEvent in ProjectSettings.get_setting("input/" + action).events:
		if event is InputEventKey:
			keys.append(event.physical_keycode)
	return keys


## Saves only the actions that differ, so that players get later improvements to the rest.
static func _save() -> void:
	Settings.clear(SECTION)
	for action in actions():
		if keys_of(action) != _starting_keys(action):
			Settings.write(SECTION, action, Array(keys_of(action), TYPE_INT, &"", null))
