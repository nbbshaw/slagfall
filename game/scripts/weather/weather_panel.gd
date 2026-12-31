class_name WeatherPanel
extends PanelContainer
## Says which weather is here or comes with the next fall, and what it does.

## By kind.
const ICONS: Dictionary[String, Texture2D] = {
	"acid_fog": preload("res://art/icons/acid_fog.svg"),
	"cold_snap": preload("res://art/icons/cold_snap.svg"),
	"dust_storm": preload("res://art/icons/dust_storm.svg"),
}
const ICON_SIZE := 28.0
const WIDTH := 240.0

var _icon := TextureRect.new()
var _title := Label.new()
var _text := Label.new()


func _init() -> void:
	name = "WeatherPanel"
	size_flags_vertical = 0
	var row := HBoxContainer.new()
	_icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_icon.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var lines := VBoxContainer.new()
	_title.name = "WeatherTitle"
	_text.name = "WeatherText"
	_text.theme_type_variation = &"SmallLabel"
	# Both change only when the weather does, so a screen reader says them once.
	for label: Label in [_title, _text]:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.accessibility_live = AccessibilityServer.LIVE_POLITE
		lines.add_child(label)
	for part: Control in [row, lines, _icon]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(_icon)
	row.add_child(lines)
	add_child(row)
	hide()


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	_icon.custom_minimum_size = Vector2.ONE * ICON_SIZE * TextSize.factor
	var taken := get_theme_stylebox(&"panel").get_minimum_size().x + _icon.custom_minimum_size.x + 8.0
	for label: Label in [_title, _text]:
		label.custom_minimum_size.x = minf(WIDTH * TextSize.factor, SafeArea.room(self).x - taken)


## `weather` is the snapshot's part about it, or empty.
func show_weather(weather: Dictionary) -> void:
	visible = not weather.is_empty()
	if visible:
		var is_here: bool = weather.is_here
		_icon.texture = ICONS[weather.kind]
		_title.text = _say(weather, "here" if is_here else "forecast")
		# Shorter once it is here, because then the map itself shows which places are safe.
		_text.text = _say(weather, "harm" if is_here else "effect")


## What the weather is and when, and then all that it does.
func words(weather: Dictionary) -> String:
	return _say(weather, "here" if weather.is_here else "forecast") + "\n" + _say(weather, "effect")


func _say(weather: Dictionary, what: String) -> String:
	# The numbers of each kind have their own names in the snapshot, and its words use them.
	return tr("weather.%s.%s" % [weather.kind, what]).format(weather)
