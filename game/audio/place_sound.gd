class_name PlaceSound
extends Node3D
## Plays the steady background of places: the wind, the pad's hum and crews at work.
##
## Call `clear` when a run starts, give it every snapshot with `follow`, and tell it about a
## pause with `set_paused`. It decides nothing, and the game plays the same without it.

const PLACES_BUS := &"Places"
## The sound of each crew task that is done in one place.
const WORK: Dictionary[String, String] = {
	"gather": "work_gather",
	"repair_pad": "work_repair",
	"repair_shield": "work_repair",
}
## Work sites that sound at once. More would only be a louder blur, and work for the phone.
const MOST_SITES := 6
## Crews' machines differ a little, so that two at the same job do not sound like one.
const WORK_PITCHES: Array[float] = [1.0, 0.93, 1.07]
## Pads and work sites are at full volume this close to the camera, in metres, and quieter
## further out. From the normal distance of 180 they are faint, and zooming in brings them up.
const NEAR := 60.0
## Beyond this they stop, which saves work on a phone.
const FAR := 450.0
const FADE_SECONDS := 1.5

## How far the place in view lies between rock walls, from 0 for open land to 1 for a canyon.
## The map is flat for now, so nothing sets it yet.
var enclosed := 0.0:
	set(value):
		enclosed = clampf(value, 0.0, 1.0)
		# Two different noises keep the same loudness when their squares add up to 1.
		_targets.wind_open = sqrt(1.0 - enclosed)
		_targets.wind_canyon = sqrt(enclosed)

## Every loop that is playing: "wind_open", "pad_hum" and so on, and "work_gather 2" for crew 2.
var _loops: Dictionary[String, Node] = {}
## How loud each loop is, and how loud it is heading to be, from 0 to 1.
var _levels: Dictionary[String, float] = {}
var _targets: Dictionary[String, float] = {"wind_open": 1.0, "wind_canyon": 0.0}
var _working: Array[String] = []
var _paused := false


func _ready() -> void:
	GameSound._add_bus(PLACES_BUS, null)


## Forgets the last run's pad and crews. The wind starts, or blows on.
func clear() -> void:
	for loop: String in _loops.keys():
		if not loop.begins_with("wind"):
			_remove(loop)
	_working.clear()
	_paused = false
	for wind: String in ["wind_open", "wind_canyon"]:
		if wind not in _loops:
			_add(wind, AudioStreamPlayer.new(), wind)


## Sets the sounds from a snapshot. Giving it the same one twice changes nothing.
func follow(snapshot: Dictionary) -> void:
	_follow_pad(snapshot.pad)
	_working.clear()
	if snapshot.outcome == null:
		for crew: Dictionary in snapshot.crews:
			_follow_crew(crew)
	_aim_work()


## Crews stop while the game is paused, so their work goes quiet. The wind and the pad go on.
func set_paused(paused: bool) -> void:
	_paused = paused
	_aim_work()


## How loud a loop is heading to be, from 0 to 1. 0 when it is not playing.
func target(loop: String) -> float:
	return _targets.get(loop, 0.0)


func _follow_pad(pad: Dictionary) -> void:
	for loop: String in ["pad_hum", "pad_hum_hurt"]:
		if loop not in _loops:
			_add_at(loop, loop, Ground.to_world(pad.x, pad.y), 1.0)
	# The music turns tense at the same moment. A lost pad is silent.
	var hurt: bool = pad.health * 3 <= pad.max_health
	_targets.pad_hum = 0.0 if hurt else 1.0
	_targets.pad_hum_hurt = 1.0 if hurt and pad.health > 0 else 0.0


func _follow_crew(crew: Dictionary) -> void:
	var there: bool = crew.x == crew.target_x and crew.y == crew.target_y
	if crew.task not in WORK or not there or _working.size() >= MOST_SITES:
		return
	# The name holds the job, so a crew that changes jobs fades from one sound to the other.
	var site := "%s %d" % [WORK[crew.task], crew.id]
	var at := Ground.to_world(crew.x, crew.y)
	if site in _loops:
		_loops[site].position = at
	else:
		_add_at(site, WORK[crew.task], at, WORK_PITCHES[(int(crew.id) - 1) % WORK_PITCHES.size()])
	_working.append(site)


func _aim_work() -> void:
	for loop in _loops:
		if loop.begins_with("work"):
			_targets[loop] = 1.0 if loop in _working and not _paused else 0.0


func _process(delta: float) -> void:
	for loop: String in _loops.keys():
		_levels[loop] = move_toward(_levels[loop], _targets[loop], delta / FADE_SECONDS)
		_loops[loop].volume_linear = _levels[loop]
		# A silent loop still costs a phone work, unless it is paused.
		_loops[loop].stream_paused = _levels[loop] == 0.0
		if loop.begins_with("work") and _levels[loop] == 0.0 and loop not in _working:
			_remove(loop)


func _add_at(loop: String, sound: String, at: Vector3, pitch: float) -> void:
	var player := AudioStreamPlayer3D.new()
	player.position = at
	player.pitch_scale = pitch
	player.unit_size = NEAR
	player.max_distance = FAR
	player.max_db = 0.0
	player.panning_strength = 0.6
	player.attenuation_filter_db = 0.0
	_add(loop, player, sound)


## Starts a loop in silence, at a random moment, so that two of the same do not run in step.
func _add(loop: String, player: Node, sound: String) -> void:
	var stream: AudioStreamOggVorbis = load("res://audio/places/%s.ogg" % sound)
	stream.loop = true
	player.stream = stream
	player.bus = PLACES_BUS
	player.volume_linear = 0.0
	add_child(player)
	player.play(randf() * stream.get_length())
	_loops[loop] = player
	_levels[loop] = 0.0


func _remove(loop: String) -> void:
	_loops[loop].queue_free()
	_loops.erase(loop)
	_levels.erase(loop)
	_targets.erase(loop)
