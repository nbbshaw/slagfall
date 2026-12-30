class_name SettingsScreen
extends CanvasLayer
## Every setting, one section below another. It lies on top of the open screen, so that a run
## can go on afterwards. Main opens it when a screen sends `settings_wanted`.

signal closed

## Each section's heading and scene, in order. A section shows, saves and applies its own values.
## Its script has a static `apply_saved(tree)`, which main.gd calls when the game starts.
const SECTIONS: Dictionary[String, String] = {
	"menu.settings.sound": "res://scenes/menu/sound_section.tscn",
	"keys.title": "res://scenes/keys/key_panel.tscn",
}

@onready var _back: Button = %Back
@onready var _sections: Container = %Sections


func _ready() -> void:
	for heading in SECTIONS:
		var label := Label.new()
		label.text = heading
		label.theme_type_variation = &"TitleLabel"
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_sections.add_child(label)
		_sections.add_child((load(SECTIONS[heading]) as PackedScene).instantiate())
	_back.pressed.connect(closed.emit)
	_back.grab_focus()
	# Android's back button would close the game.
	get_tree().quit_on_go_back = false


func _exit_tree() -> void:
	get_tree().quit_on_go_back = true


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_GO_BACK_REQUEST:
		closed.emit()


# A section that waits for a key reads it in _input, before this can.
func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"cancel"):
		closed.emit()
	get_viewport().set_input_as_handled()
