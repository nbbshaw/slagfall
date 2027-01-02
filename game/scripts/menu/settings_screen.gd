class_name SettingsScreen
extends OverlayScreen
## Every setting, one section below another. A run beneath it can go on afterwards.
## Main opens it when a screen sends `settings_wanted`.

## Each section's heading and scene, in order. A section shows, saves and applies its own values.
## Its script has a static `apply_saved(tree)`, which main.gd calls when the game starts.
const SECTIONS: Dictionary[String, String] = {
	"menu.settings.sound": "res://scenes/menu/sound_section.tscn",
	"screen.setting.crews": "res://scenes/region/crew_section.tscn",
	"menu.settings.jokes": "res://scenes/menu/joke_section.tscn",
	"accessibility.setting.title": "res://scenes/accessibility/accessibility_section.tscn",
}
const COMMS := "res://scenes/comms/comms_section.tscn"
const HINTS := "res://scenes/hints/hint_section.tscn"
const KEYS := "res://scenes/keys/key_panel.tscn"

## A test replaces it.
static var has_keyboard: Callable = DisplayServer.has_hardware_keyboard


func _ready() -> void:
	super()
	var sections: Dictionary[String, String] = {}
	for heading in SECTIONS:
		sections[heading] = SECTIONS[heading]
		# Both are about what Tally says.
		if heading == "menu.settings.jokes" and CommsDirector.enabled:
			sections["menu.settings.chatter"] = COMMS
	if Hints.enabled:
		sections["hints.setting.title"] = HINTS
	# The keys come last, because their list is long. A phone has no use for it.
	if has_keyboard.call():
		sections["keys.title"] = KEYS
	for heading: String in sections:
		_add_heading(heading)
		_content.add_child((load(sections[heading]) as PackedScene).instantiate())
