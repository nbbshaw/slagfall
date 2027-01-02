class_name TextSize
## Sets the size of all text at once. The sizes themselves are in scenes/ui/theme.tres.

## Things that size their own text join this group and have a `fit_text` method.
const GROUP := &"fits_text"

## The bar has many buttons in few rows. At the normal size its words are as large as all others,
## and from there they grow as if they were this small, so that large text still fits.
const GROW_LESS: Dictionary[StringName, float] = {&"BarButton": 13.0, &"CrewLabel": 13.0}

## 1 is the normal size. Change it with `apply`. The accessibility settings do.
static var factor := 1.0

static var _base := {}
static var _icon_width := 0


static func apply(tree: SceneTree, new_factor: float) -> void:
	factor = new_factor
	var theme := ThemeDB.get_project_theme()
	if _base.is_empty():
		_base[&""] = theme.default_font_size
		for type in theme.get_font_size_type_list():
			_base[type] = theme.get_font_size(&"font_size", type)
	for type: StringName in _base:
		var size := roundi(_base[type] * factor)
		if factor > 1.0 and type in GROW_LESS:
			size = maxi(_base[type], roundi(GROW_LESS[type] * factor))
		if type == &"":
			theme.default_font_size = size
		else:
			theme.set_font_size(&"font_size", type, size)
	if _icon_width == 0:
		_icon_width = theme.get_constant(&"icon_max_width", &"Button")
	theme.set_constant(&"icon_max_width", &"Button", roundi(_icon_width * factor))
	tree.call_group(GROUP, &"fit_text")


## Keeps a label as wide as its text, until that is wider than the room it has. Then it wraps.
static func wrap(label: Label, room: float) -> void:
	var width := label.get_theme_font(&"font").get_multiline_string_size(label.text, HORIZONTAL_ALIGNMENT_LEFT, -1,
			label.get_theme_font_size(&"font_size")).x
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if width > room else TextServer.AUTOWRAP_OFF
	label.custom_minimum_size.x = room if width > room else 0.0


## How wide a button must be for this text in one line, and in each line it already has.
static func button_width(button: Button, text: String) -> float:
	var beside := 0 if button.icon == null else button.get_theme_constant(&"icon_max_width") + button.get_theme_constant(&"h_separation")
	return beside + (button.get_theme_font(&"font").get_multiline_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1,
			button.get_theme_font_size(&"font_size")).x + button.get_theme_stylebox(&"normal").get_minimum_size().x)


## The same as `wrap` for a button that has its text already.
static func wrap_button(button: Button, room: float, least := 0.0) -> void:
	var width := ceilf(button_width(button, button.atr(button.text)))
	button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if width > room else TextServer.AUTOWRAP_OFF
	button.custom_minimum_size.x = clampf(width, least, room)
