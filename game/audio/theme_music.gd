class_name ThemeMusic
extends Node
## Plays the music outside a run: the menu's loop, and one piece each for a win and a loss.
##
## `GameSound` owns one of these, and fades the music of a run out while a theme plays.

const ENDINGS: Dictionary[String, String] = {"survived": "win", "pad_lost": "loss", "not_secured": "loss"}

var _players: Dictionary[String, AudioStreamPlayer] = {}
## The theme that should be heard now, or "" for none. The others fade out.
var _current := ""


func _ready() -> void:
	for theme: String in ["menu", "win", "loss"]:
		var stream: AudioStreamOggVorbis = load("res://audio/music/%s.ogg" % theme)
		stream.loop = theme == "menu"
		var player := AudioStreamPlayer.new()
		player.stream = stream
		player.bus = GameSound.MUSIC_BUS
		add_child(player)
		if theme != "menu":
			player.finished.connect(_on_ending_finished.bind(theme))
		_players[theme] = player


## Fades the menu music in. Safe to call while it plays.
func play_menu() -> void:
	if _current == "menu":
		return
	_current = "menu"
	var player := _players.menu
	if not player.playing:
		player.volume_linear = 0.0
		player.play()


## Plays the music for the outcome of a run, once. It starts with quiet seconds of its own,
## which leave room for the effect that plays at the same moment.
func play_ending(outcome: String) -> void:
	_current = ENDINGS.get(outcome, "")
	if _current.is_empty():
		return
	_players[_current].volume_linear = 1.0
	_players[_current].play()


## Fades out whatever plays.
func stop() -> void:
	_current = ""


## The theme that is meant to be heard now, or "" for none.
func current() -> String:
	return _current


## The report can stay open for long after an ending, so the menu's music takes over.
func _on_ending_finished(theme: String) -> void:
	if _current == theme:
		play_menu()


func _process(delta: float) -> void:
	for theme in _players:
		var player := _players[theme]
		if not player.playing:
			continue
		var target := 1.0 if theme == _current else 0.0
		player.volume_linear = move_toward(player.volume_linear, target, delta / GameSound.FADE_SECONDS)
		if target == 0.0 and player.volume_linear == 0.0:
			player.stop()
