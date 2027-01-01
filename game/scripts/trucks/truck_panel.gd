class_name TruckPanel
extends PlacingPanel
## Says what a new truck gives or how a truck is, with the buttons to buy, drive or repair it.

signal buy_pressed
signal drive_pressed
signal repair_pressed

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0
## Beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0

@onready var _buy: Button = %BuyTruck
@onready var _drive: Button = %DriveTruck
@onready var _repair: Button = %RepairChosenTruck


func _ready() -> void:
	super()
	_buy.pressed.connect(buy_pressed.emit)
	_drive.pressed.connect(drive_pressed.emit)
	_repair.pressed.connect(repair_pressed.emit)


func show_offer(words: String, metal: int, allowed: bool) -> void:
	_show_only([_buy])
	_say(words, WIDE if _is_low() else WIDTH)
	_buy.text = tr("trucks.buy").format({"metal": metal})
	_buy.disabled = not allowed
	_appear()


## Only for a truck that nobody drives.
func show_truck(truck: Dictionary, words: String) -> void:
	var parts: Array[Button] = []
	if truck.health > 0:
		parts.append(_drive)
	if truck.health < truck.max_health:
		parts.append(_repair)
	_show_only(parts)
	_say(words, WIDE if _is_low() else NARROW if parts.size() > 1 else WIDTH)
	_appear()


func _show_only(parts: Array[Button]) -> void:
	for button: Button in [_buy, _drive, _repair]:
		button.visible = button in parts


func _is_low() -> bool:
	return get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
