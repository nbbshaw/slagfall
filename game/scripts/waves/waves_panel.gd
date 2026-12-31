class_name WavesPanel
extends PanelContainer
## Says how much of a wave is left, and which one comes next. Hidden while there is none.

@onready var _words: Label = %WavesWords


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)


func fit_text() -> void:
	TextSize.wrap(_words, SafeArea.room(self).x - get_theme_stylebox(&"panel").get_minimum_size().x)


func show_words(text: String) -> void:
	visible = not text.is_empty()
	if _words.text != text:
		_words.text = text
		fit_text()
