class_name UpgradeCard
extends Button
## One upgrade that the player can pick. The whole card is the button.

const EDGE := 12

var _room := MarginContainer.new()
var _rows := VBoxContainer.new()


func _init(upgrade: String, about: String, fits: bool) -> void:
	name = "Card_" + upgrade
	accessibility_name = " ".join([LastingWords.title(upgrade) + ".", LastingWords.say("fits") + "." if fits else "", about])
	for side: String in ["left", "top", "right", "bottom"]:
		_room.add_theme_constant_override("margin_" + side, EDGE)
	_room.set_anchors_preset(Control.PRESET_TOP_WIDE)
	add_child(_room)
	_room.add_child(_rows)
	_add_label(LastingWords.title(upgrade), &"TitleLabel")
	if fits:
		# In words and with its own colour, so that neither has to be seen alone.
		_add_label(LastingWords.say("fits"), &"SmallLabel").add_theme_color_override(&"font_color", Palette.LAMP)
	_add_label(about, &"")
	for part: Control in [_room, _rows]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
	# A button does not grow with what lies on it.
	_room.minimum_size_changed.connect(_fit)


func _add_label(text: String, type: StringName) -> Label:
	var label := Label.new()
	label.text = text
	label.theme_type_variation = type
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_rows.add_child(label)
	return label


func _fit() -> void:
	custom_minimum_size.y = maxf(_room.get_combined_minimum_size().y, 48.0)
