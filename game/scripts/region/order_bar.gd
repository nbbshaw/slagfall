class_name OrderBar
extends Container
## The bar at the bottom: pause and speeds, a button for each crew, and the orders that need no place
## on the map. Every button keeps its place for a whole run, whatever is chosen. One that is not
## possible now is greyed out, and says why when it is pressed.

signal crew_pressed(crew: int)
signal add_crews_toggled(on: bool)
signal all_crews_pressed
signal shelter_pressed
signal gather_pressed
signal treat_pressed
signal repair_pad_pressed
signal repair_shield_pressed
signal build_shield_pressed
signal cancel_pressed
## A greyed out button was pressed, and this is why it does nothing.
signal refused(why: String)

## What a crew's button says: its name and what it does, its number and that in fewer letters, its
## name alone, its number with that in the same line, or its number alone.
enum CrewWords { NAMES, SHORT, NAME_ONLY, ONE_LINE, NUMBER }

const GAP := 4.0
## The least size of a button either way, for a finger.
const FINGER := 48.0
## Of a crew's button for each kind of words, at the normal text size.
const CREW_WIDTHS: Dictionary[CrewWords, float] = {
	CrewWords.NAMES: 80.0, CrewWords.SHORT: 58.0, CrewWords.NAME_ONLY: 52.0, CrewWords.ONE_LINE: 60.0, CrewWords.NUMBER: 24.0}
## Of an order for the chosen crew, at the normal text size. All of them are as wide.
const SLOT := 58.0
## No button grows wider than this at the normal text size, or a large screen would tear them apart.
const MOST := 132.0
## From this width on, the bar has two rows. Below it, each kind of button has rows of its own.
const WIDE := 500.0
## With this much for each, at the normal text size, the orders for a crew need no button in front
## of them and stand beside the others.
const ROOMY := 88.0
## Below this width or height, in layout units, the map needs all the room it can get.
const SMALL_SCREEN := 480.0
const LARGE_TEXT := 1.5
## A press that moves further than this is not meant for a greyed out button.
const TAP := 16.0

## While true, the crews make room for a feature's panel on a narrow screen, so that the map does
## not have to. Cancel brings them back.
var makes_room := false:
	set(on):
		if makes_room != on:
			makes_room = on
			refit()

## Whether a run is on, and nothing else takes the place of its orders.
var shows_orders := false:
	set(on):
		if shows_orders != on:
			shows_orders = on
			refit()

## A few signs for some crews by id, which stand before what the crew is doing.
var crew_notes: Dictionary[int, String] = {}
## Those whose note tells them to leave at once.
var crews_to_move: Array[int] = []
## For where those are too wide.
var short_notes: Dictionary[int, String] = {}
var _refits_soon := false
## The crews that wait for an order while there is time to work.
var idle: Array = []
## The crews that carry a charge, which a small mark says.
var charged: Array = []
## Holds what can be put on the map.
var menu := BuildMenu.new()
## Holds the orders for a crew while the bar has no room for them.
var crew_menu := WrapRow.new()
## Holds the buttons for the groups of things to build, in a row above all others.
var _tabs := Control.new()
var build_shield := _new_button("BuildShield", "")

## For crews without a price of their own.
var _treatment_cost := 0
var _words_of_crews := CrewWords.NAMES
## The width that each of them gets.
var _crew_room := 0.0
## What the mark of a job takes of that, for the crew whose words are being chosen.
var _job_room := 0.0
## Whether something is chosen that Cancel lets go, and all that is chosen.
var _can_cancel := false
var _choice := []
var _crews_shown: Array = []
var _run_over := false
var _crew_is_down := false
var _pad_is_whole := true
var _shields_are_whole := true
var _has_piles := true
## Whether the orders for a crew are behind one button.
var _folded := false
## Whether pause and More have words, or only signs.
var _with_words := true
## Whether the last button stands in the row of the crews in one line, for want of room beside
## the orders.
var _last_is_above := false
## What opens above the bar.
var _over_bar: Array[FlowContainer] = []
## The most buttons that one row had to hold so far, and for which width and text. So none moves
## when another comes or goes.
var _places := 0
var _places_for := Vector2.ZERO
var _add_crews := _new_button("AddCrews", "screen.order.add_crews")
var _all_crews := _new_button("AllCrews", "screen.order.all_crews")
## Shows the orders that only the chosen crew can get.
var unfold := _new_button("CrewOrdersOpen", "screen.order.crew_orders")
## Where each row of buttons starts, and its height.
var _rows: Array[Array] = []
var _heights: Array[float] = []
## The first row that lies on the steel beam.
var _beam_from := 0
## The buttons for guard rigs. Null without that feature.
var rigs: RigRow
## By row, the buttons that take its place at other times. They count for its height, so that the
## bar stays as high.
var _stand_ins: Dictionary[int, Array] = {}

@onready var pace: PaceBar = %PaceBar
@onready var crews: Control = %Crews
@onready var _beam: Panel = %Beam
@onready var _actions: Control = %Actions
@onready var _crew_orders: Control = %CrewOrders
@onready var _shelter: Button = %Shelter
@onready var _gather: Button = %Gather
@onready var _treat: Button = %Treat
@onready var _repair_pad: Button = %RepairPad
@onready var _repair_shield: Button = %RepairShield
@onready var _cancel: Button = %Cancel


func _ready() -> void:
	_tabs.name = "BuildGroups"
	_tabs.mouse_filter = MOUSE_FILTER_IGNORE
	_tabs.hide()
	add_child(_tabs)
	for tab: Button in menu.tabs.values():
		_tabs.add_child(tab)
	for group: Control in [pace, _actions, _crew_orders, crews, _tabs]:
		group.child_entered_tree.connect(_watch)
		for button in group.get_children():
			_watch(button)
	_actions.add_child(menu.opener)
	for button: Button in [_add_crews, _all_crews]:
		_crew_orders.add_child(button)
	add_child(unfold)
	_watch(unfold)
	for button: Button in [_add_crews, unfold]:
		button.toggle_mode = true
	_add_crews.toggled.connect(add_crews_toggled.emit)
	_all_crews.pressed.connect(all_crews_pressed.emit)
	_shelter.pressed.connect(shelter_pressed.emit)
	_gather.pressed.connect(gather_pressed.emit)
	_treat.pressed.connect(treat_pressed.emit)
	_repair_pad.pressed.connect(repair_pad_pressed.emit)
	_repair_shield.pressed.connect(repair_shield_pressed.emit)
	_cancel.pressed.connect(cancel)
	unfold.toggled.connect(_show_crew_menu)
	_show_repairs()
	build_shield.toggle_mode = true
	build_shield.theme_type_variation = &"ChoiceButton"
	build_shield.pressed.connect(build_shield_pressed.emit)
	crew_menu.name = "CrewMenu"
	crew_menu.mouse_filter = MOUSE_FILTER_IGNORE
	crew_menu.hide()
	menu.opened.connect(_on_menu_opened)
	menu.refused.connect(refused.emit)
	menu.visibility_changed.connect(_on_menu_changed)
	menu.group_changed.connect(_on_menu_changed)
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(refit)
	refit()


## Where the panels of features and the lists of this bar go, above it. The others stand there too.
func hold_panels(row: FlowContainer, others: Array[FlowContainer]) -> void:
	_over_bar.assign([row] + others)
	row.add_child(menu)
	row.add_child(crew_menu)
	menu.gather([build_shield])


## Takes the buttons for guard rigs. They take the places of the orders, or stand above the crews.
func hold_rigs(row: RigRow) -> void:
	rigs = row
	add_child(row)
	row.child_entered_tree.connect(_watch)
	for button in row.get_children():
		_watch(button)
	row.changed.connect(refit)
	row.opened.connect(func() -> void:
		menu.close()
		pace.open_more(false))


## Puts a feature's panel above the bar.
func add_panel(panel: Control) -> void:
	var row := menu.get_parent()
	row.add_child(panel)
	if panel is PlacingPanel:
		panel.visibility_changed.connect(func() -> void:
			makes_room = row.get_children().any(func(part: Node) -> bool: return part is PlacingPanel and part.visible and not part.leaves_crews))


## Puts a feature's button among the orders for a crew, or beside Build if it is for more than that.
func add_button(button: Button) -> void:
	if button.name == &"Upgrade":
		_actions.add_child(button)
	else:
		_crew_orders.add_child(button)
		_crew_orders.move_child(button, _add_crews.get_index())


## Closes what can be built, or lets go what is chosen. Escape does the same.
func cancel() -> void:
	if menu.visible:
		menu.close()
	elif unfold.button_pressed:
		unfold.button_pressed = false
	elif _rigs_open() and not _can_cancel:
		rigs.open(false)
	else:
		cancel_pressed.emit()


## Every button that shows, and the beam, which hides the map between them.
func parts() -> Array[Control]:
	var found: Array[Control] = [_beam]
	for row in _rows:
		for spec: Array in row:
			if spec[0] != null:
				found.append(spec[0])
	return found


## Whether large text on a phone leaves so little room that the map needs all it can get.
func is_flat() -> bool:
	var room := SafeArea.room(self)
	return TextSize.factor >= LARGE_TEXT and minf(room.x, room.y) < SMALL_SCREEN


func fit_text() -> void:
	refit()


## The rows follow in `show_several`, which comes after every snapshot and choice, and only once.
func show_snapshot(snapshot: Dictionary) -> void:
	_run_over = snapshot.outcome != null
	build_shield.visible = not _run_over
	build_shield.text = tr("screen.order.new_shield").format(
			{"metal": snapshot.shield_metal_cost, "rare": snapshot.shield_rare_metal_cost})
	_treatment_cost = snapshot.treatment_cost
	# Greyed out while there is nothing to repair.
	_pad_is_whole = snapshot.pad.health >= snapshot.pad.max_health
	_shields_are_whole = not snapshot.shields.any(
			func(shield: Dictionary) -> bool: return shield.health < shield.max_health)
	_has_piles = not snapshot.piles.is_empty()
	_show_repairs()
	menu.is_run_over = _run_over
	if _run_over:
		menu.close()
	menu.show_pressed()
	_crews_shown = snapshot.crews
	idle = snapshot.crews.filter(func(crew: Dictionary) -> bool: return IdleCrews.is_idle(crew, snapshot)).map(
			func(crew: Dictionary) -> int: return crew.id)


func _show_repairs() -> void:
	var down := tr("screen.refused.crew_down") if _crew_is_down else ""
	_set_off(_gather, down if _has_piles else tr("screen.order.nothing_to_gather"))
	_set_off(_repair_pad, tr("screen.order.outpost_whole") if _pad_is_whole else down)
	_set_off(_repair_shield, tr("screen.shield.none_damaged") if _shields_are_whole else down)


## A crew that is down can only be treated, and only at times.
func show_choice(crew: int, crew_down: bool, can_be_treated: bool, shield: int, building: bool,
		other: bool) -> void:
	for button: Button in crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") == crew)
	build_shield.set_pressed_no_signal(building)
	_can_cancel = crew != 0 or shield != 0 or building or other
	if _choice != [crew, shield, building, other]:
		_choice = [crew, shield, building, other]
		menu.close()
		unfold.button_pressed = false
	menu.places_other = building
	# A feature may mark its own button only after this.
	menu.show_pressed.call_deferred()
	var price := _treatment_cost
	var treats := crew
	if crew == 0:
		# Then it treats the first that waits for it.
		treats = Orders.waits_for_treatment(_crews_shown).get("id", 0)
		can_be_treated = treats != 0
	for one: Dictionary in _crews_shown:
		if one.id == treats:
			price = one.get("treatment_cost", price)
	_set_off(_shelter, tr("screen.refused.crew_down") if crew_down else "")
	_crew_is_down = crew_down
	_show_repairs()
	_treat.text = tr("screen.order.treat").format({"rare": price})
	_set_off(_treat, "" if can_be_treated else tr("screen.order.nobody_down" if crew == 0 and not _crews_shown.any(func(one: Dictionary) -> bool: return one.health == 0)
			else "screen.order.treat_later" if crew_down or crew == 0 else "screen.refused.crew_not_down"))


## Marks every chosen crew. With `allowed`, offers to choose more of them for the same order.
func show_several(chosen: Array[int], allowed: bool, adding: bool) -> void:
	for button: Button in crews.get_children():
		button.set_pressed_no_signal(button.get_meta("crew") in chosen)
	for button: Button in [_add_crews, _all_crews]:
		button.visible = allowed and crews.get_child_count() > 1
	_add_crews.set_pressed_no_signal(adding)
	refit()


## Greys a button out with the reason, or makes it possible again if that is empty.
static func _set_off(button: Button, why: String) -> void:
	button.disabled = not why.is_empty()
	button.set_meta(&"why", why)


## Says why a greyed out button does nothing. Godot tells of no press on it.
static func explain(button: Button, tell: Signal) -> void:
	var pressed_at := [Vector2.INF]
	button.gui_input.connect(func(event: InputEvent) -> void:
		if event is not InputEventMouseButton or event.button_index != MOUSE_BUTTON_LEFT or not button.disabled:
			return
		if event.pressed:
			pressed_at[0] = event.global_position
		elif event.global_position.distance_to(pressed_at[0]) <= TAP:
			tell.emit(button.get_meta(&"why")))


## A crew stays chosen, because it may be the one to build. Anything else would take the next tap.
func _on_menu_opened() -> void:
	unfold.button_pressed = false
	if rigs != null:
		rigs.open(false)
	if _choice.size() == 4 and _choice[0] == 0 and _can_cancel:
		cancel_pressed.emit()


func _on_menu_changed() -> void:
	refit()
	_reveal(menu)


func _show_crew_menu(on: bool) -> void:
	if on:
		menu.close()
	crew_menu.visible = on and _folded
	refit()
	_reveal(crew_menu)


func _reveal(list: Control) -> void:
	var scroll := list.get_parent().get_parent() as FitScroll if list.get_parent() != null else null
	if list.visible and scroll != null:
		scroll.reveal(list)


func _watch(child: Node) -> void:
	var button := child as Button
	if button == null or button.has_meta(&"in_bar"):
		return
	button.set_meta(&"in_bar", true)
	# What a crew is told closes its orders again. Choosing more crews does not.
	if button.get_parent() == _crew_orders and button not in [_add_crews, _all_crews]:
		button.pressed.connect(func() -> void: unfold.button_pressed = false)
	button.custom_minimum_size = Vector2.ZERO
	if button.theme_type_variation in [&"", &"ChoiceButton"]:
		button.theme_type_variation = &"BarButton"
	button.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	explain(button, refused)
	for change: Signal in [button.minimum_size_changed, button.visibility_changed]:
		change.connect(_refit_soon)


## Once for all buttons that change in this moment.
func _refit_soon() -> void:
	if not _refits_soon:
		_refits_soon = true
		refit.call_deferred()


## Works out the rows again, for example when the text or the screen has another size. Changes
## nothing if nothing is different.
func refit() -> void:
	_refits_soon = false
	if not is_node_ready():
		return
	_count_crews()
	for button: Button in _actions.get_children() + _crew_orders.get_children():
		LineIcons.fit(button, true)
	_set_off(_cancel, "" if _can_cancel or menu.visible else tr("screen.order.nothing_chosen"))
	_set_off(unfold, "" if _has_crew() else tr("screen.crew.choose"))
	var width := SafeArea.room(self).x
	_place_gather(width)
	_stand_ins.clear()
	_rows = _narrow_rows(width) if width < WIDE else _wide_rows(width)
	var showing := {}
	for row in _rows:
		for spec: Array in row:
			showing[spec[0]] = true
	# Each of these only once, and only now. Trying out words or showing something again would
	# call this again and again.
	_cancel.visible = _cancel in showing
	unfold.visible = unfold in showing
	unfold.text = "screen.order.back" if unfold.button_pressed and not _folded else _last_words()
	crews.visible = crews.get_children().any(func(button: Button) -> bool: return button in showing)
	_actions.visible = menu.opener in showing or _cancel in showing
	menu.is_covered = shows_orders and menu.opener not in showing
	_crew_orders.visible = not _folded and _orders_for_crew().any(func(button: Button) -> bool: return button in showing)
	if rigs != null:
		for button: Button in rigs.get_children():
			button.visible = button in showing
	pace.show_words(_with_words)
	_show_crews()
	_heights.clear()
	for index in _rows.size():
		_heights.append((_rows[index] + _stand_ins.get(index, [])).reduce(func(most: float, spec: Array) -> float:
			return maxf(most, ceilf(_height(spec[0]))), FINGER))
	update_minimum_size()
	queue_sort()
	_add_tabs(width)


## The groups of things to build, right below what is in the chosen one. Cancel joins them where it
## has a row of its own, if there is room. Comes after the heights of the other rows are known, so
## that those need not know of this.
func _add_tabs(width: float) -> void:
	_tabs.visible = menu.has_tabs()
	if not _tabs.visible:
		return
	var specs := _shown(_tabs)
	if _beam_from > 0 and _rows[0].size() == 1 and _rows[0][0][0] == _cancel and _needed(specs + _rows[0]) <= width:
		specs += _rows.pop_front()
		_heights.pop_front()
		_beam_from -= 1
	var per_row := specs.size() if _needed(specs) <= width else ceili(specs.size() / 2.0)
	for from in range(0, specs.size(), per_row):
		var row := specs.slice(from, from + per_row)
		_rows.insert(from / per_row, row)
		_heights.insert(from / per_row, row.reduce(func(most: float, spec: Array) -> float:
			return maxf(most, ceilf(_height(spec[0]))), FINGER))
		_beam_from += 1


## Gather stands beside the repairs, or first among the orders for the chosen crew where the row has
## no room for one more.
func _place_gather(width: float) -> void:
	var others := _shown(_actions).filter(func(spec: Array) -> bool: return spec[0] != _gather)
	var row: Array = others + [_spec(_gather)]
	if width >= WIDE:
		_with_words = true
		row += _pace_specs() + [[unfold, _last_width(), true]]
	var to: Node = _actions if _needed(row) <= width else crew_menu if _folded else _crew_orders
	if _gather.get_parent() == to:
		return
	_gather.get_parent().remove_child(_gather)
	to.add_child(_gather)
	to.move_child(_gather, _shelter.get_index() + 1 if to == _actions else 0)
	_gather.custom_minimum_size = Vector2(72.0, FINGER) if to == crew_menu else Vector2.ZERO


## The speeds and the crews, above pause, More and the orders. What is only for the chosen crew
## takes the places of the orders while the last button is pressed, so that nothing moves.
func _wide_rows(width: float) -> Array[Array]:
	_beam_from = 0
	_with_words = true
	_last_is_above = false
	var speeds := pace.speeds().map(func(button: Button) -> Array: return [button, _least(button), false])
	if not shows_orders:
		_fold(false)
		return [_pace_specs() + speeds]
	var in_bar := _orders_for_crew()
	var all := _roomy_row(in_bar, width)
	if not all.is_empty():
		_fold(false)
		var beside := width - _needed(speeds) - GAP - _rigs_room()
		_words_of_crews = _crew_words(beside, [CrewWords.NAMES, CrewWords.SHORT, CrewWords.NUMBER])
		var in_row := _crews_per_row(beside)
		var both := _more_crew_rows(in_row, width)
		var instead := _rigs_face(all, _needed(all))
		if not instead.is_empty():
			_stand_ins[both.size() + 1] = all if _rigs_open() else instead
		both.append_array([speeds + _crew_specs(0, in_row) + _rigs_opener(), instead if _rigs_open() else all])
		return both
	var lower: Array = []
	var fits := false
	for with_words: bool in [true, false]:
		for after: Array in [[_cancel, unfold], [_last_button()]]:
			if not fits:
				_with_words = with_words
				lower = _pace_specs() + _shown(_actions) + after.map(
						func(button: Button) -> Array: return [button, _last_width(), true])
				fits = _needed(lower) <= width
	var for_crew: Array = []
	if fits:
		for_crew = _crew_face(lower, in_bar, width)
	else:
		# The smallest screens have room for the last button only beside the crews.
		lower.pop_back()
		_last_is_above = true
		# In two lines it is less wide, which costs less height than one more row of crews.
		_last_is_above = _room_beside_last(speeds, width) >= _crews_shown.size() * (_least_crew_width() + GAP) - GAP
	_fold(for_crew.is_empty())
	# While the rigs take the places of the orders, a second press on one does the same as Cancel.
	var last: Array = [] if fits else [[null if _rigs_open() else _last_button(), _last_width(), false]]
	# The button for the rigs is the last of the crews.
	width -= _rigs_room()
	_words_of_crews = _crew_words(width - _needed(speeds) - GAP - (0.0 if fits else _last_width() + GAP),
			[CrewWords.ONE_LINE, CrewWords.NUMBER] if is_flat() else [CrewWords.NAMES, CrewWords.SHORT, CrewWords.NUMBER])
	# More crews than that get rows of their own above.
	var per_row := _crews_per_row(width - _needed(speeds) - GAP - (0.0 if fits else _last_width() + GAP))
	var upper := speeds + _crew_specs(0, per_row) + _rigs_opener() + last
	var rows := _more_crew_rows(per_row, width)
	width += _rigs_room()
	var face := _rigs_face(lower, width)
	if not face.is_empty():
		_stand_ins[rows.size() + 1] = lower if _rigs_open() else face
	rows.append_array([upper, for_crew if unfold.button_pressed and not _folded else face if _rigs_open() else lower])
	return rows


func _rigs_used() -> bool:
	return rigs != null and rigs.is_used


func _rigs_open() -> bool:
	return _rigs_used() and rigs.is_open


func _rigs_opener() -> Array:
	return [[rigs.opener, rigs.opener_width(), false]] if _rigs_used() else []


## What the button for the rigs takes from the crews.
func _rigs_room() -> float:
	return rigs.opener_width() + GAP if _rigs_used() else 0.0


## The rigs and "Select all rigs", or "Upgrade" for one of them, in the places after More, which stays where it is. All are as
## wide, and a place without a rig stays empty.
func _rigs_face(lower: Array, width: float) -> Array:
	if not _rigs_used():
		return []
	var widths := _widths(lower, width)
	var places := rigs.places() + [rigs.last()]
	var room := width - widths[0] - widths[1] - 2 * GAP
	var each := minf(floorf((room + GAP) / places.size() - GAP), MOST * TextSize.factor)
	rigs.fit_words(each, each)
	var row: Array = [[lower[0][0], widths[0], false], [lower[1][0], widths[1], false]]
	for button: Button in places:
		row.append([button, each, false])
	# The row stays as wide, because on a large screen it stands in the middle.
	var left := room - places.size() * (each + GAP)
	if left > 0.0:
		row.append([null, left, false])
	return row


## Every order at once, all as wide, if a large screen has room for that. Empty otherwise.
func _roomy_row(in_bar: Array, width: float) -> Array:
	var row: Array = [pace.pause, pace.more] + _shown(_actions).map(func(spec: Array) -> Button: return spec[0]) + [_cancel] + in_bar
	if _places_for != Vector2(width, TextSize.factor):
		_places_for = Vector2(width, TextSize.factor)
		_places = 0
	_places = maxi(_places, row.size())
	var each := minf(floorf((width + GAP) / _places) - GAP, MOST * TextSize.factor)
	if each < ROOMY * TextSize.factor or row.any(func(button: Button) -> bool: return _least(button) > each):
		return []
	return row.map(func(button: Button) -> Array: return [button, each, false])


## The row while the orders for a crew take the places between More and the last button, which stay
## where they are. Empty if there is no room. All are as wide, so that none moves when its words
## change.
func _crew_face(lower: Array, in_bar: Array, width: float) -> Array:
	var widths := _widths(lower, width)
	var room := _sum(widths) - widths[0] - widths[1] - widths[-1] - 3 * GAP
	var count := maxi(in_bar.size(), 1)
	var each := minf(floorf((room - (count - 1) * GAP) / count), MOST * TextSize.factor)
	if lower[-1][0] != unfold or in_bar.any(func(button: Button) -> bool: return _least(button) > each):
		return []
	var row := [[lower[0][0], widths[0], false], [lower[1][0], widths[1], false]]
	for button: Button in in_bar:
		row.append([button, each, false])
	var left := room - count * (each + GAP)
	if left > 0.0:
		row.append([null, left, false])
	row.append([unfold, widths[-1], false])
	return row


## Upright, from the bottom: pause and speeds, the orders, the crews, and the orders for the
## chosen crew. In large text those are behind a button of their own.
func _narrow_rows(width: float) -> Array[Array]:
	_with_words = true
	_last_is_above = false
	var pace_row := _pace_row()
	if _needed(pace_row) > width:
		_with_words = false
		pace_row = _pace_row()
	if not shows_orders:
		_beam_from = 0
		_fold(false)
		return [pace_row]
	var orders := _shown(_actions)
	var is_tight := _needed(orders) > width
	_fold(is_tight)
	var rows: Array[Array] = []
	if not is_tight and _rigs_open():
		# The orders stay in sight here, with an "Upgrade" of their own.
		rows.assign(_rigs_rows(width, rigs.all))
	elif not is_tight:
		var for_crew: Array = [_cancel] if _can_cancel or menu.visible else []
		# A panel needs the room more.
		if _has_crew() and not makes_room and not menu.visible:
			for_crew += _orders_for_crew()
		var count := 1
		rows = _crew_order_rows(for_crew, count, width)
		while count < for_crew.size() and rows.any(func(row: Array) -> bool: return _needed(row) > width):
			count += 1
			rows = _crew_order_rows(for_crew, count, width)
	_beam_from = rows.size()
	if not makes_room:
		width -= _rigs_room()
		_words_of_crews = _crew_words(width, [CrewWords.NAME_ONLY, CrewWords.NUMBER] if TextSize.factor >= LARGE_TEXT
				else [CrewWords.NAMES, CrewWords.SHORT, CrewWords.NUMBER])
		var per_row := _crews_per_row(width)
		rows.append_array(_more_crew_rows(per_row, width))
		rows.append(_crew_specs(0, per_row) + _rigs_opener())
		width += _rigs_room()
	if is_tight:
		orders.append([_last_button(), _last_width(), true])
		var pair: Array[Array] = [orders.slice(0, 3), orders.slice(3)]
		if _rigs_used():
			# Here the rigs take the place of the orders.
			var of_rigs := _rigs_rows(width, rigs.last())
			for index in 2:
				_stand_ins[rows.size() + index] = pair[index] if rigs.is_open else of_rigs[index]
			if rigs.is_open:
				pair.assign(of_rigs)
		rows.append_array(pair)
	else:
		rows.append(orders)
	rows.append(pace_row)
	return rows


## The orders for the chosen crew in so many rows. All in a row are as wide, unless one has words
## too long for that.
func _crew_order_rows(buttons: Array, count: int, width: float) -> Array[Array]:
	var rows: Array[Array] = []
	var per_row := maxi(ceili(buttons.size() / float(count)), 1)
	for from in range(0, buttons.size(), per_row):
		var row := buttons.slice(from, from + per_row)
		var each := (width + GAP) / row.size() - GAP
		var fits := each >= SLOT * TextSize.factor and row.all(func(button: Button) -> bool: return _least(button) <= each)
		rows.append(row.map(func(button: Button) -> Array: return [
				button, SLOT * TextSize.factor if fits else maxf(SLOT * TextSize.factor, _least(button)), true]))
	return rows


## All the rigs, and below them `last` and the button that closes them.
func _rigs_rows(width: float, last: Button) -> Array[Array]:
	var places := rigs.places()
	var each := minf(floorf((width + GAP) / places.size() - GAP), MOST * TextSize.factor)
	rigs.fit_words(each, (width - GAP) / 2.0)
	return [places.map(func(button: Button) -> Array: return [button, each, false]), [_spec(last), _spec(rigs.close)]]


func _pace_row() -> Array:
	var both := _pace_specs()
	return [both[0]] + pace.speeds().map(_spec) + [both[1]]


## Pause and More.
func _pace_specs() -> Array:
	return [[pace.pause, maxf(pace.pause_width(_with_words), FINGER), _with_words],
			[pace.more, maxf(pace.more_width(_with_words), FINGER), _with_words]]


## Where there is no room for both: what else is chosen can only be let go here. A second press
## lets go of a crew.
func _last_button() -> Button:
	return unfold if _has_crew() and not _has_more_than_crew() and not menu.visible else _cancel


## "Crew orders". Beside the crews it has one line, so that their row stays low.
func _last_words() -> String:
	var words := tr("screen.order.crew_orders")
	return words.replace("\n", " ") if _last_is_above else words


func _last_width() -> float:
	return maxf(ceilf(maxf(TextSize.button_width(unfold, _last_words()), TextSize.button_width(_cancel, tr("screen.order.cancel")))), FINGER)


## The most telling words that leave every crew its place in `width`.
func _crew_words(width: float, choices: Array) -> CrewWords:
	_crew_room = minf((width + GAP) / maxi(_crews_shown.size(), 1) - GAP, MOST * TextSize.factor)
	for words: CrewWords in choices:
		_words_of_crews = words
		if _crews_shown.size() * (_crew_width() + GAP) - GAP <= width:
			break
	# With more rows than one, each is at least this wide.
	_crew_room = maxf(_crew_room, _crew_width())
	return _words_of_crews


func _room_beside_last(speeds: Array, width: float) -> float:
	return width - _rigs_room() - _needed(speeds) - 2 * GAP - _last_width()


func _least_crew_width() -> float:
	return maxf(CREW_WIDTHS[CrewWords.NUMBER] * TextSize.factor, FINGER)


func _crews_per_row(width: float) -> int:
	return maxi(floori((width + GAP) / (_crew_width() + GAP)), 1)


## The crews from this one on, the last row first.
func _more_crew_rows(from: int, width: float) -> Array[Array]:
	var rows: Array[Array] = []
	var per_row := _crews_per_row(width)
	for first in range(from, _crews_shown.size(), per_row):
		rows.push_front(_crew_specs(first, first + per_row))
	return rows


func _orders_for_crew() -> Array:
	return (_crew_orders.get_children() + crew_menu.get_children()).filter(
			func(button: Button) -> bool: return button.visible)


func _has_crew() -> bool:
	return not _choice.is_empty() and _choice[0] != 0


func _has_more_than_crew() -> bool:
	return _choice[1] != 0 or _choice[2] or _choice[3]


## Moves the orders for a crew into a list above the bar, or back.
func _fold(on: bool) -> void:
	if _folded == on:
		return
	_folded = on
	var from: Node = _crew_orders if on else crew_menu
	var to: Node = crew_menu if on else _crew_orders
	for button: Button in from.get_children():
		from.remove_child(button)
		to.add_child(button)
		button.custom_minimum_size = Vector2(72.0, FINGER) if on else Vector2.ZERO
	unfold.set_pressed_no_signal(false)
	crew_menu.hide()


func _shown(group: Control) -> Array:
	return group.get_children().filter(func(button: Button) -> bool: return button.visible and button != _cancel).map(_spec)


## A button, the least width it needs, and whether it takes a part of the width that is left.
func _spec(button: Button) -> Array:
	return [button, _least(button), true]


func _least(button: Button) -> float:
	return maxf(button.get_minimum_size().x, FINGER)


## A place may be empty.
func _height(button: Button) -> float:
	if button == null:
		return 0.0
	if button in [_cancel, unfold]:
		# They may share a place, which must not change the height of the row.
		return maxf(_cancel.get_minimum_size().y, _last_height())
	return button.get_combined_minimum_size().y if button is CrewButton else button.get_minimum_size().y


## Of "Crew orders", also while it says "Back".
func _last_height() -> float:
	return unfold.get_theme_font(&"font").get_multiline_string_size(_last_words(), HORIZONTAL_ALIGNMENT_LEFT, -1,
			unfold.get_theme_font_size(&"font_size")).y + unfold.get_theme_stylebox(&"normal").get_minimum_size().y


func _crew_specs(from: int, to: int) -> Array:
	return crews.get_children().slice(from, to).map(func(button: Button) -> Array: return [button, _crew_width(), true])


func _crew_width() -> float:
	return maxf(CREW_WIDTHS[_words_of_crews] * TextSize.factor, FINGER)


func _needed(row: Array) -> float:
	return _sum(row.map(func(spec: Array) -> float: return spec[1]))


## With the gaps between them.
func _sum(widths: Array) -> float:
	return widths.reduce(func(sum: float, width: float) -> float: return sum + width + GAP, -GAP)


func _get_minimum_size() -> Vector2:
	return Vector2(0.0, _heights.reduce(func(sum: float, height: float) -> float: return sum + height + GAP, -GAP))


func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN and is_node_ready():
		_place()


## On a large screen the bar stands in the middle, closer to where the player looks. All rows start
## at the same place.
func _start() -> float:
	if _rows.is_empty() or size.x < WIDE:
		return 0.0
	var widest: float = _rows.reduce(func(most: float, row: Array) -> float: return maxf(most, _sum(_widths(row, size.x))), 0.0)
	return floorf(maxf(size.x - maxf(widest, _places * (MOST * TextSize.factor + GAP) - GAP), 0.0) / 2.0)


## Whether the bar stands away from the edge, so that what opens above it is in the middle too.
func _is_away() -> bool:
	return _start() > GAP


func _place() -> void:
	for group: Control in [pace, crews, _actions, _crew_orders, _tabs]:
		fit_child_in_rect(group, Rect2(Vector2.ZERO, size))
	# When the bar stands away from the edge, so does what opens above it.
	for panels in _over_bar:
		panels.alignment = (FlowContainer.ALIGNMENT_CENTER if _is_away() else FlowContainer.ALIGNMENT_BEGIN)
	var y := 0.0
	for index in _rows.size():
		if index == _beam_from:
			_place_beam(y - GAP)
		_place_row(_rows[index], y, _heights[index])
		y += _heights[index] + GAP


func _place_row(row: Array, y: float, height: float) -> void:
	var widths := _widths(row, size.x)
	var x := _start()
	if _is_away() and row[0][0] in menu.tabs.values():
		# The groups stay below the things they hold.
		x = floorf((size.x - _sum(widths)) / 2.0)
	for index in row.size():
		if row[index][0] != null:
			row[index][0].position = Vector2(x, y)
			row[index][0].size = Vector2(widths[index], height)
		x += widths[index] + GAP


## What each place of a row gets, once those that grow have shared what is left of `width`.
func _widths(row: Array, width: float) -> Array[float]:
	var widths: Array[float] = []
	widths.assign(row.map(func(spec: Array) -> float: return spec[1]))
	var growing := range(row.size()).filter(func(index: int) -> bool: return row[index][2])
	# Those that reach their limit first leave more for the others.
	growing.sort_custom(func(one: int, other: int) -> bool: return widths[one] > widths[other] or widths[one] == widths[other] and one < other)
	var left := maxf(width - _needed(row), 0.0)
	for index in growing.size():
		var more := minf(floorf(left / (growing.size() - index)), maxf(MOST * TextSize.factor - widths[growing[index]], 0.0))
		widths[growing[index]] += more
		left -= more
	return widths


## From here to the edges of the screen, also where nothing can be pressed.
func _place_beam(y: float) -> void:
	var screen := get_viewport_rect().size
	var at := Vector2(-global_position.x, y)
	fit_child_in_rect(_beam, Rect2(at, Vector2(screen.x, screen.y - global_position.y - y)))


func _count_crews() -> void:
	# A relief crew leaves from the middle of the row, and the others keep their buttons.
	var ids := _crews_shown.map(func(crew: Dictionary) -> int: return crew.id)
	for button in crews.get_children():
		if button.get_meta("crew") not in ids:
			crews.remove_child(button)
			button.queue_free()
	for index in _crews_shown.size():
		var crew: Dictionary = _crews_shown[index]
		if index == crews.get_child_count():
			crews.add_child(_new_crew_button())
		crews.get_child(index).name = "Crew%d" % crew.id
		crews.get_child(index).set_meta("crew", crew.id)


## One button for each crew, with its health and what it is doing.
func _show_crews() -> void:
	for index in _crews_shown.size():
		var crew: Dictionary = _crews_shown[index]
		var button: CrewButton = crews.get_child(index)
		button.show_crew(crew, _words_on(crew), _all_words_on(crew), crew.id in charged, crew.id in idle)


## In one line, something that the player should act on takes the place of the name or the task:
## what a feature has to say, that the crew is down, or the health of a hurt one.
func _words_on(crew: Dictionary) -> String:
	_job_room = JobMark.room(crew)
	var note: String = crew_notes.get(crew.id, "")
	if crew.id in short_notes:
		var is_one_line: bool = crew.id in crews_to_move or _words_of_crews not in [CrewWords.NAMES, CrewWords.SHORT]
		note = _first_with_room([note, short_notes[crew.id]], "%d " % crew.id if is_one_line else "\n")
	var health := _health_of(crew)
	if crew.id in crews_to_move and _words_of_crews in [CrewWords.NAMES, CrewWords.SHORT]:
		return "%d %s\n%s" % [crew.id, note, crew.name if _words_of_crews == CrewWords.NAMES else _short_task(crew)]
	match _words_of_crews:
		CrewWords.NAMES:
			var task := tr(_task(crew))
			if not note.is_empty():
				# Both, where there is room.
				var both := tr("screen.crew.task.note").format({"note": note, "task": task})
				task = both if _has_room("\n" + both) else note
			var head := "%d %s" % [crew.id, crew.name]
			if crew.health == 0:
				# In the larger line, and the name in the other.
				head = "%d %s" % [crew.id, tr(_task(crew))]
				task = crew.name if note.is_empty() else note
			elif not health.is_empty():
				head = _first_with_room(["%s %s" % [head, health], "%s %d" % [head, crew.health], "%d %s" % [crew.id, health]])
			return "%s\n%s" % [head, task]
		CrewWords.SHORT:
			var head := "%d" % crew.id if health.is_empty() else _first_with_room(["%d %s" % [crew.id, health], "%d: %d" % [crew.id, crew.health]])
			if crew.health == 0:
				return "%d %s\n%s" % [crew.id, _short_task(crew), crew.name if note.is_empty() else note]
			return "%s\n%s" % [head, _short_task(crew) if note.is_empty() else note]
	if not note.is_empty():
		# Two numbers side by side would read as one.
		return ("%d: %s" if note.left(1).is_valid_int() else "%d %s") % [crew.id, note]
	if crew.health == 0:
		return "%d %s" % [crew.id, _short_task(crew)]
	if not health.is_empty():
		return _first_with_room(["%d %s" % [crew.id, health], "%d: %d" % [crew.id, crew.health]])
	match _words_of_crews:
		CrewWords.NAME_ONLY:
			return "%d %s" % [crew.id, crew.name]
		CrewWords.ONE_LINE:
			return "%d %s" % [crew.id, _short_task(crew)]
	return "%d" % crew.id


## Nothing for a crew that is well, or down, which its task says.
func _health_of(crew: Dictionary) -> String:
	return "%d/%d" % [crew.health, crew.max_health] if crew.health > 0 and crew.health < crew.max_health else ""


func _has_room(words: String) -> bool:
	return (crews.get_child(0) as CrewButton).width_for(words) <= _crew_room - _job_room


## The last one if none has room.
func _first_with_room(choices: Array[String], before := "") -> String:
	for words in choices:
		if _has_room(before + words):
			return words
	return choices[-1]


## For a screen reader, and for a mouse that rests on it.
func _all_words_on(crew: Dictionary) -> String:
	var task := tr(_task(crew))
	if crew.id in crew_notes:
		task = tr("screen.crew.task.note").format({"note": crew_notes[crew.id], "task": task})
	return tr("screen.crew.button").format({"number": crew.id, "crew": crew.name, "health": crew.health, "task": task}) + (
			" " + LevelWords.of_crew(crew) if crew.has("specialist") else " " + SupplyWords.of_crew(crew) if crew.has("relief") else "")


func _new_crew_button() -> CrewButton:
	var button := CrewButton.new()
	button.set_meta(&"in_bar", true)
	button.pressed.connect(func() -> void:
		menu.close()
		crew_pressed.emit(button.get_meta("crew")))
	return button


func _new_button(called: String, key: String) -> Button:
	var button := Button.new()
	button.name = called
	button.text = key
	button.focus_mode = Control.FOCUS_ACCESSIBILITY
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
