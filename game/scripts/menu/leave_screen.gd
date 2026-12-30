class_name LeaveScreen
extends OverlayScreen
## Asks before a run that could not be saved is lost. Going back carries on with the run.

signal left


func _ready() -> void:
	super()
	_back.text = "menu.leave.stay"
	_add_label("menu.leave.lost")
	_add_button("Leave", "menu.leave.leave").pressed.connect(left.emit)
