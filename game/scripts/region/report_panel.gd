class_name ReportPanel
extends PanelContainer
## Tells the player what a fall did, or how the run ended.

signal play_again_pressed

## On screens lower than this, a report starts as one line, to leave the map in view.
const LOW_SCREEN := 480.0

var _run_over := false

@onready var _title: Label = %ReportTitle
@onready var _text: Label = %ReportText
@onready var _scroll: ScrollContainer = %ReportScroll
@onready var _button: Button = %ReportButton


func _ready() -> void:
	_button.pressed.connect(press_button)


func show_report(title: String, text: String, run_over: bool) -> void:
	_run_over = run_over
	_title.text = title
	_text.text = text
	var low := get_window().get_visible_rect().size.y < LOW_SCREEN
	_scroll.custom_minimum_size.y = 72.0 if low else 130.0
	open(run_over or not low)
	show()


## Shows the whole report, or only its title.
func open(whole: bool) -> void:
	_scroll.visible = whole
	_button.text = tr("screen.report.play_again" if _run_over
			else "screen.report.close" if whole else "screen.report.details")


## Plays again after a run, and otherwise closes the report or shows all of it.
func press_button() -> void:
	if _run_over:
		play_again_pressed.emit()
	elif _scroll.visible:
		hide()
	else:
		open(true)


## Moves the text by a share of what is in view, down when `pages` is above 0.
func scroll(pages: float) -> void:
	_scroll.scroll_vertical += int(_scroll.size.y * pages)
