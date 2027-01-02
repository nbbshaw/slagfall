class_name PlaceSound
extends Node3D
## Plays the background of places: the wind, the pad, crews at work, shields, hot slag, acid fog,
## trucks and marching enemies.
##
## Call `clear` when a run starts, give it every snapshot with `follow`, and tell it about a
## pause with `set_paused`. Set `land` to the kind of land in view. It decides nothing, and the
## game plays the same without it.
##
## Each sound has several versions. A loop picks one, and long ones drift to another over time.

const PLACES_BUS := &"Places"
const FOLDER := "res://audio/places/"
## Every kind of land that has a wind of its own.
const LANDS: Array[String] = ["open", "canyon", "glass", "sea", "fungus", "ice", "ruin"]
## The sound of each crew task that is done in one place.
const WORK: Dictionary[String, String] = {
	"gather": "work_gather",
	"repair_pad": "work_repair",
	"repair_shield": "work_repair",
	"repair_building": "work_repair",
	"repair_belt": "work_repair",
	"repair_road": "work_repair",
	"break_site": "work_gather",
	"turn_site": "work_repair",
	"break_nest": "work_gather",
	"break_pods": "work_gather",
	"repair_truck": "work_repair",
	"repair_mender": "work_repair",
}
## Loops of one kind that sound at once: the closest to the camera. More would only be a louder
## blur, and work for the phone.
const MOST_OF_A_KIND := 4
## What stands still in a pause and goes quiet with it: every loop whose key begins with one of these.
const STOPS_IN_A_PAUSE: Array[String] = ["work", "truck_drive", "enemy_march"]
## Loops heard everywhere alike, because they have no place on the map.
const EVERYWHERE: Array[String] = ["wind", "fog"]
## A loop that is playing keeps its place until another is this much closer, so that two at the
## same distance do not take turns.
const KEEP := 0.8
## Crews' machines and trucks differ a little, so that two at the same job do not sound like one.
const WORK_PITCHES: Array[float] = [1.0, 0.93, 1.07]
## How loud slag is at each step of heat, as a share of its full power. Cold slag is silent.
const HEAT_LEVELS: Array[float] = [0.0, 0.15, 0.4, 1.0]
## Places on the map are at full volume this close to the camera, in metres, and quieter
## further out. From the normal distance of 180 they are faint, and zooming in brings them up.
const NEAR := 60.0
## Beyond this they stop, which saves work on a phone.
const FAR := 450.0
const FADE_SECONDS := 1.5
## The wind and the pad change to another version after a time between these, this slowly.
const SHORTEST_STAY := 45.0
const LONGEST_STAY := 90.0
const DRIFT_SECONDS := 8.0


class Loop:
	var player: Node
	var sound: String
	var version: int
	## How loud it is, and how loud it is heading to be, as a share of its full power. Two
	## different sounds keep the same loudness while one's share goes to the other.
	var level := 0.0
	var target := 1.0
	var fade := FADE_SECONDS
	## Seconds until it changes to another version.
	var stay := INF


## The kind of land in view, one of LANDS. The region screen draws flat land for now, so
## nothing sets it yet.
var land := "open":
	set(value):
		assert(value in LANDS)
		land = value
		if "wind" in _loops:
			_play("wind", "wind_" + land)

## What is playing: "wind", "fog", "pad_hum", "work_gather 2" for crew 2, "slag_hot 7" for pile 7.
var _loops: Dictionary[String, Loop] = {}
## Loops that have been replaced or have ended, and are fading out.
var _leaving: Array[Loop] = []
var _paused := false
## Whether a pause has gone on for long enough to fall silent. Stays until the run goes on, so
## that sounds do not come and go with every touch.
var _hushed := false
## What is left of every loop's loudness while all of them fall silent together, from 0 to 1.
var _share := 1.0

## How many versions each sound has. Counted once, because a phone reads folders slowly.
static var _versions: Dictionary[String, int] = {}


func _ready() -> void:
	GameSound._add_bus(PLACES_BUS, null)
	_count_versions()


## Forgets the last run's pad and crews. The wind starts, or blows on.
func clear() -> void:
	for key: String in _loops.keys():
		if key != "wind":
			_loops[key].player.queue_free()
			_loops.erase(key)
	set_paused(false)
	if "wind" not in _loops:
		_play("wind", "wind_" + land)


## Sets the sounds from a snapshot. Giving it the same one twice changes nothing.
func follow(snapshot: Dictionary) -> void:
	# The place and the level of everything that should be heard now, by its key.
	var places: Dictionary[String, Vector3] = {}
	var levels: Dictionary[String, float] = {}
	if snapshot.pad.health > 0:
		# The music turns tense at the same moment.
		var pad := "pad_hum_hurt" if snapshot.pad.health * 3 <= snapshot.pad.max_health else "pad_hum"
		places[pad] = Ground.to_world(snapshot.pad.x, snapshot.pad.y)
	if snapshot.outcome == null:
		_add_closest(places, snapshot.crews.filter(_is_working), func(crew: Dictionary) -> String:
			return "%s %d" % [WORK[crew.task], crew.id])
		var drivers: Dictionary[int, Dictionary] = {}
		for crew: Dictionary in snapshot.crews:
			drivers[int(crew.id)] = crew
		_add_closest(places, snapshot.get("trucks", {}).get("placed", []).filter(func(truck: Dictionary) -> bool:
			return truck.driver != null and _is_on_its_way(drivers[int(truck.driver)])), func(truck: Dictionary) -> String:
				return "truck_drive %d" % truck.id)
	# Silence tells players that a shield does not protect.
	_add_closest(places, snapshot.shields.filter(func(shield: Dictionary) -> bool:
		return shield.health > 0 and snapshot.step >= shield.ready_at_step), func(shield: Dictionary) -> String:
			return "shield_hum %d" % shield.id)
	var hot := _add_closest(places, snapshot.piles.filter(func(pile: Dictionary) -> bool:
		return pile.heat > 0), func(pile: Dictionary) -> String:
			return "slag_hot %d" % pile.id)
	for pile: Dictionary in hot:
		levels["slag_hot %d" % pile.id] = HEAT_LEVELS[clampi(pile.heat, 0, 3)]

	# One loop for a whole wave, in the middle of those that march. At the pad their blows are heard.
	var marching: Array = snapshot.get("waves", {}).get("enemies", []).filter(func(enemy: Dictionary) -> bool:
		return not enemy.at_pad)
	if not marching.is_empty() and snapshot.outcome == null:
		var sum := Vector3.ZERO
		for enemy: Dictionary in marching:
			sum += Ground.to_world(enemy.x, enemy.y)
		places["enemy_march"] = sum / marching.size()

	var weather: Dictionary = snapshot.get("weather", {})
	var is_foggy: bool = weather.get("is_here", false) and weather.kind == "acid_fog"
	if is_foggy and "fog" not in _loops:
		_play("fog", "fog")
	elif not is_foggy and "fog" in _loops:
		_leave("fog", FADE_SECONDS)

	for key: String in _loops.keys():
		if key not in EVERYWHERE and key not in places:
			_leave(key, FADE_SECONDS)
	for key in places:
		if key not in _loops:
			var number := int(key.get_slice(" ", 1))
			var pitch := WORK_PITCHES[(number - 1) % WORK_PITCHES.size()] if key.begins_with("work") or key.begins_with("truck") else 1.0
			_play(key, key.get_slice(" ", 0), pitch)
		_loops[key].player.position = places[key]
		_loops[key].target = levels.get(key, 1.0)
	_quiet_work()


## Crews and enemies stop while the game is paused, so their work, trucks and march go quiet. The rest follows once the
## game draws fewer frames, because sound costs a phone as much work in a pause as in play.
func set_paused(paused: bool) -> void:
	_paused = paused
	_hushed = _hushed and paused
	_quiet_work()


## How loud a loop is heading to be, from 0 to 1. 0 when it is not playing.
func target(key: String) -> float:
	return _loops[key].target if key in _loops else 0.0


static func _is_working(crew: Dictionary) -> bool:
	return crew.task in WORK and not _is_on_its_way(crew)


static func _is_on_its_way(crew: Dictionary) -> bool:
	return crew.x != crew.target_x or crew.y != crew.target_y


func _quiet_work() -> void:
	for key in _loops:
		if STOPS_IN_A_PAUSE.any(key.begins_with):
			_loops[key].target = 0.0 if _paused else 1.0


## Adds the few things closest to the camera, and returns them.
func _add_closest(places: Dictionary[String, Vector3], things: Array, name_of: Callable) -> Array:
	var camera := get_viewport().get_camera_3d()
	var ranked := []
	for thing: Dictionary in things:
		var at := Ground.to_world(thing.x, thing.y)
		var distance := at.distance_to(camera.global_position) if camera != null else 0.0
		if distance > FAR:
			continue
		var key: String = name_of.call(thing)
		ranked.append([distance * KEEP if key in _loops else distance, key, at, thing])
	ranked.sort_custom(func(one: Array, other: Array) -> bool: return one[0] < other[0])
	var chosen := ranked.slice(0, MOST_OF_A_KIND)
	for entry: Array in chosen:
		places[entry[1]] = entry[2]
	return chosen.map(func(entry: Array) -> Dictionary: return entry[3])


func _process(delta: float) -> void:
	_hushed = _hushed or (_paused and FrameSaver.saving)
	_share = move_toward(_share, 0.0 if _hushed else 1.0, delta / FADE_SECONDS)
	# First, so that a loop that starts to leave below does so in step with the one that replaces it.
	for loop: Loop in _leaving.duplicate():
		_fade(loop, delta)
		if loop.level == 0.0:
			loop.player.queue_free()
			_leaving.erase(loop)
	for key: String in _loops.keys():
		var loop := _loops[key]
		_fade(loop, delta)
		# Nobody would hear it change, and starting another costs work.
		if not _hushed:
			loop.stay -= delta
		if loop.stay <= 0.0:
			_play(key, loop.sound, 1.0, DRIFT_SECONDS)


func _fade(loop: Loop, delta: float) -> void:
	loop.level = move_toward(loop.level, loop.target, delta / loop.fade)
	loop.player.volume_linear = sqrt(loop.level * _share)
	# A silent loop still costs a phone work, unless it is paused. It goes on from the same moment.
	loop.player.stream_paused = loop.level * _share == 0.0


## Starts a loop under a key. What played there before fades out as the new one fades in.
func _play(key: String, sound: String, pitch := 1.0, fade := FADE_SECONDS) -> void:
	var loop := Loop.new()
	loop.sound = sound
	loop.fade = fade
	var last := 0
	var is_everywhere := key in EVERYWHERE
	var is_pad := key.begins_with("pad")
	loop.player = AudioStreamPlayer.new() if is_everywhere else _new_place(pitch)
	if key in _loops:
		if _loops[key].sound == sound:
			last = _loops[key].version
		if not is_everywhere:
			loop.player.position = _loops[key].player.position
		_leave(key, fade)
	loop.version = _other_version(sound, last)
	if is_everywhere or is_pad:
		loop.stay = randf_range(SHORTEST_STAY, LONGEST_STAY)
	var stream: AudioStreamOggVorbis = load("%s%s_%d.ogg" % [FOLDER, sound, loop.version])
	stream.loop = true
	loop.player.stream = stream
	loop.player.bus = PLACES_BUS
	loop.player.volume_linear = 0.0
	add_child(loop.player)
	# From a random moment, so that two of the same do not run in step.
	loop.player.play(randf() * stream.get_length())
	_loops[key] = loop


func _leave(key: String, fade: float) -> void:
	var loop := _loops[key]
	loop.target = 0.0
	loop.fade = fade
	_loops.erase(key)
	_leaving.append(loop)


func _new_place(pitch: float) -> AudioStreamPlayer3D:
	var player := AudioStreamPlayer3D.new()
	player.pitch_scale = pitch
	player.unit_size = NEAR
	player.max_distance = FAR
	player.max_db = 0.0
	player.panning_strength = 0.6
	player.attenuation_filter_db = 0.0
	return player


## A random version of a sound, but not the one that played last.
static func _other_version(sound: String, last: int) -> int:
	var count := _versions[sound]
	if last == 0:
		return randi_range(1, count)
	return (last - 1 + randi_range(1, count - 1)) % count + 1


static func _count_versions() -> void:
	if not _versions.is_empty():
		return
	# ResourceLoader also lists them in an exported game, where the .ogg files are gone.
	for file in ResourceLoader.list_directory(FOLDER):
		if file.get_extension() == "ogg":
			var sound := file.get_basename().rstrip("0123456789").trim_suffix("_")
			_versions[sound] = _versions.get(sound, 0) + 1
