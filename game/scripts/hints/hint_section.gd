class_name HintSection
extends VBoxContainer
## The settings for hints: whether to show them, and a way to see them all again.

@onready var _show: CheckButton = %ShowHints
@onready var _again: Button = %HintsAgain


func _ready() -> void:
	_show.button_pressed = Settings.read(Hints.SECTION, Hints.SHOW, true)
	_show.toggled.connect(func(on: bool) -> void: Settings.write(Hints.SECTION, Hints.SHOW, on))
	_again.pressed.connect(_forget)


func _forget() -> void:
	Lessons.forget_all()
	_again.text = tr("hints.setting.again_done")
