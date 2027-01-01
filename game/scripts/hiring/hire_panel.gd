class_name HirePanel
extends PlacingPanel
## Says what one more crew costs and eats, with the buttons to hire it and to buy food.

signal hire_pressed
signal ration_pressed
signal keep_fed_toggled(on: bool)

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

@onready var _hire: Button = %HireCrew
@onready var _ration: Button = %BuyRation
@onready var _keep_fed: Button = %KeepFed


func _ready() -> void:
	super()
	_hire.pressed.connect(hire_pressed.emit)
	_ration.pressed.connect(ration_pressed.emit)
	_keep_fed.toggled.connect(keep_fed_toggled.emit)


func show_hiring(snapshot: Dictionary) -> void:
	var hiring: Dictionary = snapshot.hiring
	var eats: bool = hiring.rations_per_crew > 0
	_say(HiringWords.about(hiring), WIDE if get_viewport_rect().size.y < StatusPanel.LOW_SCREEN else WIDTH)
	_hire.text = tr("hiring.hire" if hiring.rare_metal_cost > 0 else "hiring.hire.metal_only").format(
			{"metal": hiring.metal_cost, "rare": hiring.rare_metal_cost})
	_hire.disabled = hiring.metal_cost > snapshot.metal or hiring.rare_metal_cost > snapshot.rare_metal
	_ration.visible = eats
	_ration.text = tr("hiring.ration").format({"metal": hiring.ration_metal_cost})
	_ration.disabled = hiring.ration_metal_cost > snapshot.metal
	_keep_fed.visible = eats
	_keep_fed.set_pressed_no_signal(hiring.keeps_fed)
	_keep_fed.text = tr("hiring.keep_fed").format({"state": tr("hiring.keep_fed.on" if hiring.keeps_fed else "hiring.keep_fed.off")})
	_appear()
