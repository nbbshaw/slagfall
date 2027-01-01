class_name TargetList
extends PanelContainer
## Lists everything that can be chosen on the map, and open ground, for players who do not
## use the map itself. Works with a finger, with arrows and Enter, and with a screen reader.

signal picked(target: Dictionary)
signal closed
## The place for an order on open ground has moved, in the simulation's units.
signal place_moved(x: int, y: int)

## On screens smaller than this, at the normal text size, the list takes the whole screen.
const SIDE_BY_SIDE := Vector2(1140, 480)
const WIDTH := 340.0
## How far one press moves the place for an order on open ground.
const PLACE_STEP := 10 * int(Ground.UNITS_PER_METRE)

## Gives the things of every feature that can be chosen.
var feature_things := func() -> Array[Dictionary]: return []

## Gives what features say about the pad (`pad`) or a place on open ground (`place`).
var feature_words := func(_kind: String, _at: Vector2i) -> String: return ""
## Gives what features say about a crew, by its id.
var crew_words := func(_crew: int) -> String: return ""

var _targets := MapTargets.new()
var _rows: Dictionary[String, Button] = {}
var _snapshot := {}
var _phase := ""
var _steps_per_second := 1
## The chosen crew that was chosen first, or 0, and all of them.
var _crew := 0
var _crews: Array[int] = []
var _shield := 0
var _place := Vector2i(-1, -1)

@onready var _title: Label = %ListTitle
@onready var _message: Label = %ListMessage
@onready var _things: Container = %Things
@onready var _place_button: Button = %Place
@onready var _close: Button = %CloseList


func _ready() -> void:
	_close.pressed.connect(close)
	_place_button.pressed.connect(func() -> void: _pick(_open_ground()))
	for way: Array in [[%North, Vector2i.UP], [%South, Vector2i.DOWN], [%West, Vector2i.LEFT], [%East, Vector2i.RIGHT]]:
		(way[0] as Button).pressed.connect(_move_place.bind(way[1]))
	get_viewport().size_changed.connect(fit_text)
	add_to_group(TextSize.GROUP)
	fit_text()


## Whether the list leaves no room for anything else on the screen.
func covers_screen() -> bool:
	var room := get_viewport().get_visible_rect().size
	return room.x < SIDE_BY_SIDE.x * TextSize.factor or room.y < SIDE_BY_SIDE.y


func fit_text() -> void:
	custom_minimum_size.x = 0.0 if covers_screen() else WIDTH * TextSize.factor
	size_flags_horizontal = SIZE_FILL if covers_screen() else SIZE_SHRINK_END
	show_phase(_phase)


func open() -> void:
	if _snapshot.is_empty():
		return
	show()
	_message.hide()
	_refresh()
	(_things.get_child(0) as Button).grab_focus()


func close() -> void:
	if visible:
		hide()
		closed.emit()


## Forgets the last run.
func start_run() -> void:
	close()
	_snapshot = {}
	_place = Vector2i(-1, -1)


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	if _place.x < 0:
		_place = Vector2i(snapshot.pad.x, snapshot.pad.y)
	if visible:
		_refresh()


## Puts how long is left at the top, while the list hides the panel that says so.
func show_phase(text: String) -> void:
	_phase = text
	_title.text = text if covers_screen() and not text.is_empty() else tr("accessibility.list.title")


## Marks what is chosen. 0 means no shield.
func show_choice(crews: Array[int], shield: int) -> void:
	_crew = 0 if crews.is_empty() else crews[0]
	_crews = crews
	_shield = shield
	if visible:
		_mark_choice()


## Says something at the top of the list. A screen reader reads it out.
func show_message(text: String) -> void:
	_message.text = text
	(_message.get_parent() as FitScroll).scroll_vertical = 0
	_message.visible = not text.is_empty()


func _unhandled_key_input(event: InputEvent) -> void:
	if visible and event.is_action_pressed(&"cancel") and not KeyBindings.presses_button(get_viewport(), event):
		close()
		get_viewport().set_input_as_handled()


## Keeps the row of each thing for as long as it exists, so that the player keeps their place.
func _refresh() -> void:
	var entries := _targets.list(_snapshot, _steps_per_second, feature_things.call())
	var had_focus := -1
	var seen := {}
	for entry in entries:
		if entry.kind in ["pad", "crew"]:
			entry.text = _with_features(entry)
		seen[_key(entry)] = true
	for key: String in _rows.keys():
		if key in seen:
			continue
		var gone := _rows[key]
		if gone.has_focus():
			had_focus = gone.get_index()
		_rows.erase(key)
		_things.remove_child(gone)
		gone.queue_free()
	for index in entries.size():
		var entry := entries[index]
		var key := _key(entry)
		if key not in _rows:
			_rows[key] = _new_row()
			_things.add_child(_rows[key])
		var row := _rows[key]
		if row.get_index() != index:
			_things.move_child(row, index)
		row.set_meta("target", entry)
		if row.text != entry.text:
			row.text = entry.text
	_place_button.text = _open_ground().text
	if had_focus >= 0:
		(_things.get_child(mini(had_focus, _things.get_child_count() - 1)) as Button).grab_focus()
	_mark_choice()


func _new_row() -> Button:
	var row := Button.new()
	row.theme_type_variation = &"ChoiceButton"
	row.toggle_mode = true
	row.alignment = HORIZONTAL_ALIGNMENT_LEFT
	row.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	row.custom_minimum_size.y = 48.0
	row.pressed.connect(func() -> void: _pick(row.get_meta("target")))
	return row


func _pick(target: Dictionary) -> void:
	show_message("")
	var before: int = _snapshot.shields.size()
	var crew := _crew
	var shield := _shield
	picked.emit(target)
	_mark_choice()
	if covers_screen() and target.kind == "crew" and target.id == _crew:
		show_message(_message.text + "\n" + tr("accessibility.list.other_orders"))
	if _message.visible:
		return
	if crew != 0 and target.kind == "crew" and target.id == crew:
		show_message(tr("accessibility.list.let_go"))
		return
	# An order that worked shows on the map. Here, the words for what it changed say so.
	if _snapshot.shields.size() > before:
		shield = _snapshot.shields[-1].id
	var answer := "crew %d" % crew if crew != 0 else "shield %d" % shield
	if answer in _rows:
		show_message(_rows[answer].text.get_slice("\n", 0))


func _mark_choice() -> void:
	for key in _rows:
		_rows[key].set_pressed_no_signal(key == "shield %d" % _shield
				or _crews.any(func(crew: int) -> bool: return key == "crew %d" % crew))


## Moves the place for an order on open ground, and keeps it on the map.
func _move_place(way: Vector2i) -> void:
	_place = (_place + way * PLACE_STEP).clampi(0, _snapshot.map_size - 1)
	_place_button.text = _open_ground().text
	place_moved.emit(_place.x, _place.y)


func _open_ground() -> Dictionary:
	var entry := _targets.place(_snapshot, _place.x, _place.y)
	entry.text = _with_features(entry)
	return entry


func _with_features(entry: Dictionary) -> String:
	var words: String = crew_words.call(entry.id) if entry.kind == "crew" \
			else feature_words.call(entry.kind, Vector2i(entry.x, entry.y))
	return entry.text if words.is_empty() else entry.text + "\n" + words


func _key(entry: Dictionary) -> String:
	return "%s %d" % [entry.kind, entry.id]
