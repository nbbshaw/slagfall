class_name BuildPanel
extends PlacingPanel
## The choices for building: where it goes, and what to do with a building that stands.
## Shows one of these at a time, above the orders.

signal build_pressed
signal repair_pressed
signal remove_pressed
signal set_up_pressed
signal move_pressed
signal powder_toggled(on: bool)
signal belt_pressed
## Why a button that was pressed is greyed out.
signal refused(why: String)

## The width of the words beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0
## The same on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0
## The same for a gun or what makes goods, by how many parts share the line, with the words.
const WIDES: Dictionary[int, float] = {3: WIDE, 4: 280.0, 5: 250.0}

@onready var _build: Button = %BuildHere
@onready var _repair: Button = %RepairBuilding
@onready var _remove: Button = %RemoveBuilding
## Only for what makes goods.
@onready var _belt: Button = %BeltFromHere
## These three are for guns only.
@onready var _set_up: Button = %SetUpGun
@onready var _move: Button = %MoveGun
@onready var _powder: Button = %LoadGun


func _ready() -> void:
	super()
	_build.pressed.connect(build_pressed.emit)
	_repair.pressed.connect(repair_pressed.emit)
	_remove.pressed.connect(remove_pressed.emit)
	_set_up.pressed.connect(set_up_pressed.emit)
	_move.pressed.connect(move_pressed.emit)
	_powder.toggled.connect(powder_toggled.emit)
	_belt.pressed.connect(belt_pressed.emit)
	for button: Button in [_repair, _belt]:
		OrderBar.explain(button, refused)
	KeyBindings.add_hint(_powder, &"load_gun")


## Says what is known about the place. The button is greyed out where nothing can be built.
func show_place(words: String, allowed: bool, moves := false) -> void:
	_show_only([_words_panel, _build])
	_build.text = tr("guns.move_here" if moves else "buildings.build_here")
	_build.disabled = not allowed
	_say_place(words)
	_appear()


## Shows what can be done with a building. `asks` changes Remove into its question, and
## `belts` is the metal that comes back for the belts that go with it. `loads` is the name of what
## a gun can load with, or nothing. `has_goods` offers a belt from there, greyed out unless `may_lay`.
## `why` is what the building is good for, which takes a line of its own above the buttons.
func show_building(building: Dictionary, words: String, asks: bool, belts := 0, loads := "",
		has_goods := false, may_lay := false, why := "") -> void:
	var parts: Array[Control] = [_words_panel, _repair, _remove]
	if GunWords.is_gun(building):
		# Setting up and repairing share the first place. No button goes away while the gun is chosen, or the
		# others would move under the finger.
		parts = [_words_panel, _move, _remove, _set_up if GunWords.wants_set_up(building) else _repair]
		var first := maxf(TextSize.button_width(_set_up, _set_up.text), TextSize.button_width(_repair, _repair.text))
		for button: Button in [_set_up, _repair]:
			button.custom_minimum_size.x = ceilf(first)
		if not loads.is_empty():
			parts.append(_powder)
			_powder.set_pressed_no_signal(building.powder.on)
			_powder.text = GunWords.switch(loads, building.powder.on)
	if has_goods:
		parts.append(_belt)
		RegionFeature.grey_out(_belt, "" if may_lay else tr("chains.not_now"))
	_show_only(parts)
	_wants_map = false
	var is_low := get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
	if parts.size() > 3 or GunWords.is_gun(building):
		# Three buttons take a line of their own on a phone.
		_say(words + why, WIDES[parts.size()] if is_low else WIDE)
	else:
		_say(words + why, WIDE if is_low or not why.is_empty() else NARROW)
	RegionFeature.grey_out(_repair, "" if building.health < building.max_health else tr("buildings.whole"))
	var question := tr("buildings.remove_for").format({"metal": building.refund + belts}) if building.has("refund") \
			else tr("buildings.remove_sure")
	# With room for the question from the start, the second press is where the first was.
	_remove.custom_minimum_size.x = ceilf(TextSize.button_width(_remove, question))
	_remove.text = question if asks else tr("buildings.remove")
	_appear()


## Whether the player sees the switch, and so what became of it.
func shows_switch() -> bool:
	return _powder.is_visible_in_tree()


func _show_only(parts: Array[Control]) -> void:
	for part: Control in [_words_panel, _build, _set_up, _repair, _move, _powder, _belt, _remove]:
		part.visible = part in parts
