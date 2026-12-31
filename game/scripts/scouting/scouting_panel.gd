class_name ScoutingPanel
extends PanelContainer
## Says how much of the region has been seen, and what is still coming out of sight.

## The width of the words beside another panel, at the normal text size. Narrow, so that messages
## keep their place beside it on a phone held sideways.
const WIDTH := 150.0
## A screen narrower than this puts the panel below the others, where it can be wide and low.
const NARROW_SCREEN := 520.0
## On a low screen that is narrower than this, only the line that matters most now fits below
## the others. The list of the map still says all of it.
const SMALL_SCREEN := 800.0

var _snapshot := {}

@onready var _row: Container = %ScoutingWords


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(_fit_screen)


## A turned phone may have room for more, or for less.
func _fit_screen() -> void:
	if visible:
		_say(_lines(_snapshot, _is_small()))
	fit_text()


func fit_text() -> void:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	var below := get_viewport_rect().size.x < NARROW_SCREEN * TextSize.factor
	# As wide as the panel above it, so that a message still has its place beside both.
	var width := room if below else (280.0 if _is_small() else WIDTH) * TextSize.factor
	_row.custom_minimum_size.x = minf(width, room)
	for line: Label in _row.get_children():
		TextSize.wrap(line, _row.custom_minimum_size.x)


func show_snapshot(snapshot: Dictionary) -> void:
	_snapshot = snapshot
	_say(_lines(snapshot, _is_small()))


## What this panel says. Panels that look the same but say something else replace this.
func _lines(snapshot: Dictionary, short: bool) -> Array[String]:
	return lines(snapshot, short)


func _say(said: Array[String]) -> void:
	var changed := not visible
	while _row.get_child_count() < said.size():
		_row.add_child(_row.get_child(0).duplicate())
	for index in _row.get_child_count():
		var line: Label = _row.get_child(index)
		var text := said[index] if index < said.size() else ""
		changed = changed or line.text != text
		line.text = text
		line.visible = not text.is_empty()
	show()
	if changed:
		fit_text()


func _is_small() -> bool:
	var screen := get_viewport_rect().size
	return screen.y < StatusPanel.LOW_SCREEN and screen.x < SMALL_SCREEN


## Whole sentences, at most one for each label. `short` leaves out what can wait.
static func lines(snapshot: Dictionary, short := false) -> Array[String]:
	var scouting: Dictionary = snapshot.scouting
	if short and scouting.hidden_zones > 0:
		return what_comes(snapshot, short)
	var reached: bool = scouting.seen_percent >= scouting.goal_percent
	var found: Array[String] = [
		_tr("scouting.seen").format({"percent": scouting.seen_percent}),
		_tr("scouting.goal_reached" if reached else "scouting.goal").format({"percent": scouting.goal_percent}),
	]
	return found + what_comes(snapshot, short)


## What is known of the slag that nobody can see yet.
static func what_comes(snapshot: Dictionary, short := false) -> Array[String]:
	var found: Array[String] = []
	var slag := _slag_to_come(snapshot)
	if slag > 0 and not short:
		found.append(_tr("scouting.slag").format({"total": slag}))
	var hidden: int = snapshot.scouting.hidden_zones
	if hidden > 0:
		found.append(str(TranslationServer.translate_plural("scouting.hidden", "scouting.hidden.many", hidden))
				.format({"count": hidden}))
	return found


## All the slag in the coming fall while nothing else says it, or 0. FallForecast says it once
## the simulation tells of the next fall.
static func _slag_to_come(snapshot: Dictionary) -> int:
	if snapshot.phase != "calm" or snapshot.outcome != null or snapshot.has("next_fall"):
		return 0
	return snapshot.scouting.get("fall_slag", 0)


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
