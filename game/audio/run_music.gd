class_name RunMusic
extends Node
## Plays the music of a run: a calm piece with three layers of danger over it.
##
## The pieces come in sets that share a key, a tempo and chords, so any layer can fade in or out.
## `GameSound` owns one of these. It says when to move on, and how loud each layer should be.

const LAYERS: Array[String] = ["calm", "pulse", "fall", "salvage"]
const SETS: Array[String] = ["ash", "lamp", "ridge"]
## Calm pieces in each set.
const TUNES: Array[int] = [1, 2]
## One piece fades into the next over this long.
const CHANGE_SECONDS := 4.0
## How loud the music is while something important is heard, which is 6 dB down.
const DIPPED := 0.5
const DIP_SECONDS := 2.0
const DIP_DOWN := 0.1
const DIP_UP := 1.0

## How loud each layer is heading to be, from 0 to 1.
var targets: Array[float] = [0.0, 0.0, 0.0, 0.0]
## The calm piece that plays now, such as "ash_calm_1".
var piece := ""
var playing: bool:
	get:
		return _now != null

var _now: AudioStreamPlayer = null
var _before: AudioStreamPlayer = null
var _layers: AudioStreamSynchronized = null
var _levels: Array[float] = [0.0, 0.0, 0.0, 0.0]
## How far the change to this piece has come, from 0 to 1.
var _share := 1.0
var _next: Array[String] = []
var _dip_left := 0.0
var _dip := 1.0


## Starts the music of a new run, with all six pieces still to come.
func start() -> void:
	_next.clear()
	change()


## Moves on to another piece, from its first bar. All six are heard before one comes back.
func change() -> void:
	if _next.is_empty():
		_next = _shuffled()
	piece = _next.pop_front()
	if _before != null:
		_before.queue_free()
	_before = _now
	_layers = AudioStreamSynchronized.new()
	_layers.stream_count = LAYERS.size()
	for number in LAYERS.size():
		var layer: AudioStreamOggVorbis = _fetch(_file(piece, LAYERS[number]))
		layer.loop = true
		_layers.set_sync_stream(number, layer)
		_set_layer(number)
	_now = AudioStreamPlayer.new()
	_now.stream = _layers
	_now.bus = GameSound.MUSIC_BUS
	_share = 0.0 if _before != null else 1.0
	_now.volume_linear = _share
	add_child(_now)
	_now.play()


## Starts to load the piece after this one, so that changing to it does not make the game stutter.
func prepare() -> void:
	if _next.is_empty():
		_next = _shuffled()
	for layer in LAYERS:
		ResourceLoader.load_threaded_request(_file(_next[0], layer))


## Makes room for a sound that the player must not miss.
func dip() -> void:
	_dip_left = DIP_SECONDS


## Every piece once, with the sets in turn, so that two in a row never share their chords.
func _shuffled() -> Array[String]:
	var sets := SETS.duplicate()
	sets.shuffle()
	if not piece.is_empty() and piece.begins_with(sets[0]):
		sets.reverse()
	var order: Array[String] = []
	var first: Dictionary[String, int] = {}
	for style in sets:
		first[style] = randi() % TUNES.size()
	for turn in TUNES.size():
		for style in sets:
			order.append("%s_calm_%d" % [style, TUNES[(first[style] + turn) % TUNES.size()]])
	return order


static func _file(calm: String, layer: String) -> String:
	var file := calm if layer == "calm" else "%s_%s" % [calm.get_slice("_", 0), layer]
	return "res://audio/music/%s.ogg" % file


static func _fetch(path: String) -> AudioStream:
	if ResourceLoader.load_threaded_get_status(path) == ResourceLoader.THREAD_LOAD_INVALID_RESOURCE:
		return load(path)
	return ResourceLoader.load_threaded_get(path)


func _process(delta: float) -> void:
	_dip_left = maxf(_dip_left - delta, 0.0)
	var down := _dip_left > 0.0
	_dip = move_toward(_dip, DIPPED if down else 1.0, delta * (1.0 - DIPPED) / (DIP_DOWN if down else DIP_UP))
	if _now == null:
		return
	for number in LAYERS.size():
		if _levels[number] != targets[number]:
			_levels[number] = move_toward(_levels[number], targets[number], delta / GameSound.FADE_SECONDS)
			_set_layer(number)
	# A silent player still costs a phone work, unless it is paused.
	_now.stream_paused = _levels.max() == 0.0
	if _before != null:
		_share = minf(_share + delta / CHANGE_SECONDS, 1.0)
		_before.volume_linear = cos(_share * PI / 2) * _dip
		if _share == 1.0:
			_before.queue_free()
			_before = null
	_now.volume_linear = sin(_share * PI / 2) * _dip


func _set_layer(number: int) -> void:
	_layers.set_sync_stream_volume(number, linear_to_db(maxf(_levels[number], 0.0001)))
