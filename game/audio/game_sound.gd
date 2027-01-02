class_name GameSound
extends Node3D
## Plays a sound for each event from the simulation, and changes the music with the danger.
##
## Give it every event with `play_event`, every snapshot with `follow`, and call `clear`
## when a run starts. Call `play_menu` when the menu opens. It decides nothing, and the game plays the same without it.

## Sent with a sound that the player must not miss. The music dips under it, and other steady
## sounds should too.
signal important_heard

## Events that are meant to be silent, because something else already covers them.
const SILENT: Array[String] = [
	"zone_forecast",  # The horn for the warning phase sounds once for all zones.
	"crew_lifted", "crew_brought_home",  # They come with "crew_arrived", which is heard.
	"crew_put_down",  # It comes with "crew_ordered" or "crew_hurt", which are heard.
	"crew_seeks_shelter",  # Comes with "crew_finished" or the horn for the warning, which are heard.
	"beacon_destroyed",  # The slag that destroys it lands in the same moment, and is heard.
	"fall_leans",  # The calm it comes with is heard.
	"blast_trapped",  # The slag lands in the same moment, and is heard.
	"shelter_alone_set",  # The switch in the settings shows it.
	"gun_powder_set",  # The switch on the gun's panel shows it.
	"belt_first_set",  # The same for a belt.
	"person_hurt",  # It comes with "crew_hurt", which is heard, or with "fog_hurt_crew".
	"fog_hurt_crew",  # Comes every second. The fog is a loop in place_sound.gd.
	"site_worked",  # Comes every second. The crew's work is a loop in place_sound.gd.
	"nest_worked",  # The same.
	"hive_pods_worked",  # The same.
	"hive_crew_waits",  # The screen says it by name.
	"hive_hurt_crew",  # Comes with those, and is heard only when it puts the crew down.
	"enemy_appeared",  # The sound for the wave plays once for all enemies, and their march is a loop.
	"enemy_hurt",  # Comes every second. The enemy strikes back as often, and that is heard.
	"wave_left",  # The next wave starts or the run ends, or the last lobber has just gone far away.
	"lobber_left",  # Far away, at the edge of the map. "lobber_turned" was heard.
	"question_lapsed",  # The same horn sounds at that moment.
	"crew_grieves",  # Comes with "crew_ordered", or with the horn for the warning.
	"memorial_placed",  # The player just placed it. It is heard once it stands.
	"load_goes_on",  # The truck is seen driving on, and the button of its crew says where.
	"load_set_off",  # The crew is seen turning back, and "load_delivered" is heard.
	"rations_bought", "crews_kept_fed",  # The player's own choice, and the panel shows it.
	"rations_eaten", "crew_food_changed",  # "food_runs_out" warned of hunger a calm before.
	"road_cut",  # The slag that made the cut is heard landing.
	"crews_rested",  # Crews walk again, which shows. "rally_over" was heard three seconds before.
	"scrap_left",  # The shield that stopped the slag is heard.
	"metal_uncovered",  # It comes as salvage begins, which is heard.
	"vents_stir", "vent_opened", "vent_closed",  # They come with the start of calm or salvage, which is heard.
	"wreck_left",  # Comes with "enemy_wrecked" or "fighter_lost", which are heard.
	"enemy_shoved",  # Needs a sound of its own before rams are switched on.
	"shoved_enemy_wrecked",  # Comes with "enemy_wrecked", which is heard.
	"store_lost",  # The building that breaks and the powder that blows up are heard.
	"zone_exact",  # Up to fifteen in a fall. "crew_in_zone" is heard when one matters to a crew.
	"fighter_in_zone",  # A mark on the rig shows it. The bell is for crews.
	# No sounds of their own yet. All are off for now. The first and third come with slag or a hit that
	# is heard, and the last with the start of calm. Nothing is heard with the second while crews
	# carry metal home, so it needs a sound before the switch.
	"outpost_spared", "lost_property_found", "lost_property_destroyed", "lost_property_expired",
	"largest_zone_checked",  # Comes with the forecast, and the horn for the warning is heard.
	"fall_announced",  # Comes with the start of calm, which has its own sound.
]
## Heard across the whole map, because the player must not miss them. Others fade with distance.
const IMPORTANT: Array[String] = [
	"slag_landed_small", "slag_landed_medium", "slag_landed_large",
	"shield_held_small", "shield_held_medium", "shield_held_large", "shield_failed", "shield_saved",
	"pad_damaged", "crew_hurt", "crew_down", "crew_saved_shelter", "crew_awaits_treatment",
	"beacon_answered", "wall_held", "wall_fell", "building_damaged", "building_broken", "belt_cut", "fog_endangers_crew",
	"truck_damaged", "truck_broken", "load_dropped",
	"wave_forecast", "wave_started", "waves_weakened", "enemy_reached_pad", "charge_used",
	"nest_hit_by_slag", "nest_broken", "person_died", "food_runs_out",
]
## The music dips under these. Slag landings are left out, or it would stay down for a whole fall.
const DIPS_MUSIC: Array[String] = ["warning_started", "wave_started", "shield_failed", "pad_damaged", "crew_down", "fog_endangers_crew"]
## Spoken over the radio, at a pitch of its own for each crew.
const RADIO: Array[String] = ["crew_ordered", "crew_arrived", "crew_finished", "crew_recovered", "crew_hurt", "crew_down"]
const RADIO_PITCHES: Array[float] = [1.0, 0.86, 1.14]
const SIZES: Array[String] = ["small", "medium", "large"]
const PHASES: Array[String] = ["calm", "warning", "fall", "salvage"]
## The same sound does not start twice within this many milliseconds, which would only be louder.
const SHORTEST_GAP := 50
## Longer gaps for what each enemy of a wave does by itself, because forty of them would rattle, and
## for what a crew finds as it walks over new ground.
const LONGER_GAPS: Dictionary[String, int] = {"enemy_hit_pad": 250, "enemy_hit_crew": 250, "wall_struck": 250, "gun_fired": 150, "gun_fired_loaded": 150, "nest_shot": 150, "enemy_reached_pad": 2000, "pile_found": 1500, "fog_endangers_crew": 500}
## Clicks before a line that Tally or a crew says, which is the click before a crew's answer. The
## levels are measured, and quiet enough to miss.
const CUE := "crew_ordered"
const CUE_DB := -6.0
const TALLY_PITCH := 0.8
## None within this many milliseconds of a sound that matters or of a call on the radio, nor of the last.
const CUE_AFTER := 1000
const CUE_GAP := 3000
const VOICES := 20
## Players for sounds with no place on the map.
const FLAT_VOICES := 4
const EFFECTS_BUS := &"Effects"
const MUSIC_BUS := &"Music"

const FADE_SECONDS := 1.5

## The phase or outcome that the music follows now.
var mood := "calm"

var _is_carrying := false
var _wave_started_at := -1
var _sounds: Dictionary[String, AudioStreamRandomizer] = {}
var _voices: Array[AudioStreamPlayer3D] = []
var _flat_voices: Array[AudioStreamPlayer] = []
## Has a voice of its own, so that it never takes one from the game.
var _cue := AudioStreamPlayer.new()
var _last_cue := -CUE_GAP
var _music := RunMusic.new()
var _themes := ThemeMusic.new()
var _last_played: Dictionary[String, int] = {}
var _last_saved: Dictionary[String, String] = {}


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

	_cue.bus = EFFECTS_BUS
	_cue.volume_db = CUE_DB
	add_child(_cue)
	add_child(_music)
	add_child(_themes)


## Forgets the last run and starts the music of a new one, in calm.
func clear() -> void:
	_last_played.clear()
	_last_saved.clear()
	_is_carrying = false
	_wave_started_at = -1
	mood = "calm"
	for voice in _voices:
		voice.stop()
	for flat in _flat_voices:
		flat.stop()
	_cue.stop()
	_last_cue = -CUE_GAP
	_themes.stop()
	_music.start()


## Swaps the music of a run for the menu's. `clear` swaps it back.
func play_menu() -> void:
	mood = "menu"
	_music.play("")
	_themes.play_menu()


## Answers one event from the simulation. Returns the name of the sound, or "" for none.
func play_event(event: Dictionary) -> String:
	if event.type == "phase_started":
		mood = event.phase
		_music.play(event.phase)
		_music.prepare(PHASES[(PHASES.find(event.phase) + 1) % PHASES.size()])
	elif event.type == "run_ended":
		mood = event.outcome
		_music.play("")
		_themes.play_ending(event.outcome)
	if event.type == "metal_gathered" and _is_carrying:
		return ""  # It does not count yet. The pickup is heard when the load is home.
	var sound := sound_for(event)
	if sound.is_empty() or _already_saved(event, sound):
		return ""
	if event.type == "wave_started":
		_wave_started_at = event.step
	elif event.type == "wave_forecast" and event.step == _wave_started_at:
		return ""  # A wave that sets off now matters more than one of the next fall.
	if sound == "waves_weakened":
		_stop("wave_forecast")  # The new forecast comes just before it, and both are long.
	if sound in DIPS_MUSIC:
		_music.dip()
		important_heard.emit()
	var pitch := RADIO_PITCHES[(int(event.crew) - 1) % RADIO_PITCHES.size()] if sound in RADIO else 1.0
	if event.has("x") and event.has("y"):
		_play_at(sound, Vector3(event.x, 0, event.y) / Ground.UNITS_PER_METRE, pitch)
	else:
		_play_flat(sound)
	return sound


## Clicks for a line that Tally or a crew says. Call it after the event's own sound. Returns whether
## it was heard.
func play_cue(speaker: String, crew: int) -> bool:
	var now := Time.get_ticks_msec()
	if now - _last_cue < CUE_GAP:
		return false
	for sound: String in IMPORTANT + RADIO:
		if now - _last_played.get(sound, -CUE_AFTER) < CUE_AFTER:
			return false
	_last_cue = now
	_cue.stream = _sounds[CUE]
	_cue.pitch_scale = TALLY_PITCH if speaker == "tally" else RADIO_PITCHES[maxi(crew - 1, 0) % RADIO_PITCHES.size()]
	_cue.play()
	return true


## Sets the music from a snapshot. Giving it the same one twice changes nothing.
func follow(snapshot: Dictionary) -> void:
	mood = snapshot.phase if snapshot.outcome == null else snapshot.outcome
	_music.play(mood if mood in PHASES else "")
	# A crew has a load, empty or not, from the moment that metal must be carried home.
	_is_carrying = snapshot.get("crews", []).any(func(crew: Dictionary) -> bool: return crew.has("load"))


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
		"crew_saved", "fighter_saved", "mender_saved":
			# A wall that saved one is heard itself.
			if event.reason == "wall":
				return ""
			return "shield_saved" if event.reason == "shield" else "crew_saved_shelter"
		"pad_saved", "building_saved", "truck_saved":
			return "shield_saved"
		"building_repaired", "truck_repaired":
			return "shield_repaired"
		"truck_damaged":
			return "truck_damaged" if event.health > 0 else "truck_broken"
		"building_damaged":
			return "building_damaged" if event.health > 0 else "building_broken"
		"mender_bought":
			return "building_placed"
		"mender_ready":
			return "truck_built"
		"mender_job_set", "mender_sets_off":
			return "truck_taken"
		"mender_goes_home":
			return "truck_left"
		"mender_mended":
			return {"belt": "belt_mended", "wall": "wall_raised"}.get(event.mends.kind, "shield_repaired")
		"mender_lacks_metal":
			return "gun_not_loaded"  # Both found too little of what they need.
		"mender_hurt":
			return "truck_damaged" if event.health > 0 else "truck_broken"
		"mender_repaired":
			return "shield_repaired"
		"crew_in_zone":
			return "fog_endangers_crew"  # The same bell, because both mean that a crew must leave now.
		"site_found":
			return "pile_found"
		"site_damaged":
			# `site_broken` comes with it when the site is gone, and has the sound.
			return "building_damaged" if event.health > 0 else ""
		"belt_moved":
			return "belt_laid"
		"fighter_bought", "ram_bought":
			return "building_placed"
		"fighter_ready", "ram_ready":
			return "truck_built"
		"fighter_ordered", "fighter_goes_home", "fighter_returns":
			return "truck_taken"
		"fighter_arrived":
			return "truck_left"
		"fighter_fired":
			return "gun_fired"
		"enemy_hit_fighter":
			return "enemy_hit_pad"
		"lobber_stopped":
			return "building_set_up"  # Stand-ins for now, until lobbers have sounds of their own.
		"lobber_threw":
			return "gun_fired"
		"lobber_shell_landed":
			return "building_packed"  # Also on a miss.
		"lobber_turned":
			return "truck_left"
		"fighter_hurt":
			return "truck_damaged"
		"fighter_lost":
			return "truck_broken"
		"fighter_mended":
			return "shield_repaired"
		"training_offered":
			return "question_asked"
		"trained":
			return "upgrade_fitted"
		"rallied":
			return "power_back"
		"rally_over":
			return "power_short"
		"crew_got_up":
			return "crew_recovered"
		"crew_schooled":
			return "upgrade_fitted"
		"crew_evacuated":
			return "crew_ordered"  # The crew answers as if it had been sent.
		"store_exploded":
			return "charge_used"  # The same powder, until it has a bang of its own.
		"explosion_hurt_crew":
			return "crew_hurt" if event.health > 0 else "crew_down"
		"explosion_hurt_building":
			return "building_damaged" if event.health > 0 else "building_broken"
		"explosion_hurt_fighter":
			return "truck_damaged"
		"explosion_hurt_shield":
			return "shield_held_medium" if event.health > 0 else "shield_failed"
		"explosion_cut_belt":
			return "belt_cut"
		"crew_defends":
			return "crew_ordered"  # It answers as if it had been sent.
		"site_broken":
			return "building_broken" if event.crew == null else "building_removed"
		"belt_passed_by":
			# A cut is heard itself. Otherwise part of a line has run dry.
			return "" if event.why == "cut" else "deposit_empty"
		"gun_fired":
			return "gun_fired_loaded" if event.get("loaded", false) else "gun_fired"
		"mortar_fired":
			return "gun_fired_loaded"
		"shell_landed":
			return "charge_used"  # Powder that goes off on the ground.
		"mortar_empty":
			return "gun_not_loaded"
		"hive_hurt_crew":
			return "" if event.health > 0 else "crew_down"
		# Mines have no sounds of their own yet.
		"mine_laid":
			return "building_set_up"
		"mine_dug_up":
			return "building_packed"
		"mine_set_off":
			return "charge_used"
		"supply_order_filled":
			return "building_removed"  # Something leaves the outpost, and something comes back for it.
		"relief_leaves_soon":
			return "food_runs_out"  # Both warn of what the next calm takes away.
		"relief_goes_home":
			return "crew_ordered"  # It answers as if it had been sent.
		"relief_left":
			return "truck_left"  # Stand-ins for now, until relief crews have sounds of their own.
		"person_joined", "level_bought", "relief_arrived":
			return "crew_hired"
		"hive_grows_nothing":
			return "hive_learned"  # Only its learning is heard, as in the fall.
		"hive_saw_nothing":
			return "slag_cooled"
		"enemy_hit_crew":
			return "enemy_hit_crew" if event.health > 0 else "crew_down"
		# Climbers have no sound of their own yet.
		"enemy_climbs":
			return "building_packed"
		# Nor have the roofs of roofbacks.
		"shot_bounced":
			return "wall_struck"
		"roof_dropped":
			return "wall_crumbled"
		"wall_struck":
			return "wall_struck" if event.health > 0 else "wall_fell"
		"enemy_hit_building":
			return "enemy_hit_pad" if event.health > 0 else "building_broken"
		"shield_took_blast":
			return "shield_saved" if event.health > 0 else "shield_failed"
		"metal_gathered", "load_delivered":
			return "rare_metal_gathered" if event.rare_metal > 0 else "metal_gathered"
		"phase_started":
			return event.phase + "_started" if event.phase in PHASES else ""
		"stage_started":
			return "calm_started"
		"proving_fall_called":
			return "fall_started"
		"run_ended":
			match event.outcome:
				"pad_lost":
					return "pad_lost"
				"not_secured":
					return "audit_failed"  # The pad still stands, but the region was not taken.
			return "run_survived"
		"crew_ordered", "crew_finished", "crew_recovered", "crew_awaits_treatment", "shield_placed", \
		"shield_ready", "shield_failed", "shield_repaired", "pad_repaired", "pad_damaged", "order_refused", \
		"beacon_placed", "beacon_answered", "beacon_unanswered", "pile_found", \
		"building_placed", "building_ready", "building_removed", \
		"belt_laid", "belt_ready", "belt_cut", "belt_mended", "belt_removed", \
		"weather_forecast", "weather_started", "weather_ended", "fog_endangers_crew", \
		"question_asked", "question_answered", "audit_passed", "audit_failed", \
		"road_laid", "road_repaired", "site_half_turned", "site_turned", "deposit_empty", \
		"power_short", "power_back", "upgrade_fitted", "charge_taken", "charge_used", \
		"truck_built", "truck_taken", "truck_left", "carrying_started", "load_dropped", "load_too_late", \
		"nest_found", "nest_shot", "nest_hit_by_slag", "nest_broken", "nest_ate", "nest_healed", \
		"hive_learned", "hive_growing", "hive_hatched", "hive_pods_broken", "hive_watcher_stopped", \
		"crew_hired", "rations_delivered", "food_runs_out", "person_died", "memorial_built", \
		"wall_raised", "wall_held", "wall_fell", "wall_crumbled", \
		"wave_forecast", "wave_started", "wave_beaten", "waves_weakened", "enemy_reached_pad", "enemy_hit_pad", "enemy_wrecked", \
		"building_set_up", "building_packed", "gun_loaded", "gun_not_loaded":
			return event.type
	return ""


## One piece of slag can spare the pad and several crews. That is one sound, not four.
func _already_saved(event: Dictionary, sound: String) -> bool:
	if event.type not in ["crew_saved", "fighter_saved", "mender_saved", "pad_saved", "shield_took_blast", "building_saved", "truck_saved"]:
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


func _stop(sound: String) -> void:
	for voice in _voices:
		if voice.playing and voice.stream == _sounds[sound]:
			voice.stop()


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
	var gap: int = LONGER_GAPS.get(sound, SHORTEST_GAP)
	if now - _last_played.get(sound, -gap) < gap:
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
