class_name UpgradePanel
extends PlacingPanel
## Says what an upgrade changes, with the button that pays for it. Where there is a choice, a
## button for each part comes first.

signal part_pressed(upgrade: String)
signal fit_pressed

const PART_WIDTH := 80.0
## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 236.0
## The same beside three parts.
const BESIDE_THREE := 156.0

var _parts: Array[Button] = []

@onready var _fit_button: Button = %FitUpgrade


func _ready() -> void:
	super()
	_fit_button.pressed.connect(fit_pressed.emit)


func fit_text() -> void:
	super()
	for button in _parts:
		TextSize.wrap_button(button, SafeArea.room(self).x, PART_WIDTH)


## `parts` is everything to choose from, and `seen` the one that `words` are about.
func show_parts(parts: Array, seen: Dictionary, words: String, allowed: bool) -> void:
	while _parts.size() < parts.size():
		_parts.append(_new_part_button())
	for index in _parts.size():
		var button := _parts[index]
		button.visible = parts.size() > 1 and index < parts.size()
		if not button.visible:
			continue
		var upgrade: String = parts[index].upgrade
		button.name = "Part_" + upgrade
		button.set_pressed_no_signal(upgrade == seen.upgrade)
		if button.get_meta(&"upgrade", "") != upgrade:
			button.set_meta(&"upgrade", upgrade)
			button.text = UpgradeWords.title(upgrade)
			TextSize.wrap_button(button, SafeArea.room(self).x, PART_WIDTH)
	# A choice says on its buttons what the words are about.
	var wide := BESIDE_THREE if parts.size() > 2 else WIDE
	_say(words if parts.size() > 1 else UpgradeWords.title(seen.upgrade) + ". " + words,
			wide if _has_width_to_spare() else WIDTH)
	_fit_button.text = UpgradeWords.price(seen)
	_fit_button.disabled = not allowed
	_appear()


## In large text, wide words would push the button that pays out of sight.
func _has_width_to_spare() -> bool:
	return get_viewport_rect().size.y < StatusPanel.LOW_SCREEN and TextSize.factor < 1.5


func _new_part_button() -> Button:
	var button := Button.new()
	button.toggle_mode = true
	button.theme_type_variation = &"ChoiceButton"
	button.custom_minimum_size = Vector2(PART_WIDTH, 48)
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.pressed.connect(func() -> void: part_pressed.emit(button.get_meta(&"upgrade")))
	add_child(button)
	move_child(button, _parts.size())
	return button
