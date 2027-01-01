class_name BuildMenu
extends WrapRow
## Everything that can be put on the map, behind one button, so that the orders of a chosen
## crew keep their room on a phone. While there is only one thing, its button takes the place
## of that one.

signal opened

## The least width of a button.
const LEAST_WIDTH := 72.0
## Lets two lines fit on a phone on its side.
const LINE_GAP := 4

## Opens and closes this. Stands in the row of orders.
var opener := Button.new()

## Stands in for the whole row of orders, Cancel too, while this takes its place on a small
## screen. Comes first, so that nobody has to scroll to it.
var alone := false:
	set(on):
		alone = on
		_close.visible = on

## Whether a place is being chosen for something that is not from here, such as a shield.
var places_other := false

var _close := Button.new()


func _init() -> void:
	name = "BuildMenu"
	mouse_filter = MOUSE_FILTER_IGNORE
	add_theme_constant_override(&"v_separation", LINE_GAP)
	hide()
	opener.name = "Build"
	opener.text = "buildings.build"
	opener.toggle_mode = true
	opener.theme_type_variation = &"ChoiceButton"
	opener.custom_minimum_size = Vector2(LEAST_WIDTH, 48)
	opener.focus_mode = Control.FOCUS_ACCESSIBILITY
	opener.hide()
	opener.pressed.connect(_press)
	_close.name = "CloseBuild"
	_close.text = "screen.order.cancel"
	_close.custom_minimum_size = Vector2(LEAST_WIDTH, 48)
	_close.focus_mode = Control.FOCUS_ACCESSIBILITY
	_close.hide()
	_close.pressed.connect(close)
	add_child(_close)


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
	if menu == null:
		return button.is_visible_in_tree()
	return button.visible and (menu.is_visible_in_tree() or menu.opener.is_visible_in_tree())


## Takes the buttons of all features. Those that are hidden have nothing to offer now.
func gather(offers: Array[Button]) -> void:
	var count: int = offers.reduce(func(sum: int, button: Button) -> int: return sum + int(button.visible), 0)
	for button in offers:
		_put(button, opener.get_parent() if count == 1 and button.visible else self)
	opener.visible = count > 1
	if count <= 1:
		close()
	show_pressed()


## The button is greyed out while a place is being chosen. Beside "Build here", it would look like
## the one that builds, and opening this lets go of what is being placed.
func show_pressed() -> void:
	opener.disabled = not visible and (places_other or get_children().any(
			func(button: Button) -> bool: return button.visible and button.button_pressed))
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


func _put(button: Button, row: Node) -> void:
	if button.get_parent() != row:
		if button.get_parent() == null:
			button.pressed.connect(close)
			button.minimum_size_changed.connect(_fit_button.bind(button))
		else:
			button.get_parent().remove_child(button)
		row.add_child(button)
		if row != self:
			row.move_child(button, opener.get_index() + 1)
	_fit_button(button)


## Setting the same words or width again changes nothing, so this may come after every snapshot.
func _fit_button(button: Button) -> void:
	if is_inside_tree():
		LineIcons.fit(button)
		TextSize.wrap_button(button, SafeArea.room(self).x, LEAST_WIDTH)
