class_name LastingPage
extends OverlayScreen
## The page about Tally's lasting upgrades, on top of the menu or of a run that is over. While a
## pick waits it says what ended that run and lets the player pick one. Otherwise it shows the
## danger of the next run and the upgrades the player has.

## The player wants the next run. Only if `starts_run` is on.
signal start_pressed

## Labels and cards need a few frames to get their heights. Until then the focus must not scroll.
const SETTLE_FRAMES := 8
const PAGE := "res://scenes/lasting/lasting_page.tscn"

## Whether it has a button for the next run. Set it before the page is added.
var starts_run := false

## When what is on the page now came into view.
var _shown_at := 0
var _frames_left := 0
## What Tally says about the pick that was just made.
var _answer := ""
var _rules := TallyProgress.rules()


static func open_on(screen: Node, can_start: bool) -> LastingPage:
	var page: LastingPage = (load(PAGE) as PackedScene).instantiate()
	page.starts_run = can_start
	screen.add_child(page)
	return page


func _ready() -> void:
	super()
	_back.pressed.disconnect(closed.emit)
	_back.pressed.connect(func() -> void:
		if not _is_too_soon():
			closed.emit())
	_show()


## Whether a press may still belong to the button that was in this place before.
func _is_too_soon() -> bool:
	return Time.get_ticks_msec() - _shown_at < TallyProgress.TOO_SOON


func _process(_delta: float) -> void:
	if _frames_left == 0:
		return
	_frames_left -= 1
	_scroll.scroll_vertical = 0
	if _frames_left == 0:
		_scroll.follow_focus = true
		_keep_focus_in_view()


## The page opens at its top, so a button further down may not have the focus there. Then the first
## one that shows gets it.
func _keep_focus_in_view() -> void:
	var seen := _scroll.get_global_rect()
	var focused := get_viewport().gui_get_focus_owner()
	if focused == null or not _content.is_ancestor_of(focused) or seen.intersects(focused.get_global_rect()):
		return
	for button: Button in _content.find_children("*", "Button", true, false):
		if not button.disabled and seen.intersects(button.get_global_rect()):
			button.grab_focus()
			return
	_back.grab_focus()


func _show() -> void:
	_shown_at = Time.get_ticks_msec()
	_scroll.follow_focus = false
	_frames_left = SETTLE_FRAMES
	for part in _content.get_children():
		_content.remove_child(part)
		part.queue_free()
	if TallyProgress.has_pick():
		_show_pick(TallyProgress.view())
	else:
		_show_next_run(TallyProgress.view())


func _show_pick(view: Dictionary) -> void:
	_back.text = "lasting.later"
	var offer: Dictionary = view.offer
	# What ended the run comes before everything else.
	(%Title as Label).text = LastingWords.cause(offer.cause)
	if not _answer.is_empty():
		_add_label(_answer).name = "Answer"
	# In large text the cards need the room more.
	if TextSize.factor < 1.5:
		_add_label(LastingWords.ask(offer.cause, view.most_danger)).name = "Ask"
	_add_label("lasting.pick" if offer.choices.size() > 1 else "lasting.pick.last").name = "Pick"
	for choice: Dictionary in offer.choices:
		var card := UpgradeCard.new(choice.upgrade, LastingWords.about(choice.upgrade, choice.version, _rules), choice.fits)
		card.pressed.connect(_pick.bind(choice.upgrade))
		_content.add_child(card)
	if view.picks_waiting > 1:
		_add_label(LastingWords.count("waiting", view.picks_waiting - 1)).name = "Waiting"
	_content.get_node("Card_" + offer.choices[0].upgrade).grab_focus.call_deferred()


func _pick(upgrade: String) -> void:
	if _is_too_soon():
		return
	var problem := TallyProgress.pick(upgrade)
	if not problem.is_empty():
		push_warning("The pick was not made: " + problem)
		_answer = "lasting.file.not_saved"
	else:
		_answer = LastingWords.picked(upgrade, TallyProgress.view().most_danger)
	_show()


func _show_next_run(view: Dictionary) -> void:
	_back.text = "menu.back"
	(%Title as Label).text = "lasting.next" if starts_run else "lasting.title"
	if not _answer.is_empty():
		_add_label(_answer).name = "Answer"
	var first: Control = _back
	if view.get("most_danger", 0) > 0:
		var steps := DangerSteps.new(view)
		_content.add_child(steps)
	if starts_run:
		var start := _add_button("Start", "lasting.start")
		start.pressed.connect(func() -> void:
			if not _is_too_soon():
				start_pressed.emit())
		first = start
	first.grab_focus.call_deferred()
	_show_owned(view)


func _show_owned(view: Dictionary) -> void:
	if starts_run:
		_add_heading("lasting.title")
	var upgrades: Dictionary = view.get("upgrades", {})
	if upgrades.is_empty():
		_add_label("lasting.none")
	for upgrade: String in upgrades:
		var plate := PanelContainer.new()
		plate.name = "Owned_" + upgrade
		plate.mouse_filter = Control.MOUSE_FILTER_PASS
		_content.add_child(plate)
		var rows := VBoxContainer.new()
		plate.add_child(rows)
		_add_heading(LastingWords.title(upgrade))
		_add_label("\n".join([LastingWords.about(upgrade, upgrades[upgrade], _rules), _next(upgrade, view)]).strip_edges())
		for label in _content.get_children().slice(-2):
			label.reparent(rows)
	_add_label(LastingWords.say("how").format({"lost": int(_rules.losses_count_from_fall),
			"ended": int(_rules.giving_up_counts_from_fall)})).name = "How"


## What an upgrade brings into the next run, if the last one decides it.
func _next(upgrade: String, view: Dictionary) -> String:
	if upgrade == "familiar_face" and view.familiar_face != null:
		return LastingWords.say("next.familiar_face").format({"name": PeopleText.full_name(view.familiar_face)})
	return LastingWords.with_trainings("next.handover_notes", view.to_pass_on) if upgrade == "handover_notes" else ""
