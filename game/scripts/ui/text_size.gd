class_name TextSize
## Sets the size of all text at once. The sizes themselves are in scenes/ui/theme.tres.

## Things that size their own text join this group and have a `fit_text` method.
const GROUP := &"fits_text"

## 1 is the normal size. Change it with `apply`. No setting changes it yet.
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
