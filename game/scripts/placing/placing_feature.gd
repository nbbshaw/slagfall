class_name PlacingFeature
extends RegionFeature
## A feature whose things the player puts on the map, in the same way for all of them.
##
## Choosing a place shows the thing there, and choosing the same place again puts it there. A
## finger hides what is under it, and a wrong place costs metal, so one tap must not be enough.
## With a mouse the preview is already in sight under the pointer, so there one click is.

## Two taps closer together than this are one hasty tap, in milliseconds.
const TOO_SOON := 500

## Where the thing would stand, as the simulation says it, or nothing before a place is chosen.
## `refused` in it says why it may not.
var spot := {}

## Where the mouse is, while that is what moves the preview.
var _mouse := Vector2.INF
var _seen_from := Transform3D()
var _shown_at := 0


## Asks the simulation about a place.
func _ask(_at: Vector2i) -> Dictionary:
	return {}


## Whether two answers of the simulation mean the same place.
func _is_same(_one: Dictionary, _other: Dictionary) -> bool:
	return false


## Draws the preview at `spot`.
func _draw_spot() -> void:
	pass


## Takes the preview away.
func _remove_preview() -> void:
	pass


## Gives the order for `spot`, or says why that is not possible.
func _confirm() -> void:
	pass


func _show_panel() -> void:
	pass


## Whether a place is wanted now.
func is_placing() -> bool:
	return is_processing()


func _ready() -> void:
	set_process(false)


func start_placing() -> void:
	if orders.placing != self:
		orders.place_with(self, "")
	stop_placing()
	set_process(true)


## Forgets the place. Ending the choice is up to `orders`.
func stop_placing() -> void:
	spot = {}
	_mouse = Vector2.INF
	set_process(false)
	_remove_preview()


func place(at: Vector2i, _thing: Dictionary) -> void:
	var next := _ask(at)
	if next.is_empty():
		return
	if spot.is_empty() or not _is_same(spot, next):
		_mouse = Vector2.INF
		_shown_at = Time.get_ticks_msec()
		spot = next
		_draw_spot()
		_show_panel()
	elif _mouse != Vector2.INF or Time.get_ticks_msec() - _shown_at >= TOO_SOON:
		_confirm()


## Other things on the map may have changed what is allowed there.
func ask_again() -> void:
	if not spot.is_empty():
		_move_to(Vector2i(spot.x, spot.y))


func _unhandled_input(event: InputEvent) -> void:
	# Godot also sends touches as mouse events.
	if not is_placing() or event is not InputEventMouseMotion or event.device == InputEvent.DEVICE_ID_EMULATION:
		return
	_mouse = event.position
	_follow_mouse()


## The map can also move under a mouse that rests, by keys or the wheel.
func _process(_delta: float) -> void:
	if _mouse != Vector2.INF and camera.global_transform != _seen_from:
		_follow_mouse()


func _follow_mouse() -> void:
	_seen_from = camera.global_transform
	_move_to(Ground.to_units(camera.ground_at(_mouse)))
	_show_panel()


func _move_to(at: Vector2i) -> void:
	var next := _ask(at)
	if not next.is_empty():
		spot = next
		_draw_spot()


## Whether a key press is for the map: not a repeat, not a shortcut, and with this in sight.
func _is_order_key(event: InputEvent, button: Button) -> bool:
	return (button.is_visible_in_tree() and event.is_pressed() and not event.is_echo()
			and not event.ctrl_pressed and not event.meta_pressed and not event.alt_pressed)


## Why something cannot go to a place. The simulation may give reasons this does not know.
static func refusal(reason: String) -> String:
	var key := "screen.refused." + reason
	var words := TranslationServer.translate(key)
	return TranslationServer.translate("screen.refused.other") if words == key else words
