class_name StatusPanel
extends PanelContainer
## Says what the fall is doing and what is in store.

## The line with what is in store was pressed.
signal stores_pressed

## A finger needs this much height, at any text size.
const LEAST_TOUCH := 48.0
## A press that moves further than this scrolls.
const MOST_SLIP := 12.0
## A screen lower than this is a phone on its side, in layout units.
const LOW_SCREEN := 480.0

## Where the story reader greets the player as a run opens. Hidden while the story is off.
@onready var story_opening: Label = %StoryOpening

## Whether the line that only testers need shows. It would take room from what players need.
var for_testers := false:
	set(value):
		for_testers = value
		_show_status_line()

var _status_is_for_testers := false
## Where a press on the stores began, on the screen. INF while there is none.
var _pressed_at := Vector2.INF
var _short_phase := ""

## What the labels were last fitted to. Snapshots come ten times a second, and measuring text
## costs more than all the rest of them here.
var _fitted := []

## The clock. It stays in view when the rest of the panel scrolls away.
@onready var phase: Label = %Phase
@onready var _forecast: Label = %Forecast
@onready var _calm: Label = %Calm
@onready var _stores: Label = %Stores
@onready var _goods: Label = %Goods
@onready var _status: Label = %Status
@onready var _lines: Control = $Lines


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)


func _gui_input(event: InputEvent) -> void:
	# A touch comes as a mouse button too.
	if not (event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT):
		return
	var at: Vector2 = global_position + event.position
	if event.pressed:
		var line := _stores.get_global_rect()
		if _goods.visible:
			line = line.merge(_goods.get_global_rect())
		var touch := line.grow_individual(0.0, maxf(LEAST_TOUCH - line.size.y, 0.0) / 2.0, 0.0, maxf(LEAST_TOUCH - line.size.y, 0.0) / 2.0)
		_pressed_at = at if _stores.visible and touch.has_point(at) else Vector2.INF
	elif _pressed_at.is_finite():
		if at.distance_to(_pressed_at) <= MOST_SLIP:
			stores_pressed.emit()
		_pressed_at = Vector2.INF


## Lets a line wrap when it is wider than the screen.
func fit_text() -> void:
	_fitted = [phase.text, _stores.text, _goods.text]
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	for line: Label in [phase, _stores, _goods]:
		TextSize.wrap(line, room)
	_status.custom_minimum_size.x = minf(280.0 * TextSize.factor, room)
	# Keeps its width while that line is hidden.
	_lines.custom_minimum_size.x = _status.custom_minimum_size.x
	# A phone on its side has little height, so there it gets wider, but not as far as the middle.
	var width := 280.0 * TextSize.factor
	if get_viewport_rect().size.y < LOW_SCREEN:
		width = maxf(width, room * 0.42)
	for line: Label in [_forecast, _calm]:
		line.custom_minimum_size.x = minf(width, room)


## With large text on a low screen, only the clock and the stores show, and the rest scrolls.
func put_stores_first(on: bool) -> void:
	if (_stores.get_index() == 1) != on:
		_lines.move_child(_stores, 1 if on else _forecast.get_index())


## The height of the clock and the stores.
func least_height() -> float:
	return (phase.get_combined_minimum_size().y + _lines.get_theme_constant(&"separation")
			+ _stores.get_combined_minimum_size().y + get_theme_stylebox(&"panel").get_minimum_size().y)


## `testing` is for what tells a player nothing. It shows only while `for_testers` is on.
func show_status(text: String, testing := false) -> void:
	_status.text = text
	_status_is_for_testers = testing
	_show_status_line()


func _show_status_line() -> void:
	_status.visible = for_testers or not _status_is_for_testers


func phase_text() -> String:
	return phase.text


## The clock in one line, also in large text on a narrow phone.
func short_phase() -> String:
	return _short_phase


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
	_goods.text = ChargeWords.stores(snapshot)
	_goods.visible = not _goods.text.is_empty()
	if _goods.visible:
		_goods.text = tr("stores.more").format({"words": _goods.text})
	# Changes of the screen or the text size call fit_text() themselves.
	if _fitted != [phase.text, _stores.text, _goods.text]:
		fit_text()


## What the last salvage of a run adds to its name: the slag is over, and perhaps the danger. A
## region with stages is won once it is in the last one, so before that it adds nothing.
static func _how_it_ends(snapshot: Dictionary) -> String:
	if snapshot.fall < snapshot.last_fall or snapshot.get("stages", {}).get("stage", "settle") != "settle":
		return ""
	var waves: Dictionary = snapshot.get("waves", {})
	return ".last" if waves.get("here") == null and waves.get("coming") == null else ".wave"


## `waiting` takes the place of the clock while something holds it up.
func _show_phase(snapshot: Dictionary, seconds_left: int, waiting: String) -> void:
	var key: String = "over" if snapshot.outcome != null else "salvage" + _how_it_ends(snapshot) if snapshot.phase == "salvage" else snapshot.phase
	var details := {"fall": snapshot.fall, "last_fall": snapshot.last_fall,
			"time": "%d:%02d" % [seconds_left / 60, seconds_left % 60]}
	phase.text = waiting if not waiting.is_empty() else tr("screen.phase." + key).format(details)
	_short_phase = waiting if not waiting.is_empty() else tr("screen.phase.short." + key).format(details)
	var colour := Palette.shown(Palette.DANGER) if snapshot.phase in ["warning", "fall"] else Palette.HULL_LIGHT
	var is_danger: bool = snapshot.phase in ["warning", "fall"]
	var plate := &"" if not is_danger else &"WarningPanelFriendly" if Palette.colour_blind_friendly else &"WarningPanel"
	if theme_type_variation != plate:
		theme_type_variation = plate
	# Setting it again would lay out the text again.
	if not phase.has_theme_color_override("font_color") or phase.get_theme_color("font_color") != colour:
		phase.add_theme_color_override("font_color", colour)
	phase.show()
