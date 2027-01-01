class_name PlacingFeature
extends RegionFeature
## A feature whose things the player puts on the map, in the same way for all of them.
##
## Choosing a place shows the thing there, and choosing the same place again puts it there. A
## finger hides what is under it, and a wrong place costs metal, so one tap must not be enough.
## No finger hits the same tile twice from far away, so a second tap close to the first one counts.
## For things that can stand at any point, a second tap nearby may be meant to shift them a
## little, so a finger only ever moves those, and the button in the panel puts them there.
## With a mouse the preview is already in sight under the pointer, so there one click is, unless
## it came there only just now or something speaks against the place.

## Two taps closer together than this are one hasty tap, in milliseconds.
const TOO_SOON := 500
## A preview that a mouse brought to a place more recently than this has not been seen there yet.
const GLANCE := 250
## A finger's second tap this close to the first one means the same place, in layout units.
const SAME_TAP := 24.0

## Where the thing would stand, as the simulation says it, or nothing before a place is chosen.
## `refused` in it says why it may not.
var spot := {}

## Whether the thing can stand at any point, and not only on whole tiles or sides.
var at_any_point := false

## Where the mouse is, while that is what moves the preview.
var _mouse := Vector2.INF
var _seen_from := Transform3D()
var _shown_at := 0
## The place that a tap or click marked. It stays when the mouse moves on, for example to the button.
var _marked := {}
## Where exactly that tap or click was.
var _marked_at := Vector2i.ZERO
## When the mouse brought the preview to where it is, and where that was. A slow mouse moves on in
## steps too small to be another place each, so they are all compared with the first one.
var _came_at := 0
var _came_to := {}


## Asks the simulation about a place.
func _ask(_at: Vector2i) -> Dictionary:
	return {}


## Whether two answers of the simulation mean the same place.
func _is_same(_one: Dictionary, _other: Dictionary) -> bool:
	return false


## Whether two places are close both on the map and on the screen, in layout units, so that what
## a player saw at one of them also holds for the other.
func is_close(one: Dictionary, other: Dictionary, on_ground: float, on_screen: float) -> bool:
	if Vector2(one.x, one.y).distance_to(Vector2(other.x, other.y)) > on_ground:
		return false
	return camera.unproject_position(Ground.to_world(one.x, one.y)).distance_to(
			camera.unproject_position(Ground.to_world(other.x, other.y))) <= on_screen


## Whether the player should read what is said about `spot` before one click pays for it.
func _has_warning() -> bool:
	return false


## Draws the preview at `spot`.
func _draw_spot() -> void:
	pass


## Takes the preview away.
func _remove_preview() -> void:
	pass


## Gives the order for `spot`, or says why that is not possible, which costs nothing.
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
	_marked = {}
	_came_to = {}
	_mouse = Vector2.INF
	set_process(false)
	_remove_preview()


func place(at: Vector2i, _thing: Dictionary) -> void:
	var next := _ask(at)
	if next.is_empty():
		return
	var now := Time.get_ticks_msec()
	if not _marked.is_empty() and _is_marked(next, at):
		if now - _shown_at >= TOO_SOON:
			_confirm()
	elif _mouse != Vector2.INF and not camera.by_finger and _is_same(spot, next) and (spot.get("refused") != null
			or now - _came_at >= GLANCE and not _has_warning()):
		_confirm()
	else:
		_mouse = Vector2.INF
		_shown_at = now
		_marked = next
		_marked_at = at
		spot = next
		_draw_spot()
		_show_panel()


## Whether choosing a place means the one that is marked already, and so puts the thing there.
func _is_marked(next: Dictionary, at: Vector2i) -> bool:
	if at_any_point:
		return not camera.by_finger and next.x == _marked.x and next.y == _marked.y
	# Beside a place that is not allowed, a finger looks for one that is.
	return _is_same(_marked, next) or camera.by_finger and spot.get("refused") == null and is_close(
			{"x": _marked_at.x, "y": _marked_at.y}, {"x": at.x, "y": at.y}, INF, SAME_TAP)


## Other things on the map may have changed what is allowed there.
func ask_again() -> void:
	if not spot.is_empty():
		_move_to(Vector2i(spot.x, spot.y))


func _unhandled_input(event: InputEvent) -> void:
	# Godot also sends touches as mouse events.
	if not is_placing() or not _marked.is_empty() or event is not InputEventMouseMotion or event.device == InputEvent.DEVICE_ID_EMULATION:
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
	if _came_to.is_empty() or not spot.is_empty() and not _is_same(_came_to, spot):
		_came_at = Time.get_ticks_msec()
		_came_to = spot
	_show_panel()


func _move_to(at: Vector2i) -> void:
	var next := _ask(at)
	if not next.is_empty():
		spot = next
		_draw_spot()


## Why something cannot go to a place. The simulation may give reasons this does not know.
static func refusal(reason: String) -> String:
	var key := "screen.refused." + reason
	var words := TranslationServer.translate(key)
	return TranslationServer.translate("screen.refused.other") if words == key else words
