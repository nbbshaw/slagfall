class_name WeatherPanel
extends PanelContainer
## Says which weather is here or comes with the next fall, and what it does.

## By kind.
const ICONS: Dictionary[String, Texture2D] = {
	"acid_fog": preload("res://art/icons/acid_fog.svg"),
	"cold_snap": preload("res://art/icons/cold_snap.svg"),
	"dust_storm": preload("res://art/icons/dust_storm.svg"),
	# Points east, and turns with the wind.
	"gale": preload("res://art/icons/gale.svg"),
	"solar_flare": preload("res://art/icons/solar_flare.svg"),
}
const ICON_SIZE := 28.0
const WIDTH := 240.0

var _icon := TextureRect.new()
## Holds the icon, because a container would undo its turn.
var _icon_place := Control.new()
var _title := Label.new()
var _text := Label.new()


func _init() -> void:
	name = "WeatherPanel"
	size_flags_vertical = 0
	var row := HBoxContainer.new()
	_icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_icon_place.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_icon_place.add_child(_icon)
	var lines := VBoxContainer.new()
	_title.name = "WeatherTitle"
	_text.name = "WeatherText"
	_text.theme_type_variation = &"SmallLabel"
	# Both change only when the weather does, so a screen reader says them once.
	for label: Label in [_title, _text]:
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.accessibility_live = AccessibilityServer.LIVE_POLITE
		lines.add_child(label)
	for part: Control in [row, lines, _icon_place, _icon]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(_icon_place)
	row.add_child(lines)
	add_child(row)
	hide()


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	_icon_place.custom_minimum_size = Vector2.ONE * ICON_SIZE * TextSize.factor
	_icon.size = _icon_place.custom_minimum_size
	_icon.pivot_offset = _icon.size / 2.0
	var taken := get_theme_stylebox(&"panel").get_minimum_size().x + _icon_place.custom_minimum_size.x + 8.0
	for label: Label in [_title, _text]:
		label.custom_minimum_size.x = minf(WIDTH * TextSize.factor, SafeArea.room(self).x - taken)


## Too small to show the weather of a later fall while slag is on its way.
func is_small_screen() -> bool:
	var screen := get_viewport_rect().size
	return minf(screen.x, screen.y) < OrderBar.SMALL_SCREEN


## `weather` and `power` are the snapshot's parts about them, or empty.
func show_weather(weather: Dictionary, power: Dictionary = {}, has_waves := false) -> void:
	var lasting := after_flare(power) if weather.is_empty() else ""
	visible = not weather.is_empty() or not lasting.is_empty()
	if not visible:
		return
	var kind: String = weather.get("kind", "solar_flare")
	_icon.texture = ICONS[kind]
	_icon.rotation = wind(weather.blows_to).angle() if kind == "gale" else 0.0
	if weather.is_empty():
		_title.text = tr("weather.solar_flare.passed")
		_text.text = tr("weather.solar_flare.lasts")
		return
	_title.text = _say(weather, "here" if weather.is_here else "forecast")
	# Shorter once it is here, because then the map itself shows which places are safe.
	_text.text = _say(weather, "harm" if weather.is_here else "effect") + _to_machines(weather, has_waves)


## What the weather is and when, and then all that it does.
func words(weather: Dictionary, has_waves := false) -> String:
	return _say(weather, "here" if weather.is_here else "forecast") + "\n" + _say(weather, "effect") + _to_machines(weather, has_waves)


func _to_machines(weather: Dictionary, has_waves: bool) -> String:
	return " " + tr("weather.solar_flare.machines") if has_waves and weather.kind == "solar_flare" else ""


## The harm of a flare lasts through the calm after its fall. Empty at any other time.
func after_flare(power: Dictionary) -> String:
	if not power.get("weakened_by_flare", false):
		return ""
	return tr("weather.solar_flare.passed") + "\n" + tr("weather.solar_flare.lasts")


func _say(weather: Dictionary, what: String) -> String:
	# The numbers of each kind have their own names in the snapshot, and its words use them.
	var words := weather
	if weather.kind == "gale":
		words = weather.merged({"way": tr("weather.gale.way." + weather.blows_to),
				"metres": roundi(weather.most_drift / Ground.UNITS_PER_METRE)})
	return tr("weather.%s.%s" % [weather.kind, what]).format(words)


## The way that a compass word of the simulation points on the map, 1 long.
static func wind(blows_to: String) -> Vector2:
	return Vector2.from_angle(TAU / MapTargets.DIRECTIONS.size() * MapTargets.DIRECTIONS.find(blows_to))
