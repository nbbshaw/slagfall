class_name StoryLines
extends RefCounted
## Chooses which line to say, from the rules in a file such as res://text/voices.json.
##
## Never touches the simulation, so its choices cannot change a run.

const FILE := "res://text/voices.json"

var enabled := false
## Gives how many of a hundred reports may joke. Tests replace it.
var joke_percent: Callable = JokeSection.percent

var _pools: Array = []
## The lines already said from each pool, newest last. Starts again once all have been said.
var _said: Dictionary[int, Array] = {}
## The fall in which each pool last spoke in this run.
var _spoke_in: Dictionary[int, int] = {}
var _random := RandomNumberGenerator.new()
var _blank := RegEx.create_from_string("\\{(\\w+)\\}")


func _init(rules: Dictionary) -> void:
	enabled = rules.get("enabled", false)
	_pools = rules.get("pools", [])


static func from_file(path := FILE) -> StoryLines:
	var rules: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if rules is not Dictionary:
		push_error("Cannot read the story lines in " + path)
		rules = {}
	return StoryLines.new(rules)


## Loads the words in every language that has been translated.
static func load_words(folder := "res://text") -> void:
	for name in ResourceLoader.list_directory(folder):
		if name.begins_with("voices.") and name.ends_with(".translation"):
			TranslationServer.add_translation(load(folder.path_join(name)))


func start_run() -> void:
	_spoke_in.clear()


## Picks a line for the most important of `moments`, which has the lowest rank. A tie goes
## to the first in the file. Returns its `key` and `blanks`, or nothing when no line fits.
##
## A pool with `rest_falls` stays silent for that many falls after it speaks. Nothing less
## important takes its place, so that a player is not told something in every fall.
##
## A pool whose lines joke has a `plain` line with the same facts, for when jokes are turned down.
func pick(moments: Array[Dictionary], fall: int) -> Dictionary:
	var best := -1
	var best_moment := {}
	var best_lines: Array = []
	for index in _pools.size():
		var pool: Dictionary = _pools[index]
		if best >= 0 and pool.rank >= _pools[best].rank:
			continue
		if (pool.get("once_per_run", false) and index in _spoke_in) or fall < pool.get("from_fall", 1):
			continue
		for moment in moments:
			if not _fits(pool, moment):
				continue
			var lines: Array = pool.lines.filter(_can_fill.bind(moment.blanks))
			if not lines.is_empty():
				best = index
				best_moment = moment
				best_lines = lines
				break
	if best < 0:
		return {}
	var rest: int = _pools[best].get("rest_falls", 0)
	if rest > 0 and best in _spoke_in and fall - _spoke_in[best] <= rest:
		return {}
	_spoke_in[best] = fall
	if _pools[best].has("plain") and not may_joke(fall, joke_percent.call()):
		return {"key": _pools[best].plain, "blanks": best_moment.blanks}
	return {"key": _next_line(best, best_lines), "blanks": best_moment.blanks}


## Whether Tally may joke about this fall. Goes by its number, so a saved run that is opened
## again tells the same fall in the same tone. 37 spreads the plain ones out.
static func may_joke(fall: int, percent: int) -> bool:
	return fall * 37 % 100 < percent


static func words(line: Dictionary) -> String:
	return str(TranslationServer.translate(line.key)).format(line.blanks) if not line.is_empty() else ""


func _fits(pool: Dictionary, moment: Dictionary) -> bool:
	if pool.speaker != moment.speaker or pool.event != moment.event:
		return false
	var when: Dictionary = pool.get("when", {})
	return when.keys().all(func(fact: String) -> bool: return moment.facts.get(fact) == when[fact])


## False when a line needs a name or number that nobody knows, so that it is never shown half filled.
func _can_fill(key: String, blanks: Dictionary) -> bool:
	return _blank.search_all(TranslationServer.translate(key)).all(
			func(found: RegExMatch) -> bool: return found.get_string(1) in blanks)


func _next_line(pool: int, lines: Array) -> String:
	var said: Array = _said.get_or_add(pool, [])
	var fresh := lines.filter(func(key: String) -> bool: return key not in said)
	if fresh.is_empty():
		var last: String = said.back()
		said.clear()
		fresh = lines.filter(func(key: String) -> bool: return key != last or lines.size() == 1)
	var key: String = fresh[_random.randi_range(0, fresh.size() - 1)]
	said.append(key)
	return key
