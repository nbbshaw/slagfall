class_name StatusPanel
extends PanelContainer
## Says what the fall is doing and what is in store.

## A screen lower than this is a phone on its side, in layout units.
const LOW_SCREEN := 480.0

## Where the story reader greets the player as a run opens. Hidden while the story is off.
@onready var story_opening: Label = %StoryOpening

## What the labels were last fitted to. Snapshots come ten times a second, and measuring text
## costs more than all the rest of them here.
var _fitted := []

@onready var _phase: Label = %Phase
@onready var _forecast: Label = %Forecast
@onready var _calm: Label = %Calm
@onready var _stores: Label = %Stores
@onready var _status: Label = %Status


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)


## Lets a line wrap when it is wider than the screen.
func fit_text() -> void:
	_fitted = [_phase.text, _stores.text]
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	for line: Label in [_phase, _stores]:
		TextSize.wrap(line, room)
	_status.custom_minimum_size.x = minf(280.0 * TextSize.factor, room)
	# A phone on its side has little height, so there it gets wider, but not as far as the middle.
	var width := 280.0 * TextSize.factor
	if get_viewport_rect().size.y < LOW_SCREEN:
		width = maxf(width, room * 0.42)
	for line: Label in [_forecast, _calm]:
		line.custom_minimum_size.x = minf(width, room)


func show_status(text: String) -> void:
	_status.text = text


func phase_text() -> String:
	return _phase.text


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	var steps_left: int = snapshot.phase_ends_at_step - snapshot.step
	_show_phase(snapshot, ceili(float(steps_left) / steps_per_second), WaveWords.waiting(snapshot, steps_per_second))
	_calm.text = CalmLength.words(snapshot)
	_calm.visible = not _calm.text.is_empty()
	_forecast.text = FallForecast.words(snapshot)
	_forecast.visible = not _forecast.text.is_empty()
	_stores.text = tr("screen.stores").format({"metal": snapshot.metal, "rare": snapshot.rare_metal,
			"health": snapshot.pad.health, "max_health": snapshot.pad.max_health})
	_stores.show()
	# Changes of the screen or the text size call fit_text() themselves.
	if _fitted != [_phase.text, _stores.text]:
		fit_text()


## `waiting` takes the place of the clock while something holds it up.
func _show_phase(snapshot: Dictionary, seconds_left: int, waiting: String) -> void:
	var phase: String = snapshot.phase if snapshot.outcome == null else "over"
	_phase.text = waiting if not waiting.is_empty() else tr("screen.phase." + phase).format({"fall": snapshot.fall, "last_fall": snapshot.last_fall,
			"time": "%d:%02d" % [seconds_left / 60, seconds_left % 60]})
	var colour := Palette.shown(Palette.DANGER) if snapshot.phase in ["warning", "fall"] else Palette.HULL_LIGHT
	# Setting it again would lay out the text again.
	if not _phase.has_theme_color_override("font_color") or _phase.get_theme_color("font_color") != colour:
		_phase.add_theme_color_override("font_color", colour)
	_phase.show()
