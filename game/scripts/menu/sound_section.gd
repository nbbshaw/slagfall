class_name SoundSection
extends VBoxContainer
## How loud the game is: one slider for everything, and one for each kind of sound.

const SECTION := "sound"
## The text for each audio bus. "Master" carries all the others.
const BUSES: Dictionary[String, String] = {
	"Master": "menu.sound.all",
	"Music": "menu.sound.music",
	"Effects": "menu.sound.effects",
	"Places": "menu.sound.places",
}
const STEP := 5


func _ready() -> void:
	for bus in BUSES:
		_add_slider(bus)


## Sets every volume to what the player last chose.
static func apply_saved(_tree: SceneTree) -> void:
	for bus in BUSES:
		_apply(bus, _saved(bus))


func _add_slider(bus: String) -> void:
	var label := Label.new()
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	add_child(label)
	var slider := HSlider.new()
	slider.name = bus
	slider.custom_minimum_size.y = 48
	slider.step = STEP
	slider.value = _saved(bus)
	# The wheel scrolls the settings instead.
	slider.scrollable = false
	add_child(slider)
	_describe(label, slider, bus)
	slider.value_changed.connect(func(value: float) -> void:
		_apply(bus, int(value))
		Settings.write(SECTION, bus, int(value))
		_describe(label, slider, bus))


func _describe(label: Label, slider: HSlider, bus: String) -> void:
	label.text = tr(BUSES[bus]).format({"percent": int(slider.value)})
	slider.accessibility_name = label.text


static func _saved(bus: String) -> int:
	return clampi(Settings.read(SECTION, bus, 100), 0, 100)


static func _apply(bus: String, percent: int) -> void:
	# The game's sounds add their own buses, but maybe not yet.
	GameSound._add_bus(bus, null)
	# Squared, because ears hear half the strength as much more than half as loud.
	AudioServer.set_bus_volume_linear(AudioServer.get_bus_index(bus), pow(percent / 100.0, 2.0))
