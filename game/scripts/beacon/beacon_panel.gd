class_name BeaconPanel
extends PlacingPanel
## Says what the slag beacon would do at a place, with the button that puts it there. Another one
## shows what the upgrade for every beacon does, and its price, until it is bought.

signal place_pressed
signal magnet_pressed
signal fit_pressed

## The width of the words, so that a small phone held sideways has room for the whole row.
const NARROW := 156.0
## The same for the upgrade, which has one button beside it.
const WIDE := 236.0

@onready var _place: Button = %PlaceBeacon
@onready var _magnet: Button = %Magnet
@onready var _fit_button: Button = %FitMagnet


func _ready() -> void:
	super()
	_place.pressed.connect(place_pressed.emit)
	_magnet.pressed.connect(magnet_pressed.emit)
	_fit_button.pressed.connect(fit_pressed.emit)
	KeyBindings.add_hint(_magnet, &"upgrade")
	KeyBindings.add_hint(_fit_button, &"fit_upgrade")


## The button is greyed out where the beacon cannot go. `moves` is for one that stands already.
func show_place(words: String, allowed: bool, moves: bool) -> void:
	_place.text = tr("beacon.move_here" if moves else "beacon.place_here")
	_place.disabled = not allowed
	_place.show()
	_fit_button.hide()
	_say_place(words, NARROW)
	_appear()


## `part` is the upgrade as the snapshot has it, or nothing once there is none to buy.
func offer_magnet(part: Dictionary) -> void:
	_magnet.visible = not part.is_empty()
	if _magnet.visible:
		_magnet.text = tr("beacon.magnet_short") if TextSize.factor >= OrderBar.LARGE_TEXT else UpgradeWords.title(part.upgrade)
		TextSize.wrap_button(_magnet, SafeArea.room(self).x, 72.0)


## In place of a place for the beacon. Choosing a place on the map leads back.
func show_magnet(part: Dictionary, words: String, allowed: bool) -> void:
	_wants_map = false
	_place.hide()
	_fit_button.text = UpgradeWords.price(part)
	_fit_button.disabled = not allowed
	_fit_button.show()
	_say(UpgradeWords.title(part.upgrade) + ". " + words, WIDE if get_viewport_rect().size.y < StatusPanel.LOW_SCREEN and TextSize.factor < 1.5 else WIDTH)
	_appear()
