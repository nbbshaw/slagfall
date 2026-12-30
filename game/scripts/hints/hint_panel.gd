class_name HintPanel
extends PanelContainer
## The words of a hint, over the map and above any message. Lets touches through. Unlike a
## message it has no time limit: it stays until the player has done it or the moment is gone.
## Hud decides where it goes, and leaves it out on a screen that has no room for it.

## The words came, changed or went.
signal changed
signal hint_shown(text: String)

var _text := ""

@onready var _label: Label = %Hint


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	_label.minimum_size_changed.connect(changed.emit)


func has_hint() -> bool:
	return not _text.is_empty()


func show_hint(text: String) -> void:
	if text == _text:
		return
	_text = text
	_label.text = text
	fit_text()
	hint_shown.emit(text)


func clear() -> void:
	if has_hint():
		_text = ""
		changed.emit()


func fit_text() -> void:
	var room := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	TextSize.wrap(_label, minf(NoticePanel.WIDTH * TextSize.factor, room))
	# Counts the lines at once, also while hidden.
	_label.size.x = _label.custom_minimum_size.x
	_label.get_line_count()
	_label.update_minimum_size()
	changed.emit()


## Whether a screen reader says each hint as it comes.
func read_out(on: bool) -> void:
	_label.accessibility_live = AccessibilityServer.LIVE_POLITE if on else AccessibilityServer.LIVE_OFF
