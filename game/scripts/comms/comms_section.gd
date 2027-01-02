class_name CommsSection
extends VBoxContainer
## How much Tally and the crews say during a run. CommsDirector asks for it each time.

const SECTION := "comms"
const CHATTER := "chatter"
const FULL := "full"
const REDUCED := "reduced"
const MINIMAL := "minimal"
const CHOICES: Array[String] = [FULL, REDUCED, MINIMAL]

@onready var _buttons: Dictionary[String, Button] = {FULL: %Full, REDUCED: %Reduced, MINIMAL: %Minimal}
@onready var _answer: Label = %Answer


static func chatter() -> String:
	var chosen: String = Settings.read(SECTION, CHATTER, FULL)
	return chosen if chosen in CHOICES else FULL


func _ready() -> void:
	var group := ButtonGroup.new()
	for choice in CHOICES:
		var button := _buttons[choice]
		button.button_group = group
		button.button_pressed = choice == chatter()
		button.toggled.connect(func(on: bool) -> void:
			if on:
				Settings.write(SECTION, CHATTER, choice)
				_describe())
	_describe()


func _describe() -> void:
	_answer.text = "menu.chatter.%s.about" % chatter()
