class_name BuildPanel
extends PlacingPanel
## The choices for building: where it goes, and what to do with a building that stands.
## Shows one of these at a time, above the orders.

signal build_pressed
signal repair_pressed
signal remove_pressed
signal set_up_pressed
signal move_pressed

## The width of the words beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0
## The same on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0
## The same beside three buttons.
const GUN_WIDE := 236.0

@onready var _build: Button = %BuildHere
@onready var _repair: Button = %RepairBuilding
@onready var _remove: Button = %RemoveBuilding
## These two are for guns only.
@onready var _set_up: Button = %SetUpGun
@onready var _move: Button = %MoveGun


func _ready() -> void:
	super()
	_build.pressed.connect(build_pressed.emit)
	_repair.pressed.connect(repair_pressed.emit)
	_remove.pressed.connect(remove_pressed.emit)
	_set_up.pressed.connect(set_up_pressed.emit)
	_move.pressed.connect(move_pressed.emit)


## Says what is known about the place. The button is greyed out where nothing can be built.
func show_place(words: String, allowed: bool, moves := false) -> void:
	_show_only([_words_panel, _build])
	_build.text = tr("guns.move_here" if moves else "buildings.build_here")
	_say(words)
	_build.disabled = not allowed
	_appear()


## Shows what can be done with a building. `asks` changes Remove into its question, and
## `belts` is the metal that comes back for the belts that go with it.
func show_building(building: Dictionary, words: String, asks: bool, belts := 0) -> void:
	var parts: Array[Control] = [_words_panel, _repair, _remove]
	if GunWords.is_gun(building):
		# Only what comes next, to keep them in one line.
		parts = [_words_panel, _move, _remove]
		if GunWords.wants_set_up(building):
			parts.append(_set_up)
		elif building.health < building.max_health:
			parts.append(_repair)
	_show_only(parts)
	var is_low := get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
	if GunWords.is_gun(building):
		# Three buttons take a line of their own on a phone.
		_say(words, GUN_WIDE if is_low else WIDE)
	else:
		_say(words, WIDE if is_low else NARROW)
	_repair.disabled = building.health >= building.max_health
	var question := tr("buildings.remove_for").format({"metal": building.refund + belts}) if building.has("refund") \
			else tr("buildings.remove_sure")
	# With room for the question from the start, the second press is where the first was.
	_remove.custom_minimum_size.x = ceilf(TextSize.button_width(_remove, question))
	_remove.text = question if asks else tr("buildings.remove")
	_appear()


func _show_only(parts: Array[Control]) -> void:
	for part: Control in [_words_panel, _build, _set_up, _repair, _move, _remove]:
		part.visible = part in parts
