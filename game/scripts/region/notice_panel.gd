class_name NoticePanel
extends PanelContainer
## Shows a short message above the buttons. It lies over the map and lets touches through,
## so that a message never moves a panel or takes a tap.

## A message came, also when it is the same as the last. For its going, see `visibility_changed`.
signal message_shown(text: String)

## How long a message stays, in seconds.
const SHOW_TIME := 5.0
## In layout units, at the normal text size.
const WIDTH := 320.0

@onready var _text: Label = %Notice
@onready var _timer: Timer = %NoticeTimer


func _ready() -> void:
	_timer.timeout.connect(hide)
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	# The lines of a text are counted a moment after its width changes, for example when a phone
	# turns. Without this the panel would keep its old height and reach off the screen.
	_text.minimum_size_changed.connect(reset_size, CONNECT_DEFERRED)
	fit_text()


func fit_text() -> void:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	_text.custom_minimum_size.x = minf(WIDTH * TextSize.factor, room)
	reset_size.call_deferred()


## Answers an action that has no other visible result.
func show_notice(text: String) -> void:
	# The same message again would look as if nothing had happened.
	if visible and _text.text == text and not Motion.reduced:
		create_tween().tween_property(self, "modulate:a", 1.0, 0.3).from(0.3)
	_text.text = text
	show()
	fit_text()
	_timer.start(SHOW_TIME)
	message_shown.emit(text)


## Takes a message away, unless another one has already taken its place.
func take_back(text: String) -> void:
	if _text.text == text:
		hide()


## Whether a screen reader says each message as it comes.
func read_out(on: bool) -> void:
	_text.accessibility_live = AccessibilityServer.LIVE_POLITE if on else AccessibilityServer.LIVE_OFF


## Keeps a message up, however long that takes, for example while the game is paused.
func hold(on: bool) -> void:
	_timer.paused = on
