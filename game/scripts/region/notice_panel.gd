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
## How long talk stays, in seconds: this much, and longer for a long line.
const TALK_TIME := 5.0
const LONGEST_TALK := 9.0
const LETTERS_PER_SECOND := 15.0

var _corner := Vector2.ZERO
var _room_at_top := 0.0
## The frame in which the last message came.
var _came_in := -1

## Whether the last press put a message away.
var was_pressed := false

## Whether this is only talk, from Tally or a crew, and not a message of the game.
var _is_talk := false

@onready var _text: Label = %Notice
@onready var _timer: Timer = %NoticeTimer
@onready var _tag: Label = %CommsTag
@onready var _answer_tag: Label = %AnswerTag
@onready var _answer: Label = %Answer


func _ready() -> void:
	_timer.timeout.connect(hide)
	# Above the orders, which come later in the scene.
	z_index = 1
	resized.connect(_stay_in_corner)
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	# The lines of a text are counted a moment after its width changes, for example when a phone
	# turns. Without this the panel would keep its old height and reach off the screen.
	for label: Label in [_text, _answer]:
		label.minimum_size_changed.connect(reset_size, CONNECT_DEFERRED)
	fit_text()


func fit_text() -> void:
	_text.custom_minimum_size.x = _width()
	_answer.custom_minimum_size.x = _width()
	reset_size.call_deferred()


func _width() -> float:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	return minf(WIDTH * TextSize.factor, minf(room, _room_at_top) if top_level else room)


## Where its top right corner is while it is at the top.
func corner() -> Vector2:
	return _corner


## Moves to the top right `corner`, no wider than `room`. On a phone on its side, the place above
## the buttons is the middle of the map, where a message would hide what it warns of.
func go_to_top(corner: Vector2, room: float) -> void:
	_corner = corner
	_room_at_top = room - get_theme_stylebox(&"panel").get_minimum_size().x
	if not top_level:
		top_level = true
		set_anchors_preset(Control.PRESET_TOP_LEFT)
	fit_text()
	_stay_in_corner()


## Moves back above the buttons.
func go_to_bottom() -> void:
	if top_level:
		top_level = false
		grow_horizontal = Control.GROW_DIRECTION_BOTH
		grow_vertical = Control.GROW_DIRECTION_BEGIN
		set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
		fit_text()


## Puts it this much lower than right above the buttons. They still get the touches there.
func lower(by: float) -> void:
	if top_level or is_equal_approx(offset_bottom, by):
		return
	offset_top += by - offset_bottom
	offset_bottom = by


func _stay_in_corner() -> void:
	if top_level:
		position = _corner - Vector2(size.x, 0.0)


## A press on a message puts it away, for example to see what it covers. The map still gets it.
func _input(event: InputEvent) -> void:
	# A touch comes twice, the second time as a mouse.
	var pressed: bool = ((event is InputEventScreenTouch or event is InputEventMouseButton)
			and event.pressed and event.device != InputEvent.DEVICE_ID_EMULATION)
	if not pressed:
		return
	was_pressed = is_visible_in_tree() and Rect2(Vector2.ZERO, size).has_point(make_input_local(event).position)
	if was_pressed:
		hide()


## Answers an action that has no other visible result.
func show_notice(text: String) -> void:
	# The same message again would look as if nothing had happened.
	if visible and not _is_talk and _text.text == text and not Motion.reduced:
		create_tween().tween_property(self, "modulate:a", 1.0, 0.3).from(0.3)
	_set_talk(false)
	_text.text = text
	_came_in = Engine.get_process_frames()
	show()
	fit_text()
	_timer.start(SHOW_TIME)
	message_shown.emit(text)


## Shows news without taking the place of a message that came at the same moment.
func add_news(text: String) -> void:
	var came_now := visible and not _is_talk and _came_in == Engine.get_process_frames() and not _text.text.is_empty()
	if came_now and text in _text.text:
		return
	show_notice(_text.text + "\n" + text if came_now else text)


## Takes a message away, unless another one has already taken its place.
func take_back(text: String) -> void:
	if not _is_talk and _text.text == text:
		hide()


## Whether a message with these words in it can be read now.
func is_showing(text: String) -> bool:
	return visible and not _is_talk and not text.is_empty() and text in _text.text


## Shows a line that somebody says, under the speaker's tag. Any message takes its place at once, and
## it takes the place of none. `answers` puts it below the line that is there.
func show_comms(tag: String, by_tally: bool, text: String, answers := false) -> void:
	if visible and not _is_talk:
		return
	var label := _answer_tag if answers else _tag
	label.text = tag
	label.theme_type_variation = &"TallyTag" if by_tally else &"CrewTag"
	(_answer if answers else _text).text = text
	_set_talk(true, answers)
	show()
	fit_text()
	_timer.start(clampf(2.0 + text.length() / LETTERS_PER_SECOND, TALK_TIME, LONGEST_TALK))


## Whether this shows talk now.
func is_comms() -> bool:
	return visible and _is_talk


func drop_comms() -> void:
	if is_comms():
		hide()


## Takes a message away, because the player has gone on. Talk has nothing to do with that and stays.
func make_way() -> void:
	if not _is_talk:
		hide()


## How large this would be with such a line.
func size_with(tag: String, text: String, answers: bool) -> Vector2:
	var found := get_theme_stylebox(&"panel").get_minimum_size()
	var gap: int = _text.get_parent().get_theme_constant(&"separation")
	found.x += _width()
	found.y += _height_of(tag, _answer_tag, &"TallyTag") + gap + _height_of(text, _answer, &"Label")
	if answers:
		found.y += _tag.get_combined_minimum_size().y + _text.get_combined_minimum_size().y + 2.0 * gap
	return found


func _height_of(text: String, label: Label, type: StringName) -> float:
	var words := label.get_theme_font(&"font").get_multiline_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, _width(),
			label.get_theme_font_size(&"font_size", type))
	var lines := roundf(words.y / label.get_theme_font(&"font").get_height(label.get_theme_font_size(&"font_size", type)))
	return ceilf(words.y + (lines - 1.0) * label.get_theme_constant(&"line_spacing")) \
			+ label.get_theme_stylebox(&"normal", type).get_minimum_size().y


func _set_talk(on: bool, with_answer := false) -> void:
	_is_talk = on
	_text.theme_type_variation = &"" if on else &"NoticeLabel"
	_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT if on else HORIZONTAL_ALIGNMENT_CENTER
	_tag.visible = on
	_answer_tag.visible = with_answer
	_answer.visible = with_answer


## Whether a screen reader says each message as it comes.
func read_out(on: bool) -> void:
	for label: Label in [_text, _answer]:
		label.accessibility_live = AccessibilityServer.LIVE_POLITE if on else AccessibilityServer.LIVE_OFF


## Keeps a message up, however long that takes, for example while the game is paused.
func hold(on: bool) -> void:
	_timer.paused = on
