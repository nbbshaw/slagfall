class_name RunMusic
extends Node
## Plays the music of a run: one whole track at a time, which fades into the next.
##
## `GameSound` owns one of these, and says which kind of music each moment needs. A calm
## is shorter than its track, so each calm goes on where the one before stopped, and the next
## track follows when that one ends. Only the track that plays and the next one
## are kept in memory.

const FOLDER := "res://audio/music"
## How long the old track takes to give way. Danger comes in fast, and calm comes back slowly.
const FADE_SECONDS: Dictionary[String, float] = {"calm": 4.0, "warning": 2.0, "fall": 1.0, "salvage": 2.0, "": 1.5}
## How loud the music is while something important is heard, which is 6 dB down.
const DIPPED := 0.5
const DIP_SECONDS := 2.0
const DIP_DOWN := 0.1
const DIP_UP := 1.0
## A calm track with less than this left does not come back for another calm.
const WORTH_RESUMING := 20.0

## The kind of music now: "calm", "warning", "fall" or "salvage", or "" for none.
var kind := ""
## The file that plays now, such as "calm_3", or "" for none.
var track := ""
var playing: bool:
	get:
		return _now != null

var _now: AudioStreamPlayer = null
## Tracks on their way out. A quick player can start a third before the first has gone.
var _leaving: Array[AudioStreamPlayer] = []
var _fade := 1.0
var _calms: Array[String] = []
var _calms_left: Array[String] = []
## The calm track to go on with, or "" for the next one, and the second it stopped at.
var _calm := ""
var _calm_at := 0.0
var _last_calm := ""
## The file loaded ahead of its turn, or "".
var _prepared := ""
var _dip := 1.0
var _dip_left := 0.0


func _ready() -> void:
	# ResourceLoader lists the names from before the import, in an exported game too.
	for file in ResourceLoader.list_directory(FOLDER):
		if file.begins_with("calm_") and file.get_extension() == "ogg":
			_calms.append(file.get_basename())


## Starts the music of a new run, with every calm track still to come.
func start() -> void:
	kind = ""
	_leave()
	_calms_left.clear()
	_calm = ""
	play("calm")
	prepare("warning")


## Fades to this kind of music, or to silence for "". Does nothing while it already plays.
func play(wanted: String) -> void:
	if wanted == kind:
		return
	kind = wanted
	_change_track()


func _change_track() -> void:
	_fade = FADE_SECONDS[kind]
	_leave()
	if kind.is_empty():
		track = ""
		return
	track = _next_calm() if kind == "calm" else kind
	var stream: AudioStreamOggVorbis = _fetch(track)
	stream.loop = true
	_now = AudioStreamPlayer.new()
	_now.stream = stream
	_now.bus = GameSound.MUSIC_BUS
	_now.volume_linear = 0.0
	add_child(_now)
	_now.play(_calm_at if kind == "calm" else 0.0)


## Lets the track that plays fade out, and remembers where a calm one stopped.
func _leave() -> void:
	if _now == null:
		return
	if track == _calm:
		_calm_at = _now.get_playback_position()
		if _calms.size() > 1 and _seconds_left() < WORTH_RESUMING:
			_calm = ""
	_leaving.append(_now)
	_now = null


## Starts to load what comes after this kind of music, so that the change does not make the
## game stutter.
func prepare(next_kind: String) -> void:
	var file := _next_calm() if next_kind == "calm" else next_kind
	if file == _prepared:
		return
	if not _prepared.is_empty():
		_fetch(_prepared)  # Lets go of a track whose turn never came.
	_prepared = file
	ResourceLoader.load_threaded_request(_path(file))


## Makes room for a sound that the player must not miss.
func dip() -> void:
	_dip_left = DIP_SECONDS


func _next_calm() -> String:
	if _calm.is_empty():
		if _calms_left.is_empty():
			_calms_left = _shuffled()
		_calm = _calms_left.pop_front()
		_last_calm = _calm
		_calm_at = 0.0
	return _calm


## Every calm track once, never starting with the one that played last.
func _shuffled() -> Array[String]:
	var order := _calms.duplicate()
	order.shuffle()
	if order.size() > 1 and order[0] == _last_calm:
		order.append(order.pop_front())
	return order


func _process(delta: float) -> void:
	_dip_left = maxf(_dip_left - delta, 0.0)
	var down := _dip_left > 0.0
	_dip = move_toward(_dip, DIPPED if down else 1.0, delta * (1.0 - DIPPED) / (DIP_DOWN if down else DIP_UP))
	if _now != null:
		_move(_now, 1.0, delta)
		# With a single calm track, that one loops.
		if kind == "calm" and _calms.size() > 1 and _seconds_left() <= FADE_SECONDS.calm:
			_change_track()
	for player: AudioStreamPlayer in _leaving.duplicate():
		if _move(player, 0.0, delta) == 0.0:
			_leaving.erase(player)
			player.queue_free()


func _seconds_left() -> float:
	return _now.stream.get_length() - _now.get_playback_position()


## Moves a player's share of the fade, and returns it. The curve keeps the sum equally loud.
func _move(player: AudioStreamPlayer, goal: float, delta: float) -> float:
	var share := move_toward(player.get_meta("share", 0.0), goal, delta / _fade)
	player.set_meta("share", share)
	player.volume_linear = sin(share * PI / 2) * _dip
	return share


## A phone keeps the game running for a while after the player leaves it.
func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_PAUSED or what == NOTIFICATION_APPLICATION_RESUMED:
		for player: AudioStreamPlayer in find_children("*", "AudioStreamPlayer", false, false):
			player.stream_paused = what == NOTIFICATION_APPLICATION_PAUSED


static func _path(file: String) -> String:
	return "%s/%s.ogg" % [FOLDER, file]


func _fetch(file: String) -> AudioStream:
	if file != _prepared:
		return load(_path(file))
	_prepared = ""
	return ResourceLoader.load_threaded_get(_path(file))
