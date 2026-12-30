class_name SettingsScreen
extends OverlayScreen
## Every setting, one section below another. A run beneath it can go on afterwards.
## Main opens it when a screen sends `settings_wanted`.

## Each section's heading and scene, in order. A section shows, saves and applies its own values.
## Its script has a static `apply_saved(tree)`, which main.gd calls when the game starts.
const SECTIONS: Dictionary[String, String] = {
	"menu.settings.sound": "res://scenes/menu/sound_section.tscn",
	"accessibility.setting.title": "res://scenes/accessibility/accessibility_section.tscn",
	"keys.title": "res://scenes/keys/key_panel.tscn",
}


func _ready() -> void:
	super()
	for heading in SECTIONS:
		_add_heading(heading)
		_content.add_child((load(SECTIONS[heading]) as PackedScene).instantiate())
