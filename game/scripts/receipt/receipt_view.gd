class_name ReceiptView
extends VBoxContainer
## Tally's receipt as a ledger: a heading, lines with their values at the right, and a verdict.
## It scrolls with the words of the report that it stands in.

## A value wider than this share of a line goes below its words.
const MOST_VALUE := 0.4
const INK := Palette.LAMP
const DASH := 4.0

@onready var _lines: VBoxContainer = %ReceiptLines
@onready var _verdict: Label = %ReceiptVerdict


func _ready() -> void:
	_lines.resized.connect(_fit_values)
	# The dashes stand between parts that move as words wrap.
	sort_children.connect(queue_redraw)


## Shows what `AuditReceipt.make` gives. Hides itself for nothing, or for a player who wants no jokes.
func show_receipt(receipt: Dictionary) -> void:
	visible = not receipt.is_empty() and JokeSection.percent() > 0
	for line in _lines.get_children():
		_lines.remove_child(line)
		line.queue_free()
	if not visible:
		return
	for line: Dictionary in receipt.lines:
		_lines.add_child(_new_line(line))
	_verdict.text = receipt.verdict
	_fit_values()


func _new_line(line: Dictionary) -> BoxContainer:
	var row := BoxContainer.new()
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	# Until its width is known. Then nothing can push the report wider.
	row.vertical = true
	row.add_theme_constant_override(&"separation", 0)
	for words: String in [line.text, line.value]:
		var label := Label.new()
		label.text = words
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		row.add_child(label)
	var what := row.get_child(0) as Label
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var value := row.get_child(1) as Label
	value.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	value.size_flags_vertical = Control.SIZE_SHRINK_END
	value.add_theme_color_override(&"font_color", INK)
	row.draw.connect(func() -> void:
		row.draw_dashed_line(Vector2(0, row.size.y), row.size, Color(INK, 0.35), 1.0, DASH / 2))
	return row


func _fit_values() -> void:
	for row: BoxContainer in _lines.get_children():
		var value := row.get_child(1) as Label
		var width := value.get_theme_font(&"font").get_string_size(value.atr(value.text), HORIZONTAL_ALIGNMENT_LEFT, -1,
				value.get_theme_font_size(&"font_size")).x
		var beside := width <= _lines.size.x * MOST_VALUE
		row.vertical = not beside
		row.add_theme_constant_override(&"separation", 12 if beside else 0)
		value.autowrap_mode = TextServer.AUTOWRAP_OFF if beside else TextServer.AUTOWRAP_WORD_SMART


func _draw() -> void:
	for part: Control in [_lines.get_parent(), _verdict]:
		var y := part.position.y - get_theme_constant(&"separation") / 2.0
		draw_dashed_line(Vector2(0, y), Vector2(size.x, y), INK, 2.0, DASH)
