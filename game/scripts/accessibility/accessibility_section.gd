class_name AccessibilitySection
extends VBoxContainer
## The part of the settings about text size, colours, movement, automatic pauses and the map list.

const SECTION := "accessibility"
const FALL_RULES := "res://data/falls.json"
const TEXT_SIZES: Array[int] = [100, 115, 130, 150, 175, 200]
## Each switch, by the name it is saved under, with its text.
const SWITCHES: Dictionary[String, String] = {
	"friendly_colours": "accessibility.setting.friendly_colours",
	"less_motion": "accessibility.setting.less_motion",
	"slow_at_warning": "accessibility.setting.slow_at_warning",
	"pause_at_warning": "accessibility.setting.pause_at_warning",
	"pause_to_leave": "accessibility.setting.pause_to_leave",
	"pause_at_report": "accessibility.setting.pause_at_report",
	"map_list": "accessibility.setting.map_list",
}


func _ready() -> void:
	_add_text_sizes()
	for key in SWITCHES:
		if key != "pause_to_leave" or _has_rough_zones():
			_add_switch(key)


## Puts what the player last chose into effect.
static func apply_saved(tree: SceneTree) -> void:
	TextSize.apply(tree, _text_size() / 100.0)
	Palette.colour_blind_friendly = _is_on("friendly_colours")
	Motion.reduced = _is_on("less_motion")
	AccessOptions.slow_at_warning = _is_on("slow_at_warning")
	AccessOptions.pause_at_warning = _is_on("pause_at_warning")
	AccessOptions.pause_to_leave = _is_on("pause_to_leave")
	AccessOptions.pause_at_report = _is_on("pause_at_report")
	AccessOptions.map_list = _is_on("map_list")


## Whether landing zones start out rough in new runs. Otherwise no crew ever has to leave one late.
static func _has_rough_zones() -> bool:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(FALL_RULES))
	return rules.get("rough", {}).get("on", false)


func _add_text_sizes() -> void:
	var label := Label.new()
	label.text = "accessibility.setting.text_size"
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	add_child(label)
	var sizes := HFlowContainer.new()
	add_child(sizes)
	var group := ButtonGroup.new()
	for size in TEXT_SIZES:
		var button := Button.new()
		button.name = "Text%d" % size
		button.theme_type_variation = &"ChoiceButton"
		button.toggle_mode = true
		button.button_group = group
		button.custom_minimum_size = Vector2(64, 48)
		button.text = tr("accessibility.setting.percent").format({"percent": size})
		button.accessibility_name = tr("accessibility.setting.text_size_is").format({"percent": size})
		button.button_pressed = size == _text_size()
		button.pressed.connect(_change.bind("text_size", size))
		sizes.add_child(button)


func _add_switch(key: String) -> void:
	var switch := CheckButton.new()
	switch.name = key.to_pascal_case()
	switch.accessibility_name = tr(SWITCHES[key])
	switch.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	switch.alignment = HORIZONTAL_ALIGNMENT_LEFT
	switch.custom_minimum_size.y = 48
	switch.button_pressed = _is_on(key)
	_describe(switch, key)
	switch.toggled.connect(func(on: bool) -> void:
		_change(key, on)
		_describe(switch, key))
	add_child(switch)


## Says on or off in words, because the switch itself is faint on a dark screen.
func _describe(switch: CheckButton, key: String) -> void:
	switch.text = SWITCHES[key] + (".on" if switch.button_pressed else ".off")


func _change(key: String, value: Variant) -> void:
	Settings.write(SECTION, key, value)
	apply_saved(get_tree())


## A size that is not offered, for example from a changed file, counts as the normal one.
static func _text_size() -> int:
	var size: int = Settings.read(SECTION, "text_size", 100)
	return size if size in TEXT_SIZES else 100


## Everything starts off, except that a warning slows the game, and that less movement follows
## the device until the player chooses. Linux and iPhone do not say, which counts as off.
static func _is_on(key: String) -> bool:
	var normal := key == "slow_at_warning" or (key == "less_motion"
			and DisplayServer.accessibility_should_reduce_animation() == 1)
	return Settings.read(SECTION, key, normal)
