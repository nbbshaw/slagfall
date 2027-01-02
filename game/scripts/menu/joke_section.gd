class_name JokeSection
extends VBoxContainer
## How many of Tally's reports may joke. StoryLines asks for it each time Tally speaks.

const SECTION := "story"
const JOKES := "joke_percent"
const NORMAL := 75
const STEP := 5

@onready var _share: Label = %Share
@onready var _slider: HSlider = %Jokes
@onready var _answer: Label = %Answer


static func percent() -> int:
	return clampi(Settings.read(SECTION, JOKES, NORMAL), 0, 100)


func _ready() -> void:
	_slider.step = STEP
	_slider.value = percent()
	_describe()
	_slider.value_changed.connect(func(value: float) -> void:
		Settings.write(SECTION, JOKES, int(value))
		_describe())


func _describe() -> void:
	_share.text = tr("menu.jokes.share").format({"percent": int(_slider.value)})
	_slider.accessibility_name = _share.text
	match int(_slider.value):
		0:
			_answer.text = "menu.jokes.none"
		100:
			_answer.text = "menu.jokes.all"
		_:
			_answer.text = "menu.jokes.about"
