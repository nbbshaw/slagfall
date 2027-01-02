class_name TallyProgress
## What Tally keeps from run to run: the upgrades, the pick that waits, and the danger that the
## player may choose. Talks to `SlagfallProgress` in the Rust library, as SimLink does to the
## simulation. "Between runs" in crates/sim/FORMATS.md describes it. Holds no game rules.

const CLASS := &"SlagfallProgress"
const RULES := "res://data/lasting.json"
const SECTION := "lasting"
const DANGER := "danger"
## Presses this soon after a page shows belong to the button that was there before, in milliseconds.
const TOO_SOON := 500

## Tests keep theirs somewhere else, and replace the Rust class with a stand-in.
static var path := "user://progress.save"
static var make := func() -> Object:
	return ClassDB.instantiate(CLASS) if ClassDB.class_exists(CLASS) else null

## What was wrong with the file as it was opened, such as `damaged`, or nothing.
static var problem := ""

## The only one in the whole game. A second would undo what this one wrote.
static var _kept: Object


## Whether runs bring upgrades. Also false while the file cannot be used.
static func is_on() -> bool:
	return not view().is_empty()


## See `view` in crates/sim/FORMATS.md. Empty while lasting upgrades are off.
static func view() -> Dictionary:
	return _open().view() if _open() != null else {}


## For starting a run with what the player has.
static func kept() -> Object:
	return _open()


## Counts a run that is over, or that the player gives up now. A run never counts twice. Returns
## what went wrong, or nothing.
static func count(sim: Object) -> String:
	return _open().count_run(sim) if is_on() else ""


## Returns what went wrong, or nothing. Then the pick is in the file.
static func pick(upgrade: String) -> String:
	return _open().pick(upgrade) if _open() != null else "no_pick_waiting"


static func has_pick() -> bool:
	return view().get("offer") != null


## Whether there is anything to see on the page about the upgrades.
static func has_any() -> bool:
	return is_on() and (has_pick() or not view().upgrades.is_empty())


## The danger of the next run: what the player chose last, as far as it is still allowed.
static func danger() -> int:
	return clampi(Settings.read(SECTION, DANGER, 0), 0, view().get("most_danger", 0))


static func choose_danger(value: int) -> void:
	Settings.write(SECTION, DANGER, clampi(value, 0, view().get("most_danger", 0)))


## The numbers in game/data, for words that name them.
static func rules() -> Dictionary:
	return JSON.parse_string(FileAccess.get_file_as_string(RULES))


## Forgets what was read, so that the file is opened again.
static func close() -> void:
	_kept = null
	problem = ""


static func _open() -> Object:
	if _kept == null:
		_kept = make.call()
		if _kept != null:
			problem = _kept.open(path)
			# The library's objects have to be gone before the library is.
			var root := (Engine.get_main_loop() as SceneTree).root
			if not root.tree_exiting.is_connected(close):
				root.tree_exiting.connect(close)
	return _kept
