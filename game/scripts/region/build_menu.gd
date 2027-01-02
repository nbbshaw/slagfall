class_name BuildMenu
extends WrapRow
## Everything that can be put on the map, behind one button, so that the bar keeps its places.

signal opened
## A greyed out button was pressed, and this is why it does nothing.
signal refused(why: String)

## The least width of a button.
const LEAST_WIDTH := 72.0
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


func _init() -> void:
	name = "BuildMenu"
	mouse_filter = MOUSE_FILTER_IGNORE
	add_theme_constant_override(&"v_separation", LINE_GAP)
	hide()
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
	for button: Button in get_children():
		_fit_button(button)


## Whether a button can be used now, even if this has to be opened to see it.
static func has_in_reach(button: Button) -> bool:
	var menu := button.get_parent() as BuildMenu
	if menu == null and button.get_parent() != null and button.get_parent().name in [&"CrewOrders", &"CrewMenu"]:
		# An order for a crew, which may be behind a button.
		return button.visible
	if menu == null:
		return button.is_visible_in_tree()
	return button.visible and (menu.is_visible_in_tree() or menu.opener.is_visible_in_tree()
			or menu.is_covered and menu.get_parent().is_visible_in_tree())


## Takes the buttons of all features. Those that are hidden have nothing to offer now.
func gather(offers: Array[Button]) -> void:
	for button in offers:
		if button.get_parent() == null:
			OrderBar.explain(button, refused)
			button.pressed.connect(close)
			button.minimum_size_changed.connect(_fit_button.bind(button))
			button.custom_minimum_size = Vector2(LEAST_WIDTH, 48.0)
			add_child(button)
		_fit_button(button)
	if opener.disabled:
		close()
	show_pressed()


## The button is greyed out while a place is being chosen. Beside "Build here", it would look like
## the one that builds, and opening this lets go of what is being placed.
func show_pressed() -> void:
	var is_placing := not visible and (places_other or get_children().any(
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
	show()
	show_pressed()


## Setting the same words or width again changes nothing, so this may come after every snapshot.
func _fit_button(button: Button) -> void:
	if is_inside_tree():
		LineIcons.fit(button)
		TextSize.wrap_button(button, SafeArea.room(self).x, LEAST_WIDTH)
