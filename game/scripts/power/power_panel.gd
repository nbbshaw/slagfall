class_name PowerPanel
extends PanelContainer
## Says that shields lack power, and what that costs, for as long as it is so.

const WIDTH := 240.0

var _title := Label.new()
var _text := Label.new()


func _init() -> void:
	name = "PowerPanel"
	size_flags_vertical = 0
	var lines := VBoxContainer.new()
	lines.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_title.name = "PowerTitle"
	_text.name = "PowerText"
	_text.theme_type_variation = &"SmallLabel"
	for label: Label in [_title, _text]:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		lines.add_child(label)
	add_child(lines)
	hide()


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	var taken := get_theme_stylebox(&"panel").get_minimum_size().x
	for label: Label in [_title, _text]:
		label.custom_minimum_size.x = minf(WIDTH * TextSize.factor, SafeArea.room(self).x - taken)


## `power` is the snapshot's part about it.
func show_power(power: Dictionary) -> void:
	visible = power.is_short
	if visible:
		_title.text = tr("power.short")
		_text.text = effect(power)


## How much is missing, and what it does.
func effect(power: Dictionary) -> String:
	return tr("power.effect").format({"needed": power.needed, "supply": power.supply, "times": times(power)})


## How many times the usual damage shields take, such as 2 or 1.5.
static func times(power: Dictionary) -> String:
	return str(snappedf(power.short_damage_percent / 100.0, 0.1)).trim_suffix(".0")
