class_name TextSize
## Sets the size of all text at once. The sizes themselves are in scenes/ui/theme.tres.

## Things that size their own text join this group and have a `fit_text` method.
const GROUP := &"fits_text"

## 1 is the normal size. Change it with `apply`. The accessibility settings do.
static var factor := 1.0

static var _base := {}


static func apply(tree: SceneTree, new_factor: float) -> void:
	factor = new_factor
	var theme := ThemeDB.get_project_theme()
	if _base.is_empty():
		_base[&""] = theme.default_font_size
		for type in theme.get_font_size_type_list():
			_base[type] = theme.get_font_size(&"font_size", type)
	for type: StringName in _base:
		var size := roundi(_base[type] * factor)
		if type == &"":
			theme.default_font_size = size
		else:
			theme.set_font_size(&"font_size", type, size)
	tree.call_group(GROUP, &"fit_text")


## Keeps a label as wide as its text, until that is wider than the room it has. Then it wraps.
static func wrap(label: Label, room: float) -> void:
	var width := label.get_theme_font(&"font").get_multiline_string_size(label.text, HORIZONTAL_ALIGNMENT_LEFT, -1,
			label.get_theme_font_size(&"font_size")).x
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART if width > room else TextServer.AUTOWRAP_OFF
	label.custom_minimum_size.x = room if width > room else 0.0
