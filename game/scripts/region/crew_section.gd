class_name CrewSection
extends VBoxContainer
## The settings for what crews do by themselves. RegionScreen tells them to the simulation,
## which keeps them with the run.

const SECTION := "crews"
const ALONE := "shelter_alone"

@onready var _alone: CheckButton = %ShelterAlone


static func shelter_alone() -> bool:
	return Settings.read(SECTION, ALONE, true)


func _ready() -> void:
	_alone.button_pressed = shelter_alone()
	_describe()
	_alone.toggled.connect(func(on: bool) -> void:
		Settings.write(SECTION, ALONE, on)
		_describe())


## Says on or off in words too, as the switches for accessibility do.
func _describe() -> void:
	_alone.text = "screen.setting.shelter_alone" + (".on" if _alone.button_pressed else ".off")
