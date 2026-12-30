class_name StatusPanel
extends PanelContainer
## Says what the fall is doing and what is in store, and shows short messages.

## A message came or went.
signal notice_changed(notice: Control)

## How long a short message stays, in seconds.
const NOTICE_TIME := 5.0

## Where the story reader greets the player as a run opens. Hidden while the story is off.
@onready var story_opening: Label = %StoryOpening

@onready var _phase: Label = %Phase
@onready var _stores: Label = %Stores
@onready var _status: Label = %Status
@onready var _notice: Label = %Notice
@onready var _notice_timer: Timer = %NoticeTimer


func _ready() -> void:
	_notice_timer.timeout.connect(hide_notice)
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)


## Lets a line wrap when it is wider than the screen.
func fit_text() -> void:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	for line: Label in [_phase, _stores]:
		TextSize.wrap(line, room)
	for line: Label in [_status, _notice]:
		line.custom_minimum_size.x = minf(280.0 * TextSize.factor, room)


func show_status(text: String) -> void:
	_status.text = text


## Answers an action that has no other visible result.
func show_notice(text: String) -> void:
	_notice.text = text
	_notice.show()
	_notice_timer.start(NOTICE_TIME)
	notice_changed.emit(_notice)


func hide_notice() -> void:
	_notice.hide()
	notice_changed.emit(_notice)


## Keeps a message up, however long that takes, for example while the game is paused.
func hold_notice(hold: bool) -> void:
	_notice_timer.paused = hold


func phase_text() -> String:
	return _phase.text


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	var steps_left: int = snapshot.phase_ends_at_step - snapshot.step
	_show_phase(snapshot, ceili(float(steps_left) / steps_per_second))
	_stores.text = tr("screen.stores").format({"metal": snapshot.metal, "rare": snapshot.rare_metal,
			"health": snapshot.pad.health, "max_health": snapshot.pad.max_health})
	_stores.show()
	fit_text()


func _show_phase(snapshot: Dictionary, seconds_left: int) -> void:
	var phase: String = snapshot.phase if snapshot.outcome == null else "over"
	_phase.text = tr("screen.phase." + phase).format({"fall": snapshot.fall, "last_fall": snapshot.last_fall,
			"time": "%d:%02d" % [seconds_left / 60, seconds_left % 60]})
	_phase.add_theme_color_override("font_color",
			Palette.DANGER if snapshot.phase in ["warning", "fall"] else Palette.HULL_LIGHT)
	_phase.show()
