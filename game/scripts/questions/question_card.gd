class_name QuestionCard
extends PanelContainer
## Offers the audit, a bet, during calm, and says how it ended.
##
## Follows the snapshot, so that it is also right after Continue. Only how a question ended
## comes from events.

signal answered(question: String, answer: String)
## The card came, or changed what it is about.
signal changed

enum About { NOTHING, QUESTION, AUDIT, RESULT }

const EVENTS: Array[String] = ["question_asked", "question_answered", "question_lapsed", "audit_passed", "audit_failed"]
const AUDIT := "audit"
const NEITHER := "neither"
const STAKE := "stake"
## Where it is kept that this player has played a run to its end.
const SECTION := "questions"
const PLAYED := "played_before"

## A first run is full of first lessons, so it gets no bet. An unanswered one changes nothing.
var _offered := false
var _about := About.NOTHING
var _result := {}
## What the card says now, to leave it alone while that stays the same.
var _shown := {}

## Where the story reader puts what is said about a question.
@onready var story: Label = %StoryOnCard
@onready var _title: Label = %QuestionTitle
@onready var _fold: Button = %QuestionFold
@onready var _body: Control = %QuestionBody
@onready var _text: Label = %QuestionText
@onready var _stake: Button = %Stake
@onready var _neither: Button = %Neither


func _ready() -> void:
	_fold.pressed.connect(press_fold)
	_stake.pressed.connect(func() -> void: answered.emit(AUDIT, STAKE))
	_neither.pressed.connect(func() -> void: answered.emit(AUDIT, NEITHER))


static func note_run_end() -> void:
	if not Settings.read(SECTION, PLAYED, false):
		Settings.write(SECTION, PLAYED, true)


func start_run() -> void:
	_offered = Settings.read(SECTION, PLAYED, false)
	_about = About.NOTHING
	_result = {}
	_shown = {}
	hide()


## Takes in an event about questions. Returns false when the player should not hear of it, as
## with the house vote, which has no card.
func show_event(event: Dictionary, crew_name: String) -> bool:
	if not _offered or event.get("question", AUDIT) != AUDIT:
		return false
	match event.type:
		"question_answered":
			if event.answer == NEITHER:
				_result = {"title": "questions.result.no_bet", "text": "questions.result.no_bet_text"}
		"audit_passed":
			_result = {"title": "questions.result.passed", "text": "questions.result.passed_text"}
		"audit_failed":
			_result = {"title": "questions.result.failed", "text": "questions.result.failed_text." + event.reason, "crew": crew_name}
	return true


func show_snapshot(snapshot: Dictionary) -> void:
	var questions: Dictionary = snapshot.get("questions", {})
	if not _offered or questions.is_empty() or snapshot.outcome != null:
		_show(About.NOTHING, {})
		return
	if questions.open != null and questions.open.question == AUDIT:
		_result = {}
		var words := {"metal": questions.open.stake_metal, "first": questions.open.first_fall, "last": questions.open.last_fall}
		_show(About.QUESTION, {"title": tr("questions.audit.title"), "text": tr("questions.audit.text").format(words),
				"stake": tr("questions.audit.stake").format(words)})
	elif not _result.is_empty():
		_show(About.RESULT, {"title": tr(_result.title), "text": tr(_result.text).format({"crew": _result.get("crew", "")})})
	elif questions.audit != null and questions.audit.state == "running":
		var falls := {"first": questions.audit.first_fall, "last": questions.audit.last_fall}
		_show(About.AUDIT, {"title": tr("questions.audit.running"), "text": tr("questions.audit.conditions").format(falls)})
	else:
		_show(About.NOTHING, {})


## A result has been seen long enough once the next warning begins.
func forget_result() -> void:
	_result = {}


func has_question() -> bool:
	return visible and _about == About.QUESTION


## Opens the card and moves to its first answer, for someone who plays by keyboard.
func focus_first() -> void:
	_open(true)
	_let_keys_in(true)
	_stake.grab_focus()


## Whether a screen reader says the card as it comes.
func read_out(on: bool) -> void:
	for label: Label in [_title, _text]:
		label.accessibility_live = AccessibilityServer.LIVE_POLITE if on else AccessibilityServer.LIVE_OFF


## Closes a result for good. Folds anything else up to its title, or opens it again.
func press_fold() -> void:
	if _about == About.RESULT and _body.visible:
		_result = {}
		_show(About.NOTHING, {})
	else:
		_open(not _body.visible)


func _show(about: About, words: Dictionary) -> void:
	if about == _about and words == _shown:
		return
	var is_new: bool = about != _about or words.title != _shown.title
	_about = about
	_shown = words
	visible = about != About.NOTHING
	if not visible:
		return
	_title.text = words.title
	_text.text = words.text
	for button: Button in [_stake, _neither]:
		button.visible = about == About.QUESTION
	_stake.text = words.get("stake", "")
	if is_new:
		_let_keys_in(false)
		# On a low screen, and while a bet runs, the map matters more than the words.
		_open(about != About.AUDIT and get_window().get_visible_rect().size.y >= ReportPanel.LOW_SCREEN)
		changed.emit()


## Arrows and Enter work on the card only after its key was pressed, so that a click never
## takes Space away from pause.
func _let_keys_in(on: bool) -> void:
	for button: Button in [_fold, _stake, _neither]:
		button.focus_mode = FOCUS_ALL if on else FOCUS_ACCESSIBILITY


func _open(whole: bool) -> void:
	_body.visible = whole
	_fold.text = "questions.close" if whole else "questions.open"
