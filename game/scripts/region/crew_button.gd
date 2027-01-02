class_name CrewButton
extends Button
## A crew in the bar: who it is and what it does, over a bar for its health.

## Of the bar for health, in layout units. It grows with the text.
const THICK := 4.0
const EDGE := 7.0
## Of the corners around a crew that waits for work.
const IDLE_EDGE := 4.0
const IDLE_LONG := 11.0
const IDLE_THICK := 3.0

## Everything it says. The first line is as large as all that must be read in a hurry. The second
## only repeats what the map and the list of its targets tell, and is smaller.
var words := ""

var _mark := TextureRect.new()
var _second := Label.new()
var _job := TextureRect.new()
var _first := Label.new()
var _health := Control.new()
var _share := 1.0
## Shows that the crew waits for work. Its shape says so too, and the words where they have room.
var _idle := Control.new()


func _init() -> void:
	theme_type_variation = &"CrewButton"
	toggle_mode = true
	focus_mode = Control.FOCUS_ACCESSIBILITY
	_mark.name = "Charge"
	_mark.texture = ChargeMark.picture()
	_mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	_job.name = "Job"
	_job.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_job.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT
	_health.name = "Health"
	_first.name = "First"
	_first.theme_type_variation = &"CrewLabel"
	_second.name = "Second"
	_second.theme_type_variation = &"SmallLabel"
	_idle.name = "Idle"
	_idle.hide()
	_idle.set_anchors_preset(Control.PRESET_FULL_RECT)
	_idle.draw.connect(_draw_idle)
	for part: Control in [_first, _second, _mark, _job, _health, _idle]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(part)
	for label: Label in [_first, _second]:
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		label.clip_text = true
	_mark.set_anchors_preset(Control.PRESET_TOP_RIGHT)
	_health.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	_health.offset_left = EDGE
	_health.offset_right = -EDGE
	_health.offset_bottom = -4.0
	_health.draw.connect(_draw_health)


func show_crew(crew: Dictionary, says: String, all_words: String, carries_charge: bool, is_idle := false) -> void:
	_idle.visible = is_idle
	words = says
	accessibility_name = all_words
	var lines := says.split("\n")
	_first.text = lines[0]
	_second.text = lines[1] if lines.size() > 1 else ""
	var heights: Array[float] = [_line_height(_first), _line_height(_second) if lines.size() > 1 else 0.0]
	custom_minimum_size.y = maxf(heights[0] + heights[1] + 12.0 + _thick(), 48.0)
	_first.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_second.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	# Both together are in the middle of what the bar for health leaves.
	_first.offset_bottom = -heights[1] - _thick() - 2.0
	_second.offset_top = heights[0]
	_second.offset_bottom = -_thick() - 2.0
	_health.offset_top = -_thick() - 4.0
	_show_job(crew, -heights[1] - _thick() - 2.0)
	_mark.visible = carries_charge
	var mark_size := ChargeMark.SIZE * minf(TextSize.factor, 1.4)
	# Clear of the corners that mark an idle crew.
	var edge := IDLE_EDGE + IDLE_THICK + 1.0
	_mark.offset_right = -edge
	_mark.offset_left = -edge - mark_size.x
	_mark.offset_top = edge
	_mark.offset_bottom = edge + mark_size.y
	# One line in large text is as wide as the button, so it makes way for the mark.
	_first.offset_right = -mark_size.x if carries_charge and lines.size() == 1 else 0.0
	var share: float = float(crew.health) / crew.max_health
	if share != _share:
		_share = share
		_health.queue_redraw()


## Stands before the number, and the words make way for it. `below` is where the first line ends.
func _show_job(crew: Dictionary, below: float) -> void:
	var room := JobMark.room(crew)
	_job.visible = room > 0.0
	_first.offset_left = room
	if room > 0.0:
		_job.texture = JobMark.picture(JobMark.of(crew))
		var wide := room - 3.0
		# The first line is in the middle of what this leaves.
		var from := -(room + _line_width(_first, _first.text)) / 2.0
		_job.set_anchors_preset(Control.PRESET_CENTER)
		_job.offset_left = from
		_job.offset_right = from + wide
		_job.offset_top = (below - wide) / 2.0
		_job.offset_bottom = (below + wide) / 2.0


## How wide it must be for these words.
func width_for(says: String) -> float:
	var lines := says.split("\n")
	var width := _line_width(_first, lines[0])
	if lines.size() > 1:
		width = maxf(width, _line_width(_second, lines[1]))
	return width + get_theme_stylebox(&"normal").get_minimum_size().x


func _line_width(label: Label, line: String) -> float:
	return label.get_theme_font(&"font").get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, label.get_theme_font_size(&"font_size")).x


func _line_height(label: Label) -> float:
	return ceilf(label.get_theme_font(&"font").get_height(label.get_theme_font_size(&"font_size")))


func _thick() -> float:
	return ceilf(THICK * TextSize.factor)


## Marks the corners, as around something to look at.
func _draw_idle() -> void:
	var room := Rect2(Vector2.ZERO, _idle.size).grow(-IDLE_EDGE)
	# The health bar fills the bottom.
	for corner: Vector2 in [Vector2.ZERO, Vector2.RIGHT]:
		var at := room.position + room.size * corner
		var inwards := Vector2.ONE - corner * 2.0
		# Unlike lines, filled shapes are drawn together with the health bar.
		for arm: Vector2 in [Vector2(IDLE_LONG, IDLE_THICK), Vector2(IDLE_THICK, IDLE_LONG)]:
			_idle.draw_rect(Rect2(at, arm * inwards).abs(), Palette.LAMP)


func _draw_health() -> void:
	_health.draw_rect(Rect2(Vector2.ZERO, _health.size), Palette.HULL_DARK)
	_health.draw_rect(Rect2(Vector2.ZERO, _health.size * Vector2(_share, 1.0)), Palette.HULL_LIGHT)
