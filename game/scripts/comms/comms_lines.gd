class_name CommsLines
extends RefCounted
## What Tally and the crews can say during a run, from res://text/comms.json, and which of it
## comes next. The words are in comms.csv. Never touches the simulation, so its choices cannot
## change a run.

const FILE := "res://text/comms.json"
const TALLY := "tally"
const CREW := "crew"
const ANYONE := "any"

## How many of a hundred lines are about this kind of land, where others would do too.
var biome_percent := 40
## How many lines each speaker remembers, so as not to repeat them.
var remembered := 25
var random := RandomNumberGenerator.new()

var _rules: Dictionary
## Without those that wait for something the game does not have yet.
var _lines: Array[Dictionary] = []
var _by_id: Dictionary[String, Dictionary] = {}
## The ids of what each speaker said last, newest last.
var _said: Dictionary[String, Array] = {}


func _init(rules: Dictionary) -> void:
	_rules = rules
	for line: Dictionary in rules.get("lines", []):
		_by_id[line.id] = line
		if not _has(line, "waits_for"):
			_lines.append(line)


## How important a line is for this event. 0 is the most.
static func priority(line: Dictionary, event: String) -> int:
	return line.get("priorities", {}).get(event, line.priority)


## The file, or nothing while it is not there.
static func read_file(path := FILE) -> Dictionary:
	if not FileAccess.file_exists(path):
		return {}
	var rules: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if rules is not Dictionary:
		push_error("Cannot read " + path)
		return {}
	return rules


func forget() -> void:
	_said.clear()


## Every name that the file has for an event of the simulation. One event can have several.
static func names_of(event: Dictionary, events: Dictionary) -> Array[String]:
	var names: Array[String] = []
	for name: String in events:
		if (events[name] as Array).any(CommsLines.fits.bind(event)):
			names.append(name)
	return names


func names_for(event: Dictionary) -> Array[String]:
	return names_of(event, _rules.get("events", {}))


## Whether an event is what `rule` describes. A field that the event lacks never fits.
static func fits(rule: Dictionary, event: Dictionary) -> bool:
	if rule.type != event.type:
		return false
	for field: String in rule.get("if", {}):
		var wanted: Variant = rule["if"][field]
		var options: Array = wanted if wanted is Array else [wanted]
		if not event.has(field) or not options.any(func(option: Variant) -> bool: return _is_same(option, event[field])):
			return false
	for field: String in rule.get("at_least", {}):
		if not _is_number(event.get(field)) or event[field] < rule.at_least[field]:
			return false
	for field: String in rule.get("below", {}):
		if not _is_number(event.get(field)) or event[field] >= rule.below[field]:
			return false
	return true


func line(id: String) -> Dictionary:
	return _by_id.get(id, {})


## The lines of this speaker for an event, without those that only come by chance.
func lines_for(speaker: String, event: String, biome: String) -> Array[Dictionary]:
	return _find(speaker, event, biome).filter(func(line: Dictionary) -> bool: return not _has(line, "chance"))


## The rare ones, for which the player has to be lucky.
func rare_lines_for(speaker: String, event: String, biome: String) -> Array[Dictionary]:
	return _find(speaker, event, biome).filter(func(line: Dictionary) -> bool: return _has(line, "chance"))


func banter_for(event: String, biome: String) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for pair: Dictionary in _rules.get("banter", []):
		if event in pair.events and _is_at_home(pair, biome):
			found.append(pair)
	return found


func ladder_for(event: String) -> Dictionary:
	for ladder: Dictionary in _rules.get("ladders", []):
		if ladder.event == event:
			return ladder
	return {}


func compounds() -> Array:
	return _rules.get("compounds", [])


func milestones() -> Array:
	return _rules.get("milestones", [])


## Picks one of `options`, which may have a `biome` each. `id` is the field with the line that
## `speaker` says. What was said lately comes back only when everything was, the oldest first.
func pick(options: Array[Dictionary], speaker: String, id := "id") -> Dictionary:
	if options.is_empty():
		return {}
	var said: Array = _said.get(speaker, [])
	var fresh := options.filter(func(option: Dictionary) -> bool: return option[id] not in said)
	if fresh.is_empty():
		var oldest := options[0]
		for option in options:
			if said.rfind(option[id]) < said.rfind(oldest[id]):
				oldest = option
		return oldest
	var local := fresh.filter(_has.bind("biome"))
	var others := fresh.filter(func(option: Dictionary) -> bool: return not _has(option, "biome"))
	var from := others
	if others.is_empty() or (not local.is_empty() and rolls(biome_percent)):
		from = local
	return from[random.randi_range(0, from.size() - 1)]


func remember(speaker: String, id: String) -> void:
	var said: Array = _said.get_or_add(speaker, [])
	said.append(id)
	if said.size() > remembered:
		said.pop_front()


## Whether something happens that does so in `percent` of a hundred cases.
func rolls(percent: float) -> bool:
	return random.randf() * 100.0 < percent


func _find(speaker: String, event: String, biome: String) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for line in _lines:
		if line.speaker == speaker and event in line.events and _is_at_home(line, biome):
			found.append(line)
	return found


static func _is_at_home(option: Dictionary, biome: String) -> bool:
	return not _has(option, "biome") or option.biome == biome


static func _has(option: Dictionary, field: String) -> bool:
	return option.get(field) != null


static func _is_number(value: Variant) -> bool:
	return typeof(value) in [TYPE_INT, TYPE_FLOAT]


## JSON has no whole numbers, so 1.0 in the file is 1 in an event.
static func _is_same(a: Variant, b: Variant) -> bool:
	return a == b if _is_number(a) and _is_number(b) or typeof(a) == typeof(b) else false
