class_name OrderBar
extends HFlowContainer
## A button for each crew, and one for each order that needs no place on the map.

signal crew_pressed(crew: int)
signal add_crews_toggled(on: bool)
signal all_crews_pressed
signal shelter_pressed
signal treat_pressed
signal repair_pad_pressed
signal repair_shield_pressed
signal build_shield_pressed
signal cancel_pressed

## Wide enough for a crew's name at the normal text size. Three fit beside each other on the
## narrowest phone.
const CREW_WIDTH := 102.0
## The same without the name, for when there are too many crews for that.
const SHORT_CREW_WIDTH := 60.0
## Below this width or height, in layout units, a feature's panel can take the place of the crews.
const SMALL_SCREEN := 480.0
## On a low screen with text this large, each button gets a single line. Otherwise a second row
## would be cut off in the middle of its words.
const LARGE_TEXT := 1.5
## The least width for a crew without its name that stands beside the speed buttons.
const BESIDE_WIDTH := 43.0

## While true, the crews and New shield make room for a feature's panel on a small screen, so
## that the map does not have to. Cancel brings them back.
var makes_room := false:
	set(on):
		makes_room = on
		_make_room()

## A few signs for some crews by id, which stand before what the crew is doing.
var crew_notes: Dictionary[int, String] = {}

## The crews that carry a charge, which a small mark says.
var charged: Array = []

## For crews without a price of their own.
var _treatment_cost := 0

## Whether crews are short of room, and go without their names.
var _short := false
## Whether each button has a single line.
var _flat := false
## The row of the speed buttons. With large text on a low screen, the crews stand there too if they
## fit, because three rows of buttons would cover the outpost.
var pace: PaceBar
## Whether the crews stand there now.
var _beside := false
## The most of the screen's height for the orders then. Nothing of them may be cut off.
const SHARE_BESIDE := 0.55
var _usual_share := 0.0
## Whether a crew is chosen that can take orders.
var _takes_orders := false
## What the order buttons say, as keys or as words with their price.
var _words: Dictionary[Button, String] = {}
var _crews_shown: Array = []
var _add_crews := _new_button("AddCrews", "screen.order.add_crews")
var _all_crews := _new_button("AllCrews", "screen.order.all_crews")

## Holds what can be put on the map.
var menu := BuildMenu.new()

## Whether something is chosen that Cancel lets go, and all that is chosen.
var _can_cancel := false
var _choice := []

## Ask for it here, because it is not always inside this bar.
@onready var crews: Container = %Crews
@onready var _actions: Container = %Actions
@onready var _shelter: Button = %Shelter
@onready var _treat: Button = %Treat
@onready var _repair_pad: Button = %RepairPad
@onready var _repair_shield: Button = %RepairShield
@onready var _build_shield: Button = %BuildShield
@onready var _cancel: Button = %Cancel


func _ready() -> void:
	for button: Button in [_all_crews, _add_crews]:
		_actions.add_child(button)
		_actions.move_child(button, _build_shield.get_index() + 1)
	for button: Button in [_shelter, _repair_pad, _repair_shield, _add_crews, _all_crews]:
		_words[button] = button.text
	_add_crews.toggle_mode = true
	_add_crews.theme_type_variation = &"ChoiceButton"
	_add_crews.toggled.connect(add_crews_toggled.emit)
	_all_crews.pressed.connect(all_crews_pressed.emit)
	_shelter.pressed.connect(shelter_pressed.emit)
	_treat.pressed.connect(treat_pressed.emit)
	_repair_pad.pressed.connect(repair_pad_pressed.emit)
	_repair_shield.pressed.connect(repair_shield_pressed.emit)
	_build_shield.pressed.connect(build_shield_pressed.emit)
	_cancel.pressed.connect(cancel)
	_actions.child_entered_tree.connect(func(child: Node) -> void: LineIcons.fit(child as Button))
	add_button(menu.opener)
	add_panel(menu)
	menu.opened.connect(_on_menu_opened)
	menu.visibility_changed.connect(_on_menu_changed)
	add_to_group(TextSize.GROUP)
	visibility_changed.connect(_make_room)
	get_viewport().size_changed.connect(_make_room)
	get_viewport().size_changed.connect(fit_text)


## Puts a feature's panel above the orders, below the crews.
func add_panel(panel: Control) -> void:
	add_child(panel)
	# The one for a new shield comes last, so that the button stays put and a second press stops it.
	if panel is not NewShieldPanel:
		move_child(panel, _actions.get_index())


## Puts a feature's button after the others, before Cancel.
func add_button(button: Button) -> void:
	_actions.add_child(button)
	_actions.move_child(button, _cancel.get_index())


## Closes what can be built, or lets go what is chosen. Escape does the same.
func cancel() -> void:
	if menu.visible:
		menu.close()
	else:
		cancel_pressed.emit()


## A crew stays chosen, because it may be the one to build. Anything else would take the next tap.
func _on_menu_opened() -> void:
	if _can_cancel:
		cancel_pressed.emit()


func _on_menu_changed() -> void:
	_cancel.visible = _can_cancel or menu.visible
	_make_room()
	var scroll := get_parent() as FitScroll
	if menu.visible and scroll != null:
		scroll.reveal(menu)


func _make_room() -> void:
	var screen := get_viewport_rect().size
	var small := minf(screen.x, screen.y) < SMALL_SCREEN
	var roomy := not (small and (makes_room or menu.visible))
	menu.alone = small and menu.visible
	_actions.visible = not menu.alone
	crews.visible = roomy and (visible or not _beside)
	_build_shield.visible = roomy
	_share_screen()


func _share_screen() -> void:
	var scroll := get_parent() as FitScroll
	if scroll == null:
		return
	if _usual_share == 0.0:
		_usual_share = scroll.share
	var share := SHARE_BESIDE if _beside and not makes_room and not menu.visible else _usual_share
	if scroll.share != share:
		scroll.share = share
		scroll.fit()


func fit_text() -> void:
	_flat = TextSize.factor >= LARGE_TEXT and SafeArea.room(self).y < SMALL_SCREEN
	_place_crews()
	_show_orders()
	_show_crews(_crews_shown)
	(crews as WrapRow).fit()
	for button: Button in _actions.get_children():
		LineIcons.fit(button)
	for button in _words:
		button.text = tr(_words[button]).replace("\n", " ") if _flat else _words[button]


## Whether large text on a low screen leaves so little room that the map needs all it can get.
func is_flat() -> bool:
	return _flat


func _place_crews() -> void:
	var beside := _flat and pace != null and _room_beside(_crews_shown.size()) >= BESIDE_WIDTH * TextSize.factor
	if beside == _beside:
		return
	_beside = beside
	crews.get_parent().remove_child(crews)
	if beside:
		pace.add_sibling(crews)
		for button: Button in crews.get_children():
			button.mouse_filter = MOUSE_FILTER_STOP
	else:
		add_child(crews)
		move_child(crews, 0)
	# A second row of orders comes above the first, so that those under a finger stay put.
	(_actions as HFlowContainer).reverse_fill = beside
	if not beside:
		_actions.move_child(_repair_pad, _treat.get_index() + 1)
		_actions.move_child(_repair_shield, _repair_pad.get_index() + 1)
	_make_room()


## The width that each of some crews could have beside the speed buttons.
func _room_beside(count: int) -> float:
	var gap := crews.get_theme_constant(&"h_separation")
	return (SafeArea.room(self).x - pace.most_width() - gap) / maxi(count, 1) - gap


func _crew_width(count: int) -> float:
	var width := (SHORT_CREW_WIDTH if _short or _beside else CREW_WIDTH) * TextSize.factor
	if _beside:
		return minf(CREW_WIDTH * TextSize.factor if _has_names_beside(count) else width, floorf(_room_beside(count)))
	if _flat and not _short:
		# A little narrower, rather than a row for the last crew alone.
		var gap := crews.get_theme_constant(&"h_separation")
		return minf(width, floorf((SafeArea.room(self).x + gap) / maxi(count, 1)) - gap)
	return width


func _has_names_beside(count: int) -> bool:
	return not _short and _room_beside(count) >= CREW_WIDTH * TextSize.factor


## The number, as on the map, and what matters most: what is wrong, then the health of one that is
## hurt, then what it does.
func _words_beside(button: Button, crew: Dictionary) -> String:
	if crew.id in crew_notes:
		return "%d %s" % [crew.id, crew_notes[crew.id]]
	var is_hurt: bool = crew.health > 0 and crew.health < crew.max_health
	# With what it is out of, the health does not look like a second number of the crew.
	var words := "%d %s" % [crew.id, "%d/%d" % [crew.health, crew.max_health] if is_hurt else _short_task(crew)]
	var mark: Control = button.get_node("Charge")
	var taken := -mark.offset_left if mark.visible else 0.0
	if TextSize.button_width(button, words) + taken <= button.custom_minimum_size.x:
		return words
	return "%d %d" % [crew.id, crew.health]


## Crews with their names may take one line on a small screen, and two on a large one.
func _is_short_of_room(count: int) -> bool:
	var screen := get_viewport_rect().size
	var gap := crews.get_theme_constant(&"h_separation")
	var in_line := maxi(floori((SafeArea.room(self).x + gap) / (CREW_WIDTH * TextSize.factor + gap)), 1)
	# Three names take a line of their own each in large text, and that is fine.
	return count > maxi(in_line * (1 if minf(screen.x, screen.y) < SMALL_SCREEN else 2), 3)


func show_snapshot(snapshot: Dictionary) -> void:
	_words[_build_shield] = tr("screen.order.new_shield").format(
			{"metal": snapshot.shield_metal_cost, "rare": snapshot.shield_rare_metal_cost})
	_treatment_cost = snapshot.treatment_cost
	# Greyed out while there is nothing to repair.
	_repair_pad.disabled = snapshot.pad.health >= snapshot.pad.max_health
	_repair_shield.disabled = not snapshot.shields.any(
			func(shield: Dictionary) -> bool: return shield.health < shield.max_health)
	_show_orders()
	_crews_shown = snapshot.crews
	fit_text()


## A crew that is down can only be treated, and only at times. New shield comes first, so
## that it stays in place whatever is chosen.
func show_choice(crew: int, crew_down: bool, can_be_treated: bool, shield: int, building: bool,
		other: bool) -> void:
	for button: Button in crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") == crew)
	_build_shield.set_pressed_no_signal(building)
	_can_cancel = shield != 0 or building or other
	if _choice != [crew, shield, building, other]:
		_choice = [crew, shield, building, other]
		if _beside:
			for order: Button in [_repair_pad, _repair_shield]:
				order.visible = order.visible and not order.disabled
		menu.close()
	_cancel.visible = _can_cancel or menu.visible
	menu.places_other = building
	# A feature may mark its own button only after this.
	menu.show_pressed.call_deferred()
	_treat.visible = can_be_treated
	var price := _treatment_cost
	for one: Dictionary in _crews_shown:
		if one.id == crew:
			price = one.get("treatment_cost", price)
	_words[_treat] = tr("screen.order.treat").format({"rare": price})
	_takes_orders = crew != 0 and not crew_down
	fit_text()


## Beside the speed buttons, a repair that nothing needs leaves its room to the map. One that is
## needed comes after all the others, and stays until something else is chosen, because no button
## may move while a finger is on its way to it.
func _show_orders() -> void:
	_shelter.visible = _takes_orders
	for order: Button in [_repair_pad, _repair_shield]:
		if not _beside or not _takes_orders:
			order.visible = _takes_orders
		elif not order.disabled and not order.visible:
			_actions.move_child(order, -1)
			order.show()


## Marks every chosen crew. With `allowed`, offers to choose more of them for the same order.
func show_several(chosen: Array[int], allowed: bool, adding: bool) -> void:
	for button: Button in crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") in chosen)
	_add_crews.visible = allowed and not chosen.is_empty() and crews.get_child_count() > 1
	_add_crews.set_pressed_no_signal(adding)
	_all_crews.visible = _add_crews.visible and adding


## One button for each crew, with its health and what it is doing.
func _show_crews(all: Array) -> void:
	_crews_shown = all
	_short = _is_short_of_room(all.size())
	while crews.get_child_count() > all.size():
		var extra := crews.get_child(-1)
		crews.remove_child(extra)
		extra.queue_free()
	for index in all.size():
		var crew: Dictionary = all[index]
		if index == crews.get_child_count():
			crews.add_child(_new_crew_button())
		var button: Button = crews.get_child(index)
		button.name = "Crew%d" % crew.id
		button.set_meta("crew", crew.id)
		var mark: TextureRect = button.get_node("Charge")
		mark.visible = crew.id in charged
		mark.offset_left = -4.0 - ChargeMark.SIZE.x * minf(TextSize.factor, 1.4)
		mark.offset_top = -4.0 - ChargeMark.SIZE.y * minf(TextSize.factor, 1.4)
		var task := tr(_task(crew))
		if crew.id in crew_notes:
			# The note first, because a narrow button cuts off the end.
			task = tr("screen.crew.task.note").format({"note": crew_notes[crew.id], "task": task})
		button.accessibility_name = ""
		if _short:
			button.accessibility_name = tr("screen.crew.button").format(
					{"number": crew.id, "crew": crew.name, "health": crew.health, "task": task})
			task = crew_notes.get(crew.id, _short_task(crew))
		button.custom_minimum_size.x = _crew_width(all.size())
		button.text = tr("screen.crew.button.short" if _short else "screen.crew.button").format(
				{"number": crew.id, "crew": crew.name, "health": crew.health, "task": task})
		if _flat:
			button.accessibility_name = button.text
			# What is wrong matters more than the health.
			var state: Variant = crew_notes.get(crew.id, task if crew.health == 0 else crew.health)
			button.text = tr("screen.crew.button").format({"number": crew.id, "crew": crew.name, "health": state}).get_slice("\n", 0)
			if _beside and not _has_names_beside(all.size()):
				button.text = _words_beside(button, crew)


func _new_crew_button() -> Button:
	var button := Button.new()
	button.theme_type_variation = &"CrewButton"
	button.toggle_mode = true
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.custom_minimum_size.y = 48
	button.clip_text = true
	var mark := TextureRect.new()
	mark.name = "Charge"
	mark.texture = ChargeMark.picture()
	mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	button.add_child(mark)
	mark.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT)
	mark.offset_right = -4.0
	mark.offset_bottom = -4.0
	button.pressed.connect(func() -> void:
		menu.close()
		crew_pressed.emit(button.get_meta("crew")))
	return button


func _new_button(called: String, key: String) -> Button:
	var button := Button.new()
	button.name = called
	button.text = key
	button.custom_minimum_size = Vector2(64, 48)
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
	button.hide()
	return button


## What a crew is doing in few letters, or the usual words where there are none.
func _short_task(crew: Dictionary) -> String:
	var key := _task(crew).replace("screen.crew.task.", "screen.crew.short.")
	var words := tr(key)
	return words if words != key else tr(_task(crew))


func _task(crew: Dictionary) -> String:
	if crew.health == 0:
		return "screen.crew.task.down"
	if CrewShape.is_sheltered(crew):
		return "screen.crew.task.healing" if ShelterWords.is_healing(crew) else "screen.crew.task.safe"
	return "screen.crew.task." + crew.task
