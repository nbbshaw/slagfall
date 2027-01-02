class_name LastingWords
## Puts words to Tally's lasting upgrades. They are in game/text/lasting.csv.

const LOST_LINES := 3
const OTHER_LINES := 2
## What these did is a number that changes the sentence.
const COUNTED: Array[String] = ["lost_property", "checked_twice"]
## Causes that are no loss of the outpost.
const NOT_LOST: Array[String] = ["won", "given_up", "not_secured"]


static func title(upgrade: String) -> String:
	return say(upgrade)


## What an upgrade does, in the version the player has or is offered.
static func about(upgrade: String, version: int, rules: Dictionary) -> String:
	var versions: Array = rules.get(upgrade, [])
	var numbers: Dictionary = versions[clampi(version, 1, versions.size()) - 1] if not versions.is_empty() else {}
	return say(upgrade + ".about").format({"fall": int(numbers.get("gone_after_fall", 0)),
			"percent": int(numbers.get("work_percent", 0))})


## What ended the run. A newer build of the game may know causes that this one does not.
static func cause(value: Variant) -> String:
	var key := "cause.%s" % value
	return say(key) if has(key) else say("cause.unknown")


## Tally's line above the choices. Which one it is goes by what was picked before, so that
## opening the page again says the same.
static func ask(value: Variant, picks: int) -> String:
	var lost: bool = value != null and value not in NOT_LOST
	var group := "ask.lost." if lost else "ask.other."
	if not StoryLines.may_joke(picks + 1, JokeSection.percent()):
		return say(group + "plain")
	return say(group + str(picks % (LOST_LINES if lost else OTHER_LINES) + 1))


static func picked(upgrade: String, picks: int) -> String:
	var key := upgrade + ".picked"
	return say(key if has(key) and StoryLines.may_joke(picks, JokeSection.percent()) else "picked")


## What a danger adds to a run. `adds` has the same fields here and in the snapshot of a run.
static func danger_adds(adds: Dictionary) -> String:
	var words := say("danger.adds").format({"waves": adds.waves_percent, "rare": adds.rare_metal_percent})
	if adds.slag > 0:
		words += " " + count("danger.slag", adds.slag)
	return words


## The words of a button that starts a run, with the danger of that run if it has any.
static func start_button(words: String) -> String:
	var danger := TallyProgress.danger()
	if danger == 0:
		return words
	return say("start.danger").format({"start": words, "danger": say("danger").format({"danger": danger})})


## The names of some trainings, or nothing if they have none. Their words are in trainings.csv.
static func trainings(names: Array) -> String:
	var known: Array[String] = []
	for training: String in names:
		var key := "trainings.name." + training
		var words: String = TranslationServer.translate(key)
		if words != key:
			known.append(words)
	return ", ".join(known)


## Puts the names into a sentence, or gives nothing without them.
static func with_trainings(key: String, names: Array) -> String:
	var known := trainings(names)
	return "" if known.is_empty() else say(key).format({"training": known})


## One line for each upgrade that did something in this run.
static func did(snapshot: Dictionary) -> Array[String]:
	var lasting: Dictionary = snapshot.lasting
	var lines: Array[String] = []
	var counts: Dictionary = lasting.get("did", {})
	for upgrade: String in counts:
		var number: int = counts[upgrade]
		if number == 0 or not has("did." + upgrade):
			continue
		match upgrade:
			"familiar_face":
				lines.append(_did_familiar_face(snapshot, number))
			"handover_notes":
				lines.append(with_trainings("did." + upgrade, lasting.passed_on))
			_:
				lines.append(count("did." + upgrade, number) if upgrade in COUNTED else say("did." + upgrade))
	return lines.filter(func(line: String) -> bool: return not line.is_empty())


## Nothing once that person is gone.
static func _did_familiar_face(snapshot: Dictionary, number: int) -> String:
	var face: Variant = snapshot.lasting.familiar_face
	if face == null:
		return ""
	for person: Dictionary in snapshot.get("people", []):
		if person.id == face.person:
			for crew: Dictionary in snapshot.crews:
				if crew.id == face.crew:
					return say("did.familiar_face").format({"crew": crew.name, "name": PeopleText.full_name(person), "count": number})
	return ""


static func has(key: String) -> bool:
	return say(key) != "lasting." + key


static func say(key: String) -> String:
	return TranslationServer.translate("lasting." + key)


static func count(key: String, number: int) -> String:
	return str(TranslationServer.translate_plural("lasting." + key, "lasting.%s.many" % key, number)).format({"count": number})
