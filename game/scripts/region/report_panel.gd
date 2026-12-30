class_name ReportPanel
extends PanelContainer
## Tells the player what a fall did, or how the run ended.

signal play_again_pressed

## On screens lower than this, a report starts as one line, to leave the map in view.
const LOW_SCREEN := 480.0
## From this height up, the report grows to show a story line without scrolling.
const TALL_SCREEN := 700.0

## Where the story reader puts its line, above or below the facts. Hidden while the story is off.
@onready var story_above: Label = %StoryAbove
@onready var story_below: Label = %StoryBelow

var _run_over := false

@onready var _title: Label = %ReportTitle
@onready var _text: Label = %ReportText
@onready var _scroll: Control = %ReportScroll
@onready var button: Button = %ReportButton


func _ready() -> void:
	button.pressed.connect(_press_button)
	# Turning a phone changes how much room there is.
	get_window().size_changed.connect(_fit_height)
	for label: Label in [story_above, story_below]:
		label.visibility_changed.connect(_fit_height)


func show_report(title: String, text: String, run_over: bool) -> void:
	_run_over = run_over
	_title.text = title
	_text.text = text
	_fit_height()
	open(run_over or _screen_height() >= LOW_SCREEN)
	show()


func is_run_over() -> bool:
	return _run_over


## Shows the whole report, or only its title.
func open(whole: bool) -> void:
	_scroll.visible = whole
	button.text = tr("screen.report.play_again" if _run_over
			else "screen.report.close" if whole else "screen.report.details")


func _fit_height() -> void:
	var has_story := story_above.visible or story_below.visible
	_scroll.custom_minimum_size.y = (72.0 if _screen_height() < LOW_SCREEN
			else 210.0 if has_story and _screen_height() >= TALL_SCREEN else 130.0)


func _screen_height() -> float:
	return get_window().get_visible_rect().size.y


func _press_button() -> void:
	if _run_over:
		play_again_pressed.emit()
	elif _scroll.visible:
		hide()
	else:
		open(true)
