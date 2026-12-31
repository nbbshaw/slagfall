class_name FrameMeter
extends Label
## Says how smoothly the game draws on this device: frames a second, and the slowest
## frame of the last 10 seconds.

const KEPT_MS := 10_000

## When each recent frame came, and how long it took, both in microseconds.
var _times: Array[int] = []
var _lengths: Array[int] = []
var _last := 0
var _shown := 0


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	text = describe()
	fit_text()


## Takes the room of the longest numbers from the start. Otherwise the buttons beside it could
## move to another row whenever a number gets longer or shorter.
func fit_text() -> void:
	var now := text
	text = words(999, 9999)
	TextSize.wrap(self, SafeArea.room(self).x)
	custom_minimum_size.x = get_combined_minimum_size().x
	text = now


## Counts frames all the time, so that opening this shows what came before.
func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	if _last > 0:
		add_frame(now, now - _last)
	# Frames that are held back to save the battery are not slow ones.
	_last = 0 if FrameSaver.saving else now
	if is_visible_in_tree() and now - _shown > 500_000:
		_shown = now
		text = describe()


func add_frame(now: int, length: int) -> void:
	_times.append(now)
	_lengths.append(length)
	var old := 0
	while now - _times[old] > KEPT_MS * 1000:
		old += 1
	if old > 0:
		_times = _times.slice(old)
		_lengths = _lengths.slice(old)


func describe() -> String:
	return words(roundi(Engine.get_frames_per_second()), ceili(_lengths.max() / 1000.0) if _lengths else 0)


func words(rate: int, slowest: int) -> String:
	return tr("screen.setup.frames").format({
		"rate": rate,
		"slowest": slowest,
		"device": OS.get_model_name(),
	})


func _notification(what: int) -> void:
	# Time spent in another app, or under a screen such as the settings, is not a slow frame.
	if what in [NOTIFICATION_APPLICATION_RESUMED, NOTIFICATION_ENABLED]:
		_last = 0
