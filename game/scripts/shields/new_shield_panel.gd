class_name NewShieldPanel
extends PlacingPanel
## Says what a new shield would cover at a place, with the button that builds it there.

signal build_pressed

## The width of the words, which leaves room for the button beside them.
const NARROW := 176.0
## The same on a phone held sideways, which has more width than height to spare. Large text needs
## the width for the button.
const WIDE := 300.0
const LARGE_TEXT := 1.5

@onready var _build: Button = %BuildShieldHere


func _ready() -> void:
	super()
	_build.pressed.connect(build_pressed.emit)


## The button is greyed out until a place is chosen. It has the price, because New shield makes way
## for this panel on a small screen.
func show_place(words: String, chosen: bool, metal: int, rare_metal: int) -> void:
	var is_large := TextSize.factor >= LARGE_TEXT
	var is_wide := get_viewport_rect().size.y < StatusPanel.LOW_SCREEN and not is_large
	# As tall as many lines of large text, it would not fit into view.
	_build.size_flags_vertical = Control.SIZE_SHRINK_BEGIN if is_large else Control.SIZE_FILL
	_say(words, WIDE if is_wide else NARROW)
	_build.text = tr("shields.build_here").format({"metal": metal, "rare": rare_metal})
	_build.disabled = not chosen
	_appear()
