class_name StoryMoments
extends RefCounted
## Turns the simulation's events into moments that somebody may have something to say about.
##
## A moment has a `speaker`, an `event`, the `facts` that rules can ask for, and the `blanks`
## that a line can fill in. crates/sim/FORMATS.md lists the simulation's events.

const TALLY := "tally"
## Crews talk in one of these three ways. Crew 4 sounds like crew 1, and so on, because a
## player can hire more crews than there are voices.
const VOICES: Array[String] = ["flint", "ember", "rook"]
const ORDERS: Dictionary[String, String] = {
	"move": "ordered_move",
	"gather": "ordered_gather",
	"shelter": "ordered_shelter",
	"repair_pad": "ordered_repair",
	"repair_shield": "ordered_repair",
}

## Losses that no slag claim covers. Tally must not say that nothing was lost after one, also
## when it has no line for it.
const OTHER_LOSSES: Array[String] = [
	"building_damaged", "enemy_hit_building", "enemy_hit_pad", "truck_damaged",
	"belt_cut", "road_cut", "wall_fell", "fighter_lost",
]
## Ways for a crew to lose health, other than slag. Most come once a second.
const OTHER_HARM: Array[String] = [
	"enemy_hit_crew", "fog_hurt_crew", "hive_hurt_crew", "explosion_hurt_crew",
]

## The fall that is coming, landing or being cleaned up.
var fall := 1

var _steps_per_second := 1
## Everything the last fall broke or hurt.
var _claims: Array[Dictionary] = []
var _pad_or_shield_hit := false
var _crew_hurt := false
## There was such a loss, or there may have been one before the run was continued.
var _other_loss := false
## The report has been given. What machines do from then on counts for the next one, as it does
## in the list above Tally's line.
var _is_told := false
var _claims_since: Array[Dictionary] = []
var _other_loss_since := false
var _forecast: Dictionary[int, int] = {}
var _ready_at: Dictionary[int, int] = {}
## The huge piece that was announced for this fall without saying where, or 0.
var _announced_size := 0
var _down: Dictionary[int, bool] = {}
## Crews that have had their say about this fall.
var _spoke_of_fall: Dictionary[int, bool] = {}
## Rare metal from this fall's slag, by pile.
var _gathered: Dictionary[int, int] = {}
var _lost: Dictionary[int, int] = {}
var _left: Dictionary[int, int] = {}
## The run was continued in the middle of this fall, so what happened before that is unknown.
var _fall_is_partial := false


func start_run(steps_per_second: int) -> void:
	fall = 1
	_steps_per_second = steps_per_second
	_announced_size = 0
	_ready_at.clear()
	_down.clear()
	_claims_since = []
	_other_loss_since = false
	_start_fall()


## Goes on with a saved run, from the simulation's snapshot. Events are not repeated after
## loading, so Tally makes no claim about a fall that had already begun to land.
func continue_run(steps_per_second: int, snapshot: Dictionary) -> void:
	start_run(steps_per_second)
	fall = snapshot.fall
	_fall_is_partial = snapshot.phase in ["fall", "salvage"]
	_is_told = snapshot.phase in ["salvage", "calm"]
	# Machines may have done harm before the save, in the calm too. Nobody can say that they did
	# not, so Tally doesn't. The first wave comes after the first fall.
	if snapshot.has("waves") and (fall > 1 or snapshot.phase == "salvage"):
		_other_loss = not _is_told
		_other_loss_since = _is_told
	for zone: Dictionary in snapshot.zones:
		_note_forecast(zone)
	_announced_size = snapshot.get("next_fall", {}).get("hidden_size", 0)
	for shield: Dictionary in snapshot.shields:
		_ready_at[shield.id] = shield.ready_at_step
	for crew: Dictionary in snapshot.crews:
		_down[crew.id] = crew.health == 0


## In a dust storm nobody forecasts a size, so Tally makes no claim about one.
func _note_forecast(zone: Dictionary) -> void:
	if not zone.get("size_unknown", false):
		_forecast[zone.zone] = zone.likely_size


## What Tally may say now. Nothing at all for most events.
func for_tally(event: Dictionary, crew_name: String) -> Array[Dictionary]:
	if event.type in OTHER_LOSSES or event.type in OTHER_HARM:
		_other_loss = true
		_other_loss_since = _other_loss_since or _is_told
		_crew_hurt = _crew_hurt or event.type in OTHER_HARM
	match event.type:
		"zone_forecast":
			_note_forecast(event)
		"beacon_answered":
			# The player called for a piece this large, so the forecast was not wrong.
			_forecast[event.zone] = event.size
		"fall_announced":
			_announced_size = event.get("hidden_size", 0)
		"shield_placed":
			_ready_at[event.shield] = event.ready_at_step
		"slag_landed":
			_gathered[event.pile] = 0
			_lost[event.pile] = 0
			_left[event.pile] = 0
		"metal_gathered":
			if event.pile in _gathered:
				_gathered[event.pile] += event.rare_metal
				_left[event.pile] = maxi(_left[event.pile] - event.rare_metal, 0)
		"slag_cooled":
			if event.pile in _lost:
				_lost[event.pile] += event.rare_metal_lost
				_left[event.pile] = event.rare_metal
		"shield_failed":
			_pad_or_shield_hit = true
		"shield_took_blast":
			if event.health == 0:
				_pad_or_shield_hit = true
		"pad_damaged":
			_pad_or_shield_hit = true
			_claims.append(_harm(event, {}))
		"crew_hurt":
			_crew_hurt = true
			_claims.append(_harm(event, {"crew": crew_name}))
		"enemy_hit_pad":
			_claim_once(event.type, {})
		"enemy_hit_crew", "enemy_hit_building":
			# These come once a second. Only the last one is worth a claim.
			if event.health == 0:
				_claim_once(event.type, {"crew": crew_name})
		"enemy_hit_fighter", "fighter_hurt":
			# A guard rig mends for free, so only one that is gone for good is worth a claim.
			if event.health == 0:
				_claim_once(event.type, {})
		"phase_started":
			return _on_phase_started(event)
		"carrying_started":
			return [_moment(TALLY, event.type)]
		"run_ended":
			return [_moment(TALLY, "run_ended", {"outcome": event.outcome})]
	return []


## What a crew may say now, about an order or about what happened to it.
func for_crew(event: Dictionary, crew_name: String) -> Array[Dictionary]:
	var speaker := VOICES[(int(event.crew) - 1) % VOICES.size()]
	var blanks := {"crew": crew_name}
	if event.type in OTHER_HARM and event.health == 0 and not _down.get(event.crew, false):
		_down[event.crew] = true
		return [_moment(speaker, "crew_hurt", {"down": "yes"}, blanks)]
	match event.type:
		"crew_ordered":
			if event.task in ORDERS:
				return [_moment(speaker, ORDERS[event.task], {}, blanks)]
		"crew_hurt":
			var down: bool = event.health == 0
			_down[event.crew] = down
			_spoke_of_fall[event.crew] = true
			return [_moment(speaker, "crew_hurt", {"down": "yes" if down else "no"}, blanks)]
		"crew_saved":
			# The lines thank a shield, and one reply is enough for each fall.
			if event.reason == "shield" and event.crew not in _spoke_of_fall:
				_spoke_of_fall[event.crew] = true
				return [_moment(speaker, "crew_saved", {}, blanks)]
		"crew_grieves":
			# Straight after the order, so this takes the place of the usual answer.
			if event.reason == "sent_out":
				return [_moment(speaker, "ordered_grieving")]
		"crew_recovered":
			# A crew that only had scratches also recovers, but it was never away.
			if _down.get(event.crew, false):
				_down.erase(event.crew)
				return [_moment(speaker, "crew_recovered", {}, blanks)]
	return []


## What Tally says on the card about the audit, one moment for each line.
func for_card(event: Dictionary, crew_name: String) -> Array[Dictionary]:
	match event.type:
		"question_asked":
			return [_moment(TALLY, event.type, {"question": event.question}), _moment(TALLY, "audit_rule")]
		"question_answered":
			return [_moment(TALLY, event.type, {"question": event.question, "answer": event.answer})]
		"audit_passed":
			return [_moment(TALLY, event.type)]
		"audit_failed":
			var blanks := {} if crew_name.is_empty() else {"crew": crew_name}
			return [_moment(TALLY, event.type, {"reason": event.reason}, blanks)]
	return []


func opening() -> Array[Dictionary]:
	return [_moment(TALLY, "run_opened")]


func door() -> Array[Dictionary]:
	return [_moment(TALLY, "door")]


func _on_phase_started(event: Dictionary) -> Array[Dictionary]:
	match event.phase:
		"warning":
			fall = event.fall
			_start_fall()
		"salvage":
			_is_told = true
			if _fall_is_partial:
				return []
			if fall == 1:
				var harm := "crew_hurt" if _crew_hurt else "damage" if _pad_or_shield_hit or _other_loss else "none"
				return [_moment(TALLY, "first_report", {"harm": harm})]
			if _claims.is_empty() and _pad_or_shield_hit and not _other_loss:
				_claims.append(_moment(TALLY, "shield_failed", {"harm": "none"}))
			return _claims
		"calm":
			# Only now is it known what the cooling took.
			if fall > 1 and _claims.is_empty() and not _fall_is_partial:
				return _after_salvage()
	return []


func _after_salvage() -> Array[Dictionary]:
	var lost := _sum(_lost)
	var most := lost * 2 > lost + _sum(_gathered) + _sum(_left)
	var moments: Array[Dictionary] = [
		_moment(TALLY, "slag_cooled", {"left": "most" if most else "some"}, {"amount": lost}),
	]
	if not _pad_or_shield_hit and not _other_loss:
		moments.append(_moment(TALLY, "nothing_lost"))
	return moments


func _harm(event: Dictionary, blanks: Dictionary) -> Dictionary:
	var facts := {"cover": event.cover}
	if event.zone in _forecast:
		var was_told: bool = event.size <= _forecast[event.zone] or event.size == _announced_size
		facts.forecast = "right" if was_told else "too_small"
	if event.cover == "setting_up" and event.shield in _ready_at:
		blanks.seconds = ceili(float(_ready_at[event.shield] - event.step) / _steps_per_second)
	return _moment(TALLY, event.type, facts, blanks)


func _claim_once(event: String, blanks: Dictionary) -> void:
	var claims := _claims_since if _is_told else _claims
	var claim := _moment(TALLY, event, {}, blanks)
	if claim not in claims:
		claims.append(claim)


func _start_fall() -> void:
	_claims = _claims_since
	_claims_since = []
	_is_told = false
	_pad_or_shield_hit = false
	_crew_hurt = false
	_other_loss = _other_loss_since
	_other_loss_since = false
	_fall_is_partial = false
	for facts: Dictionary in [_forecast, _spoke_of_fall, _gathered, _lost, _left]:
		facts.clear()


func _sum(amounts: Dictionary[int, int]) -> int:
	return amounts.values().reduce(func(total: int, amount: int) -> int: return total + amount, 0)


func _moment(speaker: String, event: String, facts := {}, blanks := {}) -> Dictionary:
	return {"speaker": speaker, "event": event, "facts": facts, "blanks": blanks}
