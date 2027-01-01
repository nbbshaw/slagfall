class_name OverlayScreen
extends CanvasLayer
## A page with a title, a Back button and room to scroll. It lies on top of the open screen.
## Whoever opens it frees it when it sends `closed`. Connect that with CONNECT_DEFERRED.

signal closed

## Layout units that one press of an arrow key scrolls.
const KEY_SCROLL := 60

## The key of the page's title.
@export var title := ""

var _quit_on_go_back := true

@onready var _back: Button = %Back
@onready var _scroll: ScrollContainer = %Scroll
@onready var _content: Container = %Content


func _ready() -> void:
	(%Title as Label).text = title
	_back.pressed.connect(closed.emit)
	_back.grab_focus()
	# Android's back button would close the game.
	_quit_on_go_back = get_tree().quit_on_go_back
	FitScroll.let_buttons_scroll(_content)
	# Pages and sections add their buttons later.
	get_tree().node_added.connect(_on_node_added)
	get_tree().quit_on_go_back = false


func _exit_tree() -> void:
	get_tree().quit_on_go_back = _quit_on_go_back
	get_tree().node_added.disconnect(_on_node_added)


func _on_node_added(node: Node) -> void:
	if node is Button and _content.is_ancestor_of(node):
		FitScroll.let_buttons_scroll(node)


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_GO_BACK_REQUEST:
		closed.emit()


# A section that waits for a key reads it in _input, before this can.
func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"cancel") and not KeyBindings.presses_button(get_viewport(), event):
		closed.emit()
	elif event.is_action_pressed(&"ui_down", true):
		_scroll.scroll_vertical += KEY_SCROLL
	elif event.is_action_pressed(&"ui_up", true):
		_scroll.scroll_vertical -= KEY_SCROLL
	elif event.is_action_pressed(&"ui_page_down", true):
		_scroll.scroll_vertical += int(_scroll.size.y)
	elif event.is_action_pressed(&"ui_page_up", true):
		_scroll.scroll_vertical -= int(_scroll.size.y)
	get_viewport().set_input_as_handled()


func _add_heading(text: String) -> void:
	_add_label(text).theme_type_variation = &"TitleLabel"


## Adds a button as wide as the page, so that long words in any language have room.
func _add_button(button_name: String, text: String) -> Button:
	var button := Button.new()
	button.name = button_name
	button.text = text
	button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	button.custom_minimum_size.y = 48
	_content.add_child(button)
	return button


func _add_label(text: String) -> Label:
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_content.add_child(label)
	return label
