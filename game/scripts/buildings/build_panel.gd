class_name BuildPanel
extends PlacingPanel
## The choices for building: what to build, where it goes, and what to do with a building that
## stands. Shows one of these at a time, above the orders.

signal kind_pressed(kind: String)
signal build_pressed
signal repair_pressed
signal remove_pressed

## The width of the words beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0
## The same on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0
## The least width of a button that chooses a kind.
const KIND_WIDTH := 88.0

@onready var _build: Button = %BuildHere
@onready var _repair: Button = %RepairBuilding
@onready var _remove: Button = %RemoveBuilding

var _kinds: Array[Button] = []


func _ready() -> void:
	super()
	_build.pressed.connect(build_pressed.emit)
	_repair.pressed.connect(repair_pressed.emit)
	_remove.pressed.connect(remove_pressed.emit)


func fit_text() -> void:
	super()
	for button in _kinds:
		TextSize.wrap_button(button, SafeArea.room(self).x, KIND_WIDTH)


## Offers everything that can be built, with its size and price.
func show_kinds(kinds: Array) -> void:
	_show_only([])
	while _kinds.size() < kinds.size():
		_kinds.append(_new_kind_button())
	for index in _kinds.size():
		var button := _kinds[index]
		button.visible = index < kinds.size()
		if button.visible:
			var kind: Dictionary = kinds[index]
			button.name = "Kind_" + kind.kind
			button.set_meta(&"kind", kind.kind)
			button.text = BuildingWords.offer(kind)
			TextSize.wrap_button(button, SafeArea.room(self).x, KIND_WIDTH)
	_appear()


## Says what is known about the place. The button is greyed out where nothing can be built.
func show_place(words: String, allowed: bool) -> void:
	_show_only([_words_panel, _build])
	_say(words)
	_build.disabled = not allowed
	_appear()


## Shows what can be done with a building. `asks` changes Remove into its question, and
## `belts` is the metal that comes back for the belts that go with it.
func show_building(building: Dictionary, words: String, asks: bool, belts := 0) -> void:
	_show_only([_words_panel, _repair, _remove])
	_say(words, WIDE if get_viewport_rect().size.y < StatusPanel.LOW_SCREEN else NARROW)
	_repair.disabled = building.health >= building.max_health
	var question := tr("buildings.remove_for").format({"metal": building.refund + belts}) if building.has("refund") \
			else tr("buildings.remove_sure")
	# With room for the question from the start, the second press is where the first was.
	_remove.custom_minimum_size.x = ceilf(TextSize.button_width(_remove, question))
	_remove.text = question if asks else tr("buildings.remove")
	_appear()


func _show_only(parts: Array[Control]) -> void:
	for part: Control in [_words_panel, _build, _repair, _remove]:
		part.visible = part in parts
	for button in _kinds:
		button.hide()


func _new_kind_button() -> Button:
	var button := Button.new()
	button.custom_minimum_size = Vector2(KIND_WIDTH, 48)
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.pressed.connect(func() -> void: kind_pressed.emit(button.get_meta(&"kind")))
	add_child(button)
	return button
