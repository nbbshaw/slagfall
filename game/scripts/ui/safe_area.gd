class_name SafeArea
extends MarginContainer
## Keeps a screen's controls clear of notches and rounded corners. Every screen has one.

const GAP := 12


func _ready() -> void:
	get_window().size_changed.connect(_fit_screen)
	_fit_screen()


## How much of the screen a control has to share with others, inside its safe area.
static func room(control: Control) -> Vector2:
	var size := control.get_viewport_rect().size
	var parent := control.get_parent()
	while parent != null and parent is not SafeArea:
		parent = parent.get_parent()
	if parent != null:
		for side: String in ["margin_left", "margin_right"]:
			size.x -= parent.get_theme_constant(side)
		for side: String in ["margin_top", "margin_bottom"]:
			size.y -= parent.get_theme_constant(side)
	return size


## Makes one layout unit about 1/160 inch on phones, so that a 48 unit button is
## finger sized on every screen.
func _fit_screen() -> void:
	var window := get_window()
	var scale := DisplayServer.screen_get_scale()
	if OS.has_feature("mobile"):
		scale = DisplayServer.screen_get_dpi() / 160.0
	window.content_scale_factor = maxf(scale, 1.0)

	var safe := Rect2(Vector2.ZERO, window.size)
	if OS.has_feature("mobile"):
		safe = safe.intersection(Rect2(DisplayServer.get_display_safe_area()))
	var margins := {
		"margin_left": safe.position.x,
		"margin_top": safe.position.y,
		"margin_right": window.size.x - safe.end.x,
		"margin_bottom": window.size.y - safe.end.y,
	}
	for side: String in margins:
		add_theme_constant_override(side, GAP + ceili(margins[side] / window.content_scale_factor))
