class_name QuestionCard
extends PanelContainer
## Asks what the simulation wants to know during calm, and says how it ended.
##
## Follows the snapshot, so that it is also right after Continue. Only how a question ended
## comes from events.

signal answered(question: String, answer: String)
## The card came, or changed what it is about.
signal changed

enum About { NOTHING, QUESTION, AUDIT, RESULT }

const EVENTS: Array[String] = ["question_asked", "question_answered", "question_lapsed", "audit_passed", "audit_failed"]
const NEITHER := "neither"
const STAKE := "stake"
## Where it is kept that this player has played a run to its end.
const SECTION := "questions"
const PLAYED := "played_before"
## On a screen with room for it, two answers stand side by side.
const WIDE := 500.0

## A first run is full of first lessons, so it gets no questions. Unanswered ones change nothing.
var _offered := false
var _about := About.NOTHING
var _question := {}
var _result := {}
## What the card says now, to leave it alone while that stays the same.
var _shown := {}

## Where the story reader puts what is said about a question.
@onready var story: Label = %StoryOnCard
@onready var _title: Label = %QuestionTitle
@onready var _fold: Button = %QuestionFold
@onready var _body: Control = %QuestionBody
@onready var _text: Label = %QuestionText
@onready var _lines: Control = $Lines
@onready var _answers: Array[Button] = [%Answer1, %Answer2, %AnswerNeither]


func _ready() -> void:
	_fold.pressed.connect(press_fold)
	for button in _answers:
		button.pressed.connect(_answer.bind(button))
	get_window().size_changed.connect(_fit_width)
	_fit_width()


static func note_run_end() -> void:
	if not Settings.read(SECTION, PLAYED, false):
		Settings.write(SECTION, PLAYED, true)


func start_run() -> void:
	_offered = Settings.read(SECTION, PLAYED, false)
	_about = About.NOTHING
	_result = {}
	_shown = {}
	hide()


## Takes in an event about questions. Returns false when the player should not hear of it.
func show_event(event: Dictionary, crew_name: String) -> bool:
	if not _offered:
		return false
	match event.type:
		"question_answered", "question_lapsed":
			var answer: String = event.get("answer", NEITHER)
			if answer == NEITHER:
				var kind := "none" if event.question == "house_vote" else "no_bet"
				_result = {"title": "questions.result." + kind, "text": "questions.result.%s_text" % kind}
			elif answer != STAKE:
				_result = {"title": "questions.result.chosen", "text": "questions.result.chosen_text", "rule": answer}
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
	var prices := {"metal": snapshot.shield_metal_cost, "rare": snapshot.shield_rare_metal_cost,
			"treatment": snapshot.treatment_cost}
	if questions.open != null:
		_result = {}
		_question = questions.open
		_show_question(prices, snapshot.crews)
	elif not _result.is_empty():
		var words := prices.merged({"crew": _result.get("crew", "")})
		if "rule" in _result:
			words.rule = tr("questions.rule." + _result.rule)
		_show(About.RESULT, {"title": tr(_result.title).format(words), "text": tr(_result.text).format(words)})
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
	_answers[0].grab_focus()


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


func _show_question(prices: Dictionary, crews: Array) -> void:
	if _question.question == "audit":
		var words := {"metal": _question.stake_metal, "first": _question.first_fall, "last": _question.last_fall}
		_show(About.QUESTION, {"title": tr("questions.audit.title"), "text": tr("questions.audit.text").format(words),
				"answers": [[STAKE, tr("questions.audit.stake").format(words)]]})
		return
	var answers := []
	for rule: Dictionary in _question.rules:
		var crew: Array = crews.filter(func(other: Dictionary) -> bool: return other.id == rule.crew)
		answers.append([rule.answer, tr("questions.vote.rule").format({"rule": tr("questions.rule." + rule.answer),
				"crew": crew[0].name if not crew.is_empty() else "", "metal": rule.shield_metal_cost,
				"rare": rule.shield_rare_metal_cost, "treatment": rule.treatment_cost})])
	_show(About.QUESTION, {"title": tr("questions.vote.title"), "text": tr("questions.vote.text").format(prices), "answers": answers})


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
	var answers: Array = words.get("answers", [])
	for index in 2:
		_answers[index].visible = index < answers.size()
		if index < answers.size():
			_answers[index].set_meta("answer", answers[index][0])
			_answers[index].text = answers[index][1]
	_answers[2].visible = not answers.is_empty()
	_answers[2].set_meta("answer", NEITHER)
	if is_new:
		_let_keys_in(false)
		# On a low screen, and while a bet runs, the map matters more than the words.
		_open(about != About.AUDIT and get_window().get_visible_rect().size.y >= ReportPanel.LOW_SCREEN)
		changed.emit()


## Arrows and Enter work on the card only after its key was pressed, so that a click never
## takes Space away from pause.
func _let_keys_in(on: bool) -> void:
	for button: Button in [_fold] + _answers:
		button.focus_mode = FOCUS_ALL if on else FOCUS_ACCESSIBILITY


func _open(whole: bool) -> void:
	_body.visible = whole
	_fold.text = "questions.close" if whole else "questions.open"


func _answer(button: Button) -> void:
	answered.emit(_question.question, button.get_meta("answer"))


func _fit_width() -> void:
	var wide := get_window().get_visible_rect().size.x >= ReportPanel.WIDE_SCREEN and TextSize.factor <= 1.0
	_lines.custom_minimum_size.x = WIDE if wide else ReportPanel.WIDTH
