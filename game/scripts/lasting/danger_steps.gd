class_name DangerSteps
extends VBoxContainer
## Lets the player choose how dangerous the next run is, and says what each step adds before it
## is chosen for good. The game may suggest a step, and never sets one.

var _view: Dictionary
var _chosen := Label.new()
var _adds := Label.new()
var _less := Button.new()
var _more := Button.new()


func _init(view: Dictionary) -> void:
	name = "Danger"
	_view = view


func _ready() -> void:
	var row := HBoxContainer.new()
	add_child(row)
	_chosen.name = "Chosen"
	_chosen.theme_type_variation = &"TitleLabel"
	_chosen.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_chosen.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_chosen.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_set_up(_less, "Less", -1)
	_set_up(_more, "More", 1)
	for part: Control in [_less, _chosen, _more]:
		row.add_child(part)
	_add(_adds, "Adds")
	if _view.suggested_danger != null:
		var suggested := Label.new()
		suggested.text = LastingWords.say("danger.suggested").format({"danger": _view.suggested_danger})
		_add(suggested, "Suggested")
	var about := Label.new()
	about.text = "lasting.danger.about"
	about.theme_type_variation = &"SmallLabel"
	_add(about, "About")
	_show()


func _set_up(button: Button, called: String, step: int) -> void:
	button.name = called
	button.text = "lasting.danger." + called.to_lower()
	button.accessibility_name = "lasting.danger.%s.about" % called.to_lower()
	button.custom_minimum_size = Vector2(64, 48)
	button.pressed.connect(func() -> void:
		TallyProgress.choose_danger(TallyProgress.danger() + step)
		_show())


func _add(label: Label, called: String) -> void:
	label.name = called
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	add_child(label)


func _show() -> void:
	var danger := TallyProgress.danger()
	_chosen.text = LastingWords.say("danger").format({"danger": danger})
	_adds.text = LastingWords.say("danger.none") if danger == 0 else LastingWords.danger_adds(_view.danger_steps[danger - 1])
	# Whoever steps by keys goes on with the other button, and does not lose the focus.
	var had_focus := _less.has_focus() or _more.has_focus()
	_less.disabled = danger == 0
	_more.disabled = danger >= _view.most_danger
	if had_focus and (_less if _less.has_focus() else _more).disabled:
		(_more if _less.disabled else _less).grab_focus()
