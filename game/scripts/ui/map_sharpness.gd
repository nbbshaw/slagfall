class_name MapSharpness
extends Node
## Draws the map with fewer pixels on a phone that cannot keep up. Words and buttons on the
## panels stay sharp. It tries this once: if the frames get no faster, something else is slow,
## and the map is sharp again. Nothing is saved, because the phone may only have been hot.

signal changed(sharpness: float)

## Of the width and of the height.
const LOWER := 0.75
## On a smaller screen, in pixels on its short side, the map's words would be hard to read.
const SMALLEST_SCREEN := 1080
## How long it watches, in seconds of play without a stop.
const WATCH_TIME := 5.0
## Left out after every stop and change, because the first frames are often slow.
const SETTLE_TIME := 2.0
## A frame that takes longer than this, in seconds, is slow.
const SLOW_FRAME := 1.0 / 50.0
## The frames must get faster by at least this share.
const WORTH_IT := 0.1

enum { WATCHING, TRYING, DONE }

## Asked every frame: whether a run goes on. Set by whoever adds this.
var is_playing: Callable = func() -> bool: return false

## A test replaces these.
var is_phone := OS.has_feature("mobile")
var short_side: Callable = func() -> int: return mini(get_window().size.x, get_window().size.y)

var _state := WATCHING
var _settled := 0.0
var _watched := 0.0
var _frames := 0
var _slow_frames := 0
## How long a frame took before the change, in seconds.
var _before := 0.0


func _process(delta: float) -> void:
	if _state == DONE or not is_phone:
		return
	if FrameSaver.saving or not is_playing.call():
		_begin()
		return
	if _settled < SETTLE_TIME:
		_settled += delta
		return
	_watched += delta
	_frames += 1
	_slow_frames += int(delta > SLOW_FRAME)
	if _watched >= WATCH_TIME:
		_decide(_watched / _frames, _slow_frames * 2 > _frames)
		_begin()


func _begin() -> void:
	_settled = 0.0
	_watched = 0.0
	_frames = 0
	_slow_frames = 0


func _decide(frame_time: float, mostly_slow: bool) -> void:
	if _state == TRYING:
		_state = DONE
		if frame_time > _before * (1.0 - WORTH_IT):
			_draw_at(1.0)
	elif mostly_slow and short_side.call() >= SMALLEST_SCREEN:
		_state = TRYING
		_before = frame_time
		_draw_at(LOWER)


func _draw_at(sharpness: float) -> void:
	get_viewport().scaling_3d_scale = sharpness
	changed.emit(sharpness)
