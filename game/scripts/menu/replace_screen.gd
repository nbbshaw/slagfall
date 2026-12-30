class_name ReplaceScreen
extends OverlayScreen
## Asks before a new run takes the place of the saved one.

signal agreed


func _ready() -> void:
	super()
	_back.text = "menu.replace.keep"
	_add_label("menu.replace.lost")
	_add_button("Replace", "menu.replace.replace").pressed.connect(agreed.emit)
