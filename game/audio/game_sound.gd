class_name GameSound
extends Node3D
## Plays a sound for each event from the simulation, and fades the music with the danger.
##
## Give it every event with `play_event`, every snapshot with `follow`, and call `clear`
## when a run starts. Call `play_menu` when the menu opens. It decides nothing, and the game plays the same without it.

## Events that are meant to be silent, because something else already covers them.
const SILENT: Array[String] = [
	"zone_forecast",  # The horn for the warning phase sounds once for all zones.
	"person_hurt",  # It comes with "crew_hurt", which is heard, or with "fog_hurt_crew".
	"fog_hurt_crew",  # Comes every second. A loop will cover it before weather is switched on.
	"question_lapsed",  # The same horn sounds at that moment.
]
## Heard across the whole map, because the player must not miss them. Others fade with distance.
const IMPORTANT: Array[String] = [
	"slag_landed_small", "slag_landed_medium", "slag_landed_large",
	"shield_held_small", "shield_held_medium", "shield_held_large", "shield_failed", "shield_saved",
	"pad_damaged", "crew_hurt", "crew_down", "crew_saved_shelter", "crew_awaits_treatment",
]
## Spoken over the radio, at a pitch of its own for each crew.
const RADIO: Array[String] = ["crew_ordered", "crew_arrived", "crew_finished", "crew_recovered", "crew_hurt", "crew_down"]
const RADIO_PITCHES: Array[float] = [1.0, 0.86, 1.14]
const SIZES: Array[String] = ["small", "medium", "large"]
const PHASES: Array[String] = ["calm", "warning", "fall", "salvage"]
## The same sound does not start twice within this many milliseconds, which would only be louder.
const SHORTEST_GAP := 50
const VOICES := 20
## Players for sounds with no place on the map.
const FLAT_VOICES := 4
const EFFECTS_BUS := &"Effects"
const MUSIC_BUS := &"Music"

## How loud each music layer is, from 0 to 1, in each phase.
const LAYERS: Array[String] = ["calm", "pulse", "fall", "salvage"]
const MIX: Dictionary[String, Array] = {
	"calm": [1.0, 0.0, 0.0, 0.0],
	"warning": [0.8, 1.0, 0.0, 0.0],
	"fall": [0.5, 0.9, 1.0, 0.0],
	"salvage": [0.6, 0.5, 0.0, 1.0],
	# The themes take over here.
	"survived": [0.0, 0.0, 0.0, 0.0],
	"pad_lost": [0.0, 0.0, 0.0, 0.0],
	"menu": [0.0, 0.0, 0.0, 0.0],
}
## The pulse is never quieter than this while the pad has a third of its health or less.
const PAD_IN_TROUBLE := 0.45
const FADE_SECONDS := 1.5

## The phase or outcome that the music follows now.
var mood := "calm"

var _sounds: Dictionary[String, AudioStreamRandomizer] = {}
var _voices: Array[AudioStreamPlayer3D] = []
var _flat_voices: Array[AudioStreamPlayer] = []
var _music := AudioStreamPlayer.new()
var _layers := AudioStreamSynchronized.new()
var _themes := ThemeMusic.new()
var _levels: Array[float] = [1.0, 0.0, 0.0, 0.0]
var _targets: Array[float] = [1.0, 0.0, 0.0, 0.0]
var _last_played: Dictionary[String, int] = {}
var _last_saved: Dictionary[String, String] = {}
var _phase_length := 0


func _ready() -> void:
	_add_bus(MUSIC_BUS, null)
	_add_bus(EFFECTS_BUS, null)
	_limit_master()
	_load_effects()

	for number in FLAT_VOICES:
		var flat := AudioStreamPlayer.new()
		flat.bus = EFFECTS_BUS
		add_child(flat)
		_flat_voices.append(flat)
	for number in VOICES:
		var voice := AudioStreamPlayer3D.new()
		voice.bus = EFFECTS_BUS
		voice.panning_strength = 0.6
		voice.max_db = 0.0
		# Full volume at the camera's normal distance, and quieter further out.
		voice.unit_size = 180.0
		voice.attenuation_filter_db = 0.0
		add_child(voice)
		_voices.append(voice)

	_layers.stream_count = LAYERS.size()
	for number in LAYERS.size():
		var layer: AudioStreamOggVorbis = load("res://audio/music/%s.ogg" % LAYERS[number])
		layer.loop = true
		_layers.set_sync_stream(number, layer)
		_set_layer(number, _levels[number])
	_music.stream = _layers
	_music.bus = MUSIC_BUS
	add_child(_music)
	add_child(_themes)


## Forgets the last run and starts the music again from calm.
func clear() -> void:
	_last_played.clear()
	_last_saved.clear()
	_phase_length = 0
	mood = "calm"
	_targets.assign(MIX.calm)
	for voice in _voices:
		voice.stop()
	for flat in _flat_voices:
		flat.stop()
	_themes.stop()
	if not _music.playing:
		_music.play()


## Swaps the music of a run for the menu's. `clear` swaps it back.
func play_menu() -> void:
	mood = "menu"
	_targets.assign(MIX.menu)
	_themes.play_menu()


## Answers one event from the simulation. Returns the name of the sound, or "" for none.
func play_event(event: Dictionary) -> String:
	if event.type == "phase_started":
		mood = event.phase
		_phase_length = event.ends_at_step - event.step
	elif event.type == "run_ended":
		mood = event.outcome
		_themes.play_ending(event.outcome)
	var sound := sound_for(event)
	if sound.is_empty() or _already_saved(event, sound):
		return ""
	var pitch := RADIO_PITCHES[(int(event.crew) - 1) % RADIO_PITCHES.size()] if sound in RADIO else 1.0
	if event.has("x") and event.has("y"):
		_play_at(sound, Vector3(event.x, 0, event.y) / Ground.UNITS_PER_METRE, pitch)
	else:
		_play_flat(sound)
	return sound


## Sets the music from a snapshot. The pulse grows through the warning, like a countdown.
func follow(snapshot: Dictionary) -> void:
	if snapshot.outcome != null:
		mood = snapshot.outcome
	else:
		mood = snapshot.phase
	_targets.assign(MIX.get(mood, MIX.calm))
	if mood == "warning" and _phase_length > 0:
		var left := float(snapshot.phase_ends_at_step - snapshot.step) / _phase_length
		_targets[1] *= lerpf(1.0, 0.35, clampf(left, 0.0, 1.0))
	if snapshot.outcome == null and snapshot.pad.health * 3 <= snapshot.pad.max_health:
		_targets[1] = maxf(_targets[1], PAD_IN_TROUBLE)


## How loud a music layer is heading to be, from 0 to 1.
func layer_target(layer: String) -> float:
	return _targets[LAYERS.find(layer)]


## The sound for an event, or "" when it is meant to be silent.
static func sound_for(event: Dictionary) -> String:
	match event.type:
		"slag_landed", "shield_held":
			return "%s_%s" % [event.type, SIZES[clampi(int(event.size) - 1, 0, 2)]]
		"slag_landed_unseen":
			return "slag_landed_small"  # The same for every size and from no direction, so it gives nothing away.
		"slag_cooled":
			return "slag_cooled" if event.heat > 0 else "slag_cold"
		"crew_arrived":
			return "crew_sheltered" if event.task == "shelter" else "crew_arrived"
		"crew_hurt":
			return "crew_hurt" if event.health > 0 else "crew_down"
		"crew_saved":
			return "shield_saved" if event.reason == "shield" else "crew_saved_shelter"
		"pad_saved", "building_saved":
			return "shield_saved"
		# Stand-ins, until buildings have sounds of their own.
		"building_placed", "building_removed":
			return "shield_placed"
		"building_ready":
			return "shield_ready"
		"building_repaired":
			return "shield_repaired"
		"building_damaged":
			return "shield_held_medium" if event.health > 0 else "shield_failed"
		# Stand-ins until weather has sounds of its own. It is off until then.
		"weather_forecast":
			return "salvage_started"
		"weather_started":
			return "shield_held_small"
		"weather_ended":
			return "calm_started"
		"fog_endangers_crew":
			return "crew_awaits_treatment"
		# Stand-ins, until questions have sounds of their own.
		"question_asked":
			return "crew_awaits_treatment"
		"question_answered":
			return "shield_placed"
		"audit_passed":
			return "shield_ready"
		"audit_failed":
			return "order_refused"
		"shield_took_blast":
			return "shield_saved" if event.health > 0 else "shield_failed"
		"metal_gathered", "pile_found":
			return "rare_metal_gathered" if event.rare_metal > 0 else "metal_gathered"
		"phase_started":
			return event.phase + "_started" if event.phase in PHASES else ""
		"run_ended":
			return "pad_lost" if event.outcome == "pad_lost" else "run_survived"
		"crew_ordered", "crew_finished", "crew_recovered", "crew_awaits_treatment", "shield_placed", \
		"shield_ready", "shield_failed", "shield_repaired", "pad_repaired", "pad_damaged", "order_refused":
			return event.type
	return ""


func _process(delta: float) -> void:
	for number in LAYERS.size():
		if _levels[number] != _targets[number]:
			_levels[number] = move_toward(_levels[number], _targets[number], delta / FADE_SECONDS)
			_set_layer(number, _levels[number])


func _set_layer(number: int, level: float) -> void:
	_layers.set_sync_stream_volume(number, linear_to_db(maxf(level, 0.0001)))


## One piece of slag can spare the pad and several crews. That is one sound, not four.
func _already_saved(event: Dictionary, sound: String) -> bool:
	if event.type not in ["crew_saved", "pad_saved", "shield_took_blast", "building_saved"]:
		return false
	var piece := "%d %d" % [event.step, event.zone]
	if _last_saved.get(sound, "") == piece:
		return true
	_last_saved[sound] = piece
	return false


func _play_at(sound: String, at: Vector3, pitch: float) -> void:
	if _too_soon(sound):
		return
	var important := sound in IMPORTANT
	var voice := _free_voice(important)
	if voice == null:
		return
	voice.stream = _sounds[sound]
	voice.position = at
	voice.pitch_scale = pitch
	voice.attenuation_model = (
			AudioStreamPlayer3D.ATTENUATION_DISABLED if important
			else AudioStreamPlayer3D.ATTENUATION_INVERSE_DISTANCE)
	voice.set_meta("important", important)
	voice.play()


func _play_flat(sound: String) -> void:
	if _too_soon(sound):
		return
	for flat in _flat_voices:
		if not flat.playing:
			flat.stream = _sounds[sound]
			flat.play()
			return


## A small sound waits its turn. An important one takes the place of a small one.
func _free_voice(important: bool) -> AudioStreamPlayer3D:
	for voice in _voices:
		if not voice.playing:
			return voice
	if important:
		for voice in _voices:
			if not voice.get_meta("important", false):
				return voice
	return null


func _too_soon(sound: String) -> bool:
	var now := Time.get_ticks_msec()
	if now - _last_played.get(sound, -SHORTEST_GAP) < SHORTEST_GAP:
		return true
	_last_played[sound] = now
	return false


## Finds the numbered versions of each sound. ResourceLoader lists them under these names
## in an exported game too, where the .wav files themselves are gone.
func _load_effects() -> void:
	for file in ResourceLoader.list_directory("res://audio/effects"):
		if file.get_extension() != "wav":
			continue
		var sound := file.get_basename().rstrip("0123456789").trim_suffix("_")
		if sound not in _sounds:
			_sounds[sound] = AudioStreamRandomizer.new()
			_sounds[sound].random_pitch = 1.06
		_sounds[sound].add_stream(-1, load("res://audio/effects/" + file))


func has_sound(sound: String) -> bool:
	return sound in _sounds


static func _add_bus(bus: StringName, effect: AudioEffect) -> void:
	if AudioServer.get_bus_index(bus) >= 0:
		return
	AudioServer.add_bus()
	var index := AudioServer.bus_count - 1
	AudioServer.set_bus_name(index, bus)
	AudioServer.set_bus_send(index, &"Master")
	if effect != null:
		AudioServer.add_bus_effect(index, effect)


## Keeps music and several hits at once from adding up to more than a speaker can play.
## Every other bus runs through Master, so one limiter is enough.
static func _limit_master() -> void:
	for number in AudioServer.get_bus_effect_count(0):
		if AudioServer.get_bus_effect(0, number) is AudioEffectHardLimiter:
			return
	var limiter := AudioEffectHardLimiter.new()
	limiter.ceiling_db = -1.0
	AudioServer.add_bus_effect(0, limiter)
