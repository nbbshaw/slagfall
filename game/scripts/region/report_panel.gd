class_name ReportPanel
extends PanelContainer
## Tells the player what a fall did, or how the run ended.

signal play_again_pressed
## The player wants to see Tally's lasting upgrades before playing again.
signal upgrades_pressed
## All of the report shows now, or only its title.
signal opened

## On screens lower than this, a report starts as one line, to leave the map in view.
const LOW_SCREEN := 400.0
## The most of the screen's height that the words may take. They scroll beyond that.
const MOST_HEIGHT := 0.4
## The words keep at least this much height, whatever else is there.
const LEAST_HEIGHT := 48.0
## Words are this wide, and wider on a screen that has room for it beside the other panel.
const WIDTH := 280.0
const WIDE := 420.0
const WIDE_SCREEN := 800.0

## Where the story reader puts its line, above or below the facts. Hidden while the story is off.
@onready var story_above: Label = %StoryAbove
@onready var story_below: Label = %StoryBelow

## How much height the whole report may take. The words scroll beyond that, so that the row
## of panels it stands in does not have to.
var room := INF:
	set(value):
		if not is_equal_approx(room, value):
			room = value
			_fit_height()

var _run_over := false
## Whether a pick waits, so that the button leads to it, and whether the player has any upgrades.
var _pick_waits := false
var _has_upgrades := false

@onready var _title: Label = %ReportTitle
@onready var _text: Label = %ReportText
@onready var _scroll: ScrollContainer = %ReportScroll
@onready var _lines: Control = $Lines
@onready var _words: Control = _scroll.get_child(0)
@onready var button: Button = %ReportButton
@onready var _upgrades: Button = %ReportUpgrades


func _ready() -> void:
	button.pressed.connect(press_button)
	_upgrades.pressed.connect(upgrades_pressed.emit)
	# Turning a phone changes how much room there is.
	get_window().size_changed.connect(_fit_height)
	_words.minimum_size_changed.connect(_fit_height)


func show_report(title: String, text: String, run_over: bool) -> void:
	_run_over = run_over
	_title.text = title
	_text.text = text
	_fit_height()
	open(run_over or _screen_height() >= LOW_SCREEN)
	show()


## Whether a screen reader says each report as it opens.
func read_out(on: bool) -> void:
	for label: Label in [_title, _text]:
		label.accessibility_live = AccessibilityServer.LIVE_POLITE if on else AccessibilityServer.LIVE_OFF


func is_run_over() -> bool:
	return _run_over


## Whether its words show, and not only its title.
func is_open() -> bool:
	return _scroll.visible


## Shows the whole report, or only its title.
func open(whole: bool) -> void:
	_scroll.visible = whole
	_upgrades.visible = _run_over and _has_upgrades and not _pick_waits
	if _run_over:
		button.text = tr("lasting.report.pick") if _pick_waits else LastingWords.start_button(tr("screen.report.play_again"))
	else:
		button.text = tr("screen.report.close" if whole else "screen.report.details")
	opened.emit()


func _fit_height() -> void:
	var wide := get_window().get_visible_rect().size.x >= WIDE_SCREEN and TextSize.factor <= 1.0
	var widest := SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x
	_lines.custom_minimum_size.x = WIDE if wide else minf(WIDTH * TextSize.factor, widest)
	var most := 72.0 if _screen_height() < LOW_SCREEN else floorf(_screen_height() * MOST_HEIGHT)
	# Only a line or two of the words shows on a low screen, and those must be facts.
	var place := story_below.get_index() - 1 if _screen_height() < LOW_SCREEN else 0
	if story_above.get_index() != place:
		_words.move_child(story_above, place)
	var height := minf(_words.get_combined_minimum_size().y, most)
	var rest := _height_without_words()
	if height > room - rest:
		height = minf(height, maxf(room - rest, LEAST_HEIGHT))
	_scroll.custom_minimum_size.y = height


## Says what Tally's lasting upgrades have for the player once the run is over.
func offer_upgrades(pick_waits: bool, has_any: bool) -> void:
	_pick_waits = pick_waits
	_has_upgrades = has_any
	if _run_over:
		open(is_open())


## Everything but the words: the title, its button and the edges.
func _height_without_words() -> float:
	return get_combined_minimum_size().y - _scroll.get_combined_minimum_size().y


## Less room than this is of no use to it.
func least_room() -> float:
	return _height_without_words() + LEAST_HEIGHT


func _screen_height() -> float:
	return get_window().get_visible_rect().size.y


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
