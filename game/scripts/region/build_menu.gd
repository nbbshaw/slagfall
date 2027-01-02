class_name BuildMenu
extends WrapRow
## Everything that can be put on the map, behind one button, so that the bar keeps its places. What
## it offers stands in groups. A short list shows them all, and a longer one shows one group at a
## time, with a button for each group in the bar, close to the thumb.

signal opened
## Another group shows now.
signal group_changed
## A greyed out button was pressed, and this is why it does nothing.
signal refused(why: String)

## The least width of a button.
const LEAST_WIDTH := 72.0
## What belongs to each group, in the order in which it stands there: the kind of a building, or the
## name of the button of anything else. Something new needs a place here.
const GROUPS: Dictionary[StringName, Array] = {
	&"supply": [&"sulphur_drill", &"powder_workshop", &"storehouse", &"Belt", &"Road", &"NewTruck", &"LevelUp", &"Hiring", &"Memorial"],
	&"fight": [&"ground_gun", &"mortar", &"GuardRig"],
	&"defend": [&"BuildShield", &"Beacon", &"Walls", &"watch_mast"],
	&"power": [&"power_generator"],
}
## Holds a new shield, which a player may need in a hurry, so it is the first one to show.
const FIRST := &"defend"
## Up to so many things show together. Choosing a group first would only be one more press.
const MOST_TOGETHER := 6
## Lets two lines fit on a phone on its side.
const LINE_GAP := 4

## Whether the run is over, so that nothing can be built any more.
var is_run_over := false
## Whether a place is being chosen for something that is not from here, such as a shield.
var places_other := false
## Whether other buttons stand in the place of the one that opens this. The keys still work then.
var is_covered := false

## Opens and closes this. Stands in the row of orders.
var opener := Button.new()
## A button for each group. They stand in the bar while this is open.
var tabs: Dictionary[StringName, Button] = {}

var _shown := WrapRow.new()
## Keeps the offers of the other groups. It never shows.
var _others := WrapRow.new()
var _group := FIRST
## Whether the groups show one at a time. Stays so for the whole run, and so does the button of a
## group that had something to offer, so that nothing moves when an offer ends.
var _is_split := false


func _init() -> void:
	name = "BuildMenu"
	mouse_filter = MOUSE_FILTER_IGNORE
	add_theme_constant_override(&"v_separation", LINE_GAP)
	hide()
	for row: WrapRow in [_shown, _others]:
		row.mouse_filter = MOUSE_FILTER_IGNORE
		row.add_theme_constant_override(&"v_separation", LINE_GAP)
		add_child(row)
	_others.hide()
	for group in GROUPS:
		var tab := Button.new()
		tab.name = "Group_" + group
		tab.text = "buildings.group." + group
		tab.toggle_mode = true
		tab.theme_type_variation = &"ChoiceButton"
		tab.focus_mode = Control.FOCUS_ACCESSIBILITY
		tab.pressed.connect(_choose_group.bind(group))
		tab.hide()
		tabs[group] = tab
	opener.name = "Build"
	opener.text = "buildings.build"
	opener.toggle_mode = true
	opener.theme_type_variation = &"ChoiceButton"
	opener.focus_mode = Control.FOCUS_ACCESSIBILITY
	opener.pressed.connect(_press)


func _ready() -> void:
	super()
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	for button in offers():
		_fit_button(button)


## All that it holds, also what is in the other groups. Those that are hidden are not for now.
func offers() -> Array[Button]:
	var found: Array[Button] = []
	found.assign(_shown.get_children() + _others.get_children())
	return found


## The menu that holds this button, if it is in one.
static func of(button: Button) -> BuildMenu:
	return button.get_parent().get_parent() as BuildMenu if button.get_parent() is WrapRow else null


## Whether the bar has to show a button for each group.
func has_tabs() -> bool:
	return visible and _is_split


## The button to press next on the way to this one.
func way_to(button: Button) -> Button:
	if not visible:
		return opener
	return button if button.is_visible_in_tree() else tabs[_group_of(button)]


## Whether a button can be used now, even if this has to be opened to see it.
static func has_in_reach(button: Button) -> bool:
	var menu := of(button)
	if menu == null and button.get_parent() != null and button.get_parent().name in [&"CrewOrders", &"CrewMenu"]:
		# An order for a crew, which may be behind a button.
		return button.visible
	if menu == null:
		return button.is_visible_in_tree()
	return button.visible and (menu.is_visible_in_tree() or menu.opener.is_visible_in_tree()
			or menu.is_covered and menu.get_parent().is_visible_in_tree())


## Takes the buttons of all features. Those that are hidden have nothing to offer now.
func gather(new_offers: Array[Button]) -> void:
	for button in new_offers:
		if button.get_parent() == null:
			OrderBar.explain(button, refused)
			button.pressed.connect(close)
			button.minimum_size_changed.connect(_fit_button.bind(button))
			button.custom_minimum_size = Vector2(LEAST_WIDTH, 48.0)
			_others.add_child(button)
		_fit_button(button)
	_show_groups()
	if opener.disabled:
		close()
	show_pressed()


## Another run may be in a region with less to build.
func start_run() -> void:
	close()
	_group = FIRST
	_is_split = false
	for tab: Button in tabs.values():
		tab.hide()


## The button is greyed out while a place is being chosen. Beside "Build here", it would look like
## the one that builds, and opening this lets go of what is being placed.
func show_pressed() -> void:
	var is_placing := not visible and (places_other or offers().any(
			func(button: Button) -> bool: return button.visible and button.button_pressed))
	OrderBar._set_off(opener, tr("screen.refused.run_over") if is_run_over else tr("screen.order.placing") if is_placing else "")
	opener.set_pressed_no_signal(visible)


func close() -> void:
	if visible:
		hide()
		show_pressed()


func _press() -> void:
	if visible:
		close()
		return
	opened.emit()
	if not _has_offers(_group):
		_group = _first_group()
	_show_groups()
	show()
	show_pressed()


func _choose_group(group: StringName) -> void:
	_group = group
	_show_groups()
	group_changed.emit()


func _show_groups() -> void:
	var all := offers()
	if all.filter(func(button: Button) -> bool: return button.visible).size() > MOST_TOGETHER:
		_is_split = true
	for group in GROUPS:
		var tab := tabs[group]
		if _has_offers(group):
			tab.show()
		OrderBar._set_off(tab, "" if _has_offers(group) else tr("buildings.group.nothing_now"))
		tab.set_pressed_no_signal(group == _group)
	all.sort_custom(func(one: Button, other: Button) -> bool: return _place_of(one) < _place_of(other))
	var in_view := all.filter(func(button: Button) -> bool: return not _is_split or _group_of(button) == _group)
	if in_view == _shown.get_children():
		return
	for button in all:
		var row := _shown if button in in_view else _others
		if button.get_parent() != row:
			button.reparent(row, false)
		row.move_child(button, -1)


func _has_offers(group: StringName) -> bool:
	return offers().any(func(button: Button) -> bool: return button.visible and _group_of(button) == group)


func _first_group() -> StringName:
	for group in GROUPS:
		if _has_offers(group):
			return group
	return FIRST


## A kind of building that no group names goes to the first one, so that it can still be built.
static func _group_of(button: Button) -> StringName:
	for group in GROUPS:
		if _id_of(button) in GROUPS[group]:
			return group
	return GROUPS.keys()[0]


static func _place_of(button: Button) -> int:
	var at := 0
	for group in GROUPS:
		if _id_of(button) in GROUPS[group]:
			return at + GROUPS[group].find(_id_of(button))
		at += GROUPS[group].size()
	return at


## The same button may stand for another kind of building in the next run.
static func _id_of(button: Button) -> StringName:
	return button.get_meta(&"kind", button.name)


## Setting the same words or width again changes nothing, so this may come after every snapshot.
func _fit_button(button: Button) -> void:
	if is_inside_tree():
		# Large words grow less on a low screen, as those of the bar do, or a button would not show whole.
		var is_low := TextSize.factor >= OrderBar.LARGE_TEXT and SafeArea.room(self).y < OrderBar.SMALL_SCREEN
		button.theme_type_variation = &"BarButton" if is_low else &"ChoiceButton"
		LineIcons.fit(button)
		TextSize.wrap_button(button, SafeArea.room(self).x, LEAST_WIDTH)
