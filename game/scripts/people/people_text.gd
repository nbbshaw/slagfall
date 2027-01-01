class_name PeopleText
## Puts words to the people in the crews. The simulation gives numbers in the lists of people.csv.

## What a person can remember. Others may come, with blanks this does not know, and are left out.
const MOMENTS: Array[String] = ["hit", "down", "carried", "carried_other", "lost_someone", "joined"]


static func full_name(person: Dictionary) -> String:
	return _say("name").format({"given": given_name(person), "family": _say("family.%d" % person.family_name)})


static func given_name(person: Dictionary) -> String:
	return _say("given.%d" % person.given_name)


static func name_and_job(person: Dictionary) -> String:
	return _say("line").format({"name": full_name(person), "job": _say("job.%d" % person.job)})


## Why someone came, what they always do and what has happened to them, one on each line.
## `crew_names` holds the names of crews by their id.
static func story(person: Dictionary, crew_names := {}) -> String:
	var lines: Array[String] = [_say("reason.%d" % person.reason), _say("habit.%d" % person.habit)]
	for moment: Dictionary in person.moments:
		if moment.type in MOMENTS:
			lines.append(_say("moment." + moment.type).format({"fall": moment.fall,
					"crew": crew_names.get(moment.get("crew", person.crew), ""),
					"name": full_name(moment) if moment.has("given_name") else ""}))
	if person.hurt_worst:
		lines.append(hurt(full_name(person), true))
	return "\n".join(lines)


## Names who was hurt worst when slag hit a crew.
static func hurt(name: String, down: bool) -> String:
	return _say("report.down" if down else "report.hit").format({"name": name})


static func _say(key: String) -> String:
	return TranslationServer.translate("people." + key)
