class_name CommsDirector
extends Node
## Decides what Tally and the crews say during a run, and when. CommsView shows it.
##
## Hears the simulation's events and never answers them, so it cannot change a run. What they can
## say is in res://text/comms.json, and how often they do in res://text/comms_pacing.json.
## Everything is measured in seconds of play: while the run is paused, no time passes here.

## Show this line now. It has `id`, `speaker` ("tally" or "crew"), `crew` (0 for Tally), `text`,
## `priority` (0 to 4, the lowest is the most important), and `bubble` or `banner`.
signal line_said(line: Dictionary)
## Take everything away: another run begins, or this one is over. The last line of a run follows.
signal silenced

const PACING := "res://text/comms_pacing.json"
const CRITICAL := 0
## How long a line waits for room on the screen, and for its turn if it must not be lost.
const WAIT_FOR_ROOM := 6.0
const WAIT_FOR_TURN := 30.0
## How long a crew waits to answer Tally if something covers the banner.
const WAIT_TO_REPLY := 2.0
## Small talk comes only after this long without another line.
const QUIET := 12.0
## This near is beside something, in the simulation's units.
const NEARBY := 2560.0
## Three seconds. Who gets to the shelter this late only just made it.
const NARROW_SECONDS := 3
const ARCHETYPES: Array[String] = ["veteran", "sarcastic", "rookie", "unbothered"]
## After a death, nobody says anything else until the next warning.
const SINCERE: Array[String] = ["person_died", "memorial_built"]
## A crew that is down can still speak of these.
const OWN_HARM: Array[String] = ["crew_hurt", "fog_hurt_crew", "enemy_hit_crew", "hive_hurt_crew", "explosion_hurt_crew", "crew_awaits_treatment"]
const WEATHER: Dictionary[String, String] = {
	"acid_fog": "in_fog", "gale": "in_gale", "solar_flare": "in_flare", "cold_snap": "in_cold_snap",
}

enum Answer { SAID, WAITS, GIVES_UP }


## Something that somebody may remark on.
class Wish:
	## event, ladder, banter, rare, milestone, compound, arrival, ambient or ending.
	var kind: String
	## Only one line comes of each topic. For an event, this is its name in comms.json.
	var topic: String
	var priority: int
	var event: Dictionary
	## A line or a pair that was chosen already.
	var line: Dictionary
	## Only this speaker, or anyone.
	var speaker := ""
	var tally_first := false
	var tally_may_joke := true
	var facts: Dictionary
	## Seconds before it is too late.
	var left := CommsDirector.WAIT_FOR_ROOM
	## Waits for its turn too, and not only for room on the screen.
	var is_patient := false
	var number := 0


## Whether the game has any of this.
static var enabled: bool = CommsLines.read_file(PACING).get("enabled", false)

## Whether a line has room on the screen now. CommsView gives it.
var can_show := Callable()
## Gives how many of a hundred remarks by Tally may joke. Tests replace it.
var joke_percent: Callable = JokeSection.percent
var random := RandomNumberGenerator.new()

var _sim: SimLink
var _lines: CommsLines
var _pace: Dictionary
## Seconds of play since the run was opened.
var _now := 0.0
var _over := false
var _mourning := false
var _biome := ""
var _seed := 0
var _phase := ""
var _wishes: Array[Wish] = []
var _wished := 0
## When each channel is free again, and how important its last line was.
var _banner_free := 0.0
var _bubble_free := 0.0
var _banner_priority := 4
var _banter_free := 0.0
## When each topic may come up again.
var _topic_free: Dictionary[String, float] = {}
var _last_said := 0.0
## The crew's answer that is still to come: `line`, `crew` and `at`.
var _reply := {}
## How many steps of each ladder were said, and when that mistake last happened.
var _tiers: Dictionary[String, int] = {}
var _mistake_at: Dictionary[String, float] = {}
## What goes on now, such as `in_fog`.
var _states: Dictionary[String, bool] = {}
var _hungry: Dictionary[int, bool] = {}
var _reached: Dictionary[String, bool] = {}
## When Tally, and then a crew, remarks on the new site. INF once that is done.
var _arrivals: Dictionary[String, float] = {}
var _ambient_at := 0.0
var _sheltered_at: Dictionary[int, int] = {}
var _were_down: Dictionary[int, bool] = {}
## What has been said once in this fall.
var _once: Dictionary[String, bool] = {}
## Which crew the last order was for, because a refusal does not say.
var _ordered := 0
## Those of the last snapshot, asked for once in each step.
var _crews: Array = []
var _crews_are_known := false


func _process(delta: float) -> void:
	if _lines != null:
		tick(delta)


## Starts listening. Tests pass their own lines and pace.
func watch(sim: SimLink, rules := CommsLines.read_file(), pace := CommsLines.read_file(PACING)) -> void:
	if not enabled:
		return
	_sim = sim
	_pace = pace
	_lines = CommsLines.new(rules)
	_lines.random = random
	_lines.biome_percent = pace.biome_percent
	_lines.remembered = pace.remembered
	sim.started.connect(_on_started)
	sim.command_given.connect(func(command: Dictionary) -> void: _ordered = command.get("crew", 0))
	sim.advanced.connect(func(_step: int) -> void: _crews_are_known = false)
	sim.event_received.connect(_on_event)


func _exit_tree() -> void:
	if _lines != null:
		_silence()


## Whether this takes the place of something that StoryReader would say. It keeps its reports, and
## over a crew only the words of one that is down or in mourning.
func takes_over(moment: Dictionary) -> bool:
	if _lines == null:
		return false
	if moment.speaker != CommsLines.TALLY:
		return moment.event != "ordered_grieving" and moment.facts.get("down") != "yes"
	if joke_percent.call() == 0:
		return false
	match moment.event:
		"run_opened":
			return not _own_lines("site_arrival", CommsLines.TALLY, str(_sim.region().get("biome", ""))).is_empty()
		"run_ended":
			return moment.facts.outcome == "survived" and not _lines.lines_for(CommsLines.TALLY, "run_survived", "").is_empty()
	return false


## Somebody else spoke to the player, so the banner rests.
func rest_banner() -> void:
	if _lines != null:
		_banner_free = maxf(_banner_free, _now + _pause_of("banner_seconds"))


## Goes on by this many seconds, and says what is due.
func tick(delta: float) -> void:
	var runs := not _sim.paused or _over
	if runs:
		_now += delta
		_remark_on_arrival()
		_make_small_talk()
	for wish: Wish in _wishes.duplicate():
		if runs or not wish.is_patient:
			wish.left -= delta
			if wish.left <= 0.0:
				_wishes.erase(wish)
	if not _wishes.is_empty():
		_grant_wishes()
	if runs and not _reply.is_empty() and _now >= _reply.at:
		_give_reply()


static func archetype(crew: int, run_seed: int) -> String:
	# The first four crews always differ, and another run mixes them anew.
	return ARCHETYPES[posmod(crew + posmod(run_seed, 1000003) * 7919 % 101, ARCHETYPES.size())]


func _on_started(run_seed: int) -> void:
	_silence()
	_now = 0.0
	_over = false
	_mourning = false
	_seed = run_seed
	_banner_free = 0.0
	_bubble_free = 0.0
	_banter_free = 0.0
	_last_said = 0.0
	_ordered = 0
	_crews_are_known = false
	for facts: Dictionary in [_topic_free, _tiers, _mistake_at, _states, _hungry, _reached, _arrivals, _sheltered_at, _were_down, _once]:
		facts.clear()
	_biome = str(_sim.region().get("biome", ""))
	_ambient_at = _pause_of("ambient_seconds")
	var snapshot := _sim.snapshot()
	_phase = snapshot.phase
	if _sim.was_continued:
		_continue(snapshot)
		return
	_arrivals[CommsLines.TALLY] = _between("arrival_seconds")
	_arrivals[CommsLines.CREW] = _arrivals[CommsLines.TALLY] + _between("crew_arrival_seconds")


## Events are not repeated after loading, so the snapshot says what goes on. None of it is news.
func _continue(snapshot: Dictionary) -> void:
	_states["in_slagfall"] = snapshot.phase == "fall"
	_states["in_wave"] = snapshot.get("waves", {}).get("here") != null
	_states["power_short"] = snapshot.get("power", {}).get("is_short", false)
	var weather: Dictionary = snapshot.get("weather", {})
	if weather.get("is_here", false) and weather.kind in WEATHER:
		_states[WEATHER[weather.kind]] = true
	var questions: Dictionary = snapshot.get("questions", {})
	_states["question_open"] = questions.get("open") != null or (questions.get("audit") != null and questions.audit.state == "running")
	for crew: Dictionary in snapshot.crews:
		if crew.health == 0:
			_were_down[crew.id] = true
		if crew.get("food", "fed") != "fed":
			_hungry[crew.id] = true
	_states["food_out"] = not _hungry.is_empty()
	for milestone: Dictionary in _lines.milestones():
		if _sim.ledger.count(milestone.counter) >= milestone.at:
			_reached[milestone.line] = true


func _on_event(event: Dictionary) -> void:
	_crews_are_known = false
	if event.type == "run_ended":
		_end_run(event)
		return
	if event.type == "person_died":
		_silence()
		_mourning = true
	var facts := _learn(event)
	# A refusal does not say who was asked.
	var heard := event
	if event.type == "order_refused" and _ordered != 0:
		heard = event.merged({"crew": _ordered})
	for name in _lines.names_for(event):
		_hear(name, heard, facts)
	for name in _own_names(event):
		_hear(name, event, facts)
	for milestone: Dictionary in _lines.milestones():
		if milestone.line not in _reached and _sim.ledger.count(milestone.counter) >= milestone.at:
			_reached[milestone.line] = true
			_wish_for("milestone", milestone.line, 2, event, _lines.line(milestone.line))


## Nothing of the run matters any more but how it ended.
func _end_run(event: Dictionary) -> void:
	_silence()
	_over = true
	_arrivals.clear()
	_ambient_at = INF
	_topic_free.clear()
	_banner_free = 0.0
	_bubble_free = 0.0
	_banter_free = 0.0
	var names := _lines.names_for(event)
	if names.size() > 1 and _lines.rolls(50):
		names.reverse()
	for name in names:
		_hear(name, event, {"no_casualties": _sim.ledger.count("casualties") == 0 and not _sim.ledger.partial}, "ending")


## Keeps track of what goes on. Returns what the lines may ask about this event.
func _learn(event: Dictionary) -> Dictionary:
	var facts := {"no_casualties": _sim.ledger.wave_is_clean}
	match event.type:
		"phase_started":
			_phase = event.phase
			_set_state("in_slagfall", event.phase == "fall")
			if event.phase == "warning":
				_mourning = false
				_once.clear()
				_sheltered_at.clear()
		"wave_started":
			_set_state("in_wave", true)
		"wave_beaten", "wave_left":
			_set_state("in_wave", false)
		"weather_started", "weather_ended":
			if event.weather in WEATHER:
				_set_state(WEATHER[event.weather], event.type == "weather_started")
		"power_short", "power_back":
			_set_state("power_short", event.type == "power_short")
		"crew_food_changed":
			if event.food == "fed":
				_hungry.erase(event.crew)
			else:
				_hungry[event.crew] = true
			_set_state("food_out", not _hungry.is_empty())
		"question_asked":
			_set_state("question_open", true)
		"question_answered":
			_set_state("question_open", event.answer != "neither")
		"question_lapsed", "audit_passed", "audit_failed":
			_set_state("question_open", false)
		"crew_arrived":
			if event.task == "shelter":
				_sheltered_at[event.crew] = event.step
		"crew_saved":
			var since: int = event.step - _sheltered_at.get(event.crew, -100000)
			facts.narrow_escape = event.reason == "shelter" and since <= NARROW_SECONDS * _sim.steps_per_second()
		"shield_repaired":
			facts.shield_full = _sim.snapshot().shields.any(func(shield: Dictionary) -> bool:
				return shield.id == event.shield and shield.health >= shield.max_health)
		"crew_recovered":
			facts.close_call = _were_down.erase(event.crew)
	if event.type in RunLedger.HARM and event.health == 0:
		_were_down[event.crew] = true
	return facts


## Moments that no single event tells of.
func _own_names(event: Dictionary) -> Array[String]:
	var names: Array[String] = []
	match event.type:
		"phase_started":
			var last: int = _sim.snapshot().last_fall
			if event.phase == "calm" and (event.fall - 1) * 2 >= last and (event.fall - 2) * 2 < last:
				names.append("half_way")
		"crew_arrived":
			var is_in := func(crew: Dictionary) -> bool:
				return crew.task == "shelter" and crew.x == crew.target_x and crew.y == crew.target_y
			if event.task == "shelter" and _phase in ["warning", "fall"] and "all_sheltered" not in _once and _standing().all(is_in):
				_once["all_sheltered"] = true
				names.append("all_sheltered")
		"crew_food_changed":
			if event.food == "hungry" and "food_out" not in _once:
				_once["food_out"] = true
				names.append("food_out")
	return names


func _set_state(state: String, on: bool) -> void:
	var was_on: bool = _states.get(state, false)
	_states[state] = on
	if was_on or not on:
		return
	for compound: Dictionary in _lines.compounds():
		if state in compound.states and compound.states.all(func(part: String) -> bool: return _states.get(part, false)) \
				and _now >= _topic_free.get(compound.line, 0.0):
			_wish_for("compound", compound.line, CRITICAL, {}, _lines.line(compound.line))


## Something happened that has a name in comms.json. Notes everything that could be said of it.
func _hear(topic: String, event: Dictionary, facts: Dictionary, kind := "event") -> void:
	var tier := _note_mistake(topic)
	# Five pieces of slag in a moment are worth one remark.
	if _wishes.any(func(wish: Wish) -> bool: return wish.topic == topic):
		return
	var pairs := _lines.banter_for(topic, _biome).filter(func(pair: Dictionary) -> bool:
		return (tier > 0 or not pair.get("escalated", false)) and _lines.rolls(_number_or(pair.get("chance"), _pace.banter_percent)))
	if not pairs.is_empty():
		_wish_for("banter", topic, 1, event, _lines.pick(pairs, CommsLines.TALLY, "tally"), facts)
	if tier > 0:
		_wish_for("ladder", topic, 1, event, _lines.line(_lines.ladder_for(topic).tiers[tier]), facts)
	var rare := _lines.rare_lines_for(CommsLines.TALLY, topic, _biome).filter(func(line: Dictionary) -> bool:
		return _meets(line, facts) and _lines.rolls(line.chance))
	if not rare.is_empty():
		_wish_for("rare", topic, 2, event, _lines.pick(rare, CommsLines.TALLY), facts)
	var lines := _lines.lines_for(CommsLines.TALLY, topic, _biome) + _lines.lines_for(CommsLines.CREW, topic, _biome)
	lines = lines.filter(_meets.bind(facts))
	var ranks := lines.map(func(line: Dictionary) -> int: return CommsLines.priority(line, topic))
	if not ranks.is_empty() or not _lines.ladder_for(topic).is_empty():
		var wish := _wish_for(kind, topic, 3 if ranks.is_empty() else ranks.min(), event, {}, facts)
		if wish != null and wish.priority > 1 and kind != "ending":
			wish.tally_may_joke = _lines.rolls(joke_percent.call())


## Counts a mistake that Tally nags about. Returns how many steps of its ladder were said, or 0
## if there is none or it is long ago.
func _note_mistake(topic: String) -> int:
	var ladder := _lines.ladder_for(topic)
	if ladder.is_empty():
		return 0
	if _now - _mistake_at.get(topic, -INF) > ladder.window_seconds:
		_tiers[topic] = 0
	_mistake_at[topic] = _now
	return _tiers[topic]


func _wish_for(kind: String, topic: String, priority: int, event: Dictionary, line := {}, facts := {}) -> Wish:
	if (_mourning and topic not in SINCERE) or not _is_wanted(kind, priority):
		return null
	var wish := Wish.new()
	wish.kind = kind
	wish.topic = topic
	wish.priority = priority
	wish.event = event
	wish.line = line
	wish.facts = facts
	wish.tally_first = _lines.rolls(50)
	wish.is_patient = kind in ["milestone", "compound", "arrival"]
	wish.left = WAIT_FOR_TURN if kind == "milestone" else WAIT_FOR_ROOM * 2.0 if wish.is_patient else WAIT_FOR_ROOM
	_wished += 1
	wish.number = _wished
	_wishes.append(wish)
	return wish


## Whether the player's setting leaves this in.
func _is_wanted(kind: String, priority: int) -> bool:
	match CommsSection.chatter():
		CommsSection.MINIMAL:
			return priority == CRITICAL or kind in ["arrival", "milestone", "ending"]
		CommsSection.REDUCED:
			return kind != "ambient"
	return true


func _remark_on_arrival() -> void:
	for speaker: String in _arrivals.keys():
		if _now < _arrivals[speaker]:
			continue
		_arrivals.erase(speaker)
		if not _own_lines("site_arrival", speaker, _biome).is_empty():
			var wish := _wish_for("arrival", "arrival." + speaker, 1, {})
			if wish != null:
				wish.speaker = speaker


func _make_small_talk() -> void:
	if _now < _ambient_at or _phase != "calm" or _states.get("in_wave", false) or not _wishes.is_empty() \
			or not _reply.is_empty() or _now - _last_said < QUIET:
		return
	_ambient_at = _now + _pause_of("ambient_seconds")
	if _is_wanted("ambient", 4):
		_hear("ambient_calm", {}, {}, "ambient")


func _grant_wishes() -> void:
	# Godot's sorting may swap equals, so the number decides between them.
	_wishes.sort_custom(func(a: Wish, b: Wish) -> bool:
		return a.number < b.number if a.priority == b.priority else a.priority < b.priority)
	for wish: Wish in _wishes.duplicate():
		# A line for the same topic may have come first.
		if wish not in _wishes:
			continue
		match _grant(wish):
			Answer.SAID:
				_wishes = _wishes.filter(func(other: Wish) -> bool: return other.topic != wish.topic)
			Answer.GIVES_UP:
				_wishes.erase(wish)


func _grant(wish: Wish) -> Answer:
	if wish.priority != CRITICAL and _now < _topic_free.get(wish.topic, 0.0):
		return Answer.GIVES_UP
	var answer := Answer.GIVES_UP
	match wish.kind:
		"banter":
			answer = _say_banter(wish)
		"ladder", "rare", "milestone", "compound":
			answer = _say_as_tally(wish, [wish.line])
		_:
			answer = _say_either(wish)
	if answer == Answer.SAID:
		_topic_free[wish.topic] = _now + _pause_of("compound_seconds" if wish.kind == "compound" else "event_seconds")
	return answer


## One of the two speaks, and not both. The first waits for room before the other gets a turn.
func _say_either(wish: Wish) -> Answer:
	var speakers: Array[String] = [CommsLines.TALLY, CommsLines.CREW]
	if not wish.tally_first:
		speakers.reverse()
	if not wish.speaker.is_empty():
		speakers.assign([wish.speaker])
	for speaker in speakers:
		var lines := _lines.lines_for(speaker, wish.topic, _biome)
		if wish.kind == "arrival":
			lines = _own_lines("site_arrival", speaker, _biome)
		elif speaker == CommsLines.TALLY and _tiers.get(wish.topic, 0) == 0 and not _lines.ladder_for(wish.topic).is_empty():
			lines.append(_lines.line(_lines.ladder_for(wish.topic).tiers[0]))
		lines = lines.filter(_meets.bind(wish.facts))
		var answer := _say_as_tally(wish, lines) if speaker == CommsLines.TALLY else _say_as_crew(wish, lines)
		if answer != Answer.GIVES_UP:
			return answer
	return Answer.GIVES_UP


func _say_as_tally(wish: Wish, lines: Array[Dictionary]) -> Answer:
	var may_joke: bool = wish.tally_may_joke and joke_percent.call() > 0
	lines = lines.filter(func(line: Dictionary) -> bool:
		return not line.is_empty() and (may_joke or line.get("sincere", false)) and (not _needs(line, "crew_nearby") or _standing().any(_is_near.bind(wish.event))))
	if lines.is_empty():
		return Answer.GIVES_UP
	if not _is_banner_free(wish.priority):
		return Answer.WAITS if wish.is_patient else Answer.GIVES_UP
	var line := _lines.pick(lines, CommsLines.TALLY)
	if not _speak(line.id, CommsLines.TALLY, 0, wish.priority, false):
		return Answer.WAITS
	_climb(wish.topic)
	return Answer.SAID


func _say_as_crew(wish: Wish, lines: Array[Dictionary]) -> Answer:
	var had_no_room := false
	for crew: Dictionary in _speakers(wish):
		var kind := archetype(crew.id, _seed)
		var own := lines.filter(func(line: Dictionary) -> bool:
			return line.archetype in [CommsLines.ANYONE, kind, null] and (not _needs(line, "crew_nearby") or _is_near(crew, wish.event)))
		if own.is_empty():
			continue
		var line := _lines.pick(own, CommsLines.CREW)
		var is_bubble: bool = line.get("world_bubble", true)
		if not (_is_bubble_free(wish.priority) if is_bubble else _is_banner_free(wish.priority)):
			return Answer.WAITS if wish.is_patient else Answer.GIVES_UP
		if _speak(line.id, CommsLines.CREW, crew.id, wish.priority, is_bubble):
			return Answer.SAID
		had_no_room = true
	return Answer.WAITS if had_no_room else Answer.GIVES_UP


## Tally speaks, and a crew answers a little later.
func _say_banter(wish: Wish) -> Answer:
	if joke_percent.call() == 0 or _now < _banter_free or not _is_banner_free(wish.priority):
		return Answer.GIVES_UP
	var crews := _speakers(wish).filter(func(crew: Dictionary) -> bool: return crew.health > 0)
	if crews.is_empty():
		return Answer.GIVES_UP
	if not _speak(wish.line.tally, CommsLines.TALLY, 0, wish.priority, false):
		return Answer.WAITS
	_climb(wish.topic)
	_banter_free = _now + _pause_of("banter_seconds")
	_reply = {"line": wish.line.crew, "crew": crews[0].id, "at": _now + _between("reply_seconds")}
	return Answer.SAID


## Another crew answers if the first one went down. If nobody can, nobody does.
func _give_reply() -> void:
	var crews := _standing()
	if crews.is_empty() or _now > _reply.at + WAIT_TO_REPLY:
		_reply = {}
		return
	var crew: int = crews[0].id
	if crews.any(func(other: Dictionary) -> bool: return other.id == _reply.crew):
		crew = _reply.crew
	if _speak(_reply.line, CommsLines.CREW, crew, 1, false):
		_reply = {}


## Says a line if there is room for it. Nothing is used up if there is not.
func _speak(id: String, speaker: String, crew: int, priority: int, is_bubble: bool) -> bool:
	var line := {"id": id, "speaker": speaker, "crew": crew, "text": tr(id), "priority": priority,
			"bubble": is_bubble, "banner": not is_bubble}
	if can_show.is_valid() and not can_show.call(line):
		return false
	_lines.remember(speaker, id)
	_last_said = _now
	if is_bubble:
		_bubble_free = _now + _pause_of("bubble_seconds")
	else:
		_banner_free = _now + _pause_of("banner_seconds")
		_banner_priority = priority
		if priority == CRITICAL:
			_reply = {}
	line_said.emit(line)
	return true


## After the last step the ladder starts again.
func _climb(topic: String) -> void:
	var ladder := _lines.ladder_for(topic)
	if not ladder.is_empty():
		_tiers[topic] = (_tiers.get(topic, 0) + 1) % ladder.tiers.size()


func _is_banner_free(priority: int) -> bool:
	return _now >= _banner_free or (priority == CRITICAL and _banner_priority != CRITICAL)


func _is_bubble_free(priority: int) -> bool:
	return _now >= _bubble_free or priority == CRITICAL


## Who can speak of this, the best first: the crew it is about, or else whoever is nearest.
func _speakers(wish: Wish) -> Array[Dictionary]:
	var about: Variant = wish.event.get("crew")
	if about != null:
		for crew: Dictionary in _all_crews():
			if crew.id == about and (crew.health > 0 or wish.event.type in OWN_HARM):
				return [crew]
	var crews := _standing()
	if crews.is_empty():
		return crews
	if wish.event.has("x"):
		crews.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
			return _distance(a, wish.event) < _distance(b, wish.event))
		return crews
	# Not always the same one.
	var first := wish.number % crews.size()
	return crews.slice(first) + crews.slice(0, first)


func _standing() -> Array[Dictionary]:
	var standing: Array[Dictionary] = []
	standing.assign(_all_crews().filter(func(crew: Dictionary) -> bool: return crew.health > 0))
	return standing


func _all_crews() -> Array:
	if not _crews_are_known:
		_crews = _sim.snapshot().crews
		_crews_are_known = true
	return _crews


static func _is_near(crew: Dictionary, event: Dictionary) -> bool:
	return event.has("x") and _distance(crew, event) <= NEARBY


static func _distance(crew: Dictionary, event: Dictionary) -> float:
	return Vector2(crew.x - event.x, crew.y - event.y).length()


## Lines about this kind of land, and no others.
func _own_lines(event: String, speaker: String, biome: String) -> Array[Dictionary]:
	return _lines.lines_for(speaker, event, biome).filter(func(line: Dictionary) -> bool: return line.get("biome") != null)


## Whether everything that a line needs is so. `crew_nearby` depends on who speaks.
static func _meets(line: Dictionary, facts: Dictionary) -> bool:
	return _needs_of(line).all(func(need: String) -> bool: return need == "crew_nearby" or facts.get(need, false))


static func _needs(line: Dictionary, need: String) -> bool:
	return need in _needs_of(line)


static func _needs_of(line: Dictionary) -> Array:
	var needs: Variant = line.get("needs")
	return needs if needs is Array else []


static func _number_or(value: Variant, other: float) -> float:
	return other if value == null else float(value)


func _between(setting: String) -> float:
	return random.randf_range(_pace[setting][0], _pace[setting][1])


## The same for a rest, which a player can make twice as long.
func _pause_of(setting: String) -> float:
	return _between(setting) * (2.0 if CommsSection.chatter() == CommsSection.REDUCED else 1.0)


func _silence() -> void:
	_wishes.clear()
	_reply = {}
	_banner_priority = 4
	silenced.emit()
