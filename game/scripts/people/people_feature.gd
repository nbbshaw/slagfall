class_name PeopleFeature
extends RegionFeature
## The named people in the crews: a panel about the crew that is chosen, and who was hurt worst
## in the fall report.

const PANEL := preload("res://scenes/people/crew_panel.tscn")

var _panel: CrewPanel
var _people: Array = []
var _crew_names := {}
## For each crew that slag hurt in this fall, who took it worst and whether the crew went down.
var _hurt := {}
var _wave_is_here := false


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("people")


func clear() -> void:
	_people = []
	_hurt = {}
	_wave_is_here = false
	_panel.show_crew("", [], false)


func top_panel() -> Control:
	_panel = PANEL.instantiate()
	_panel.hide()
	return _panel


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_people = snapshot.people
	_wave_is_here = snapshot.get("waves", {}).get("here") != null
	for crew: Dictionary in snapshot.crews:
		_crew_names[crew.id] = crew.name
	_panel.crew_names = _crew_names


func show_choice(crew: int, _thing: int, _placing: bool) -> void:
	_panel.show_crew(_crew_names.get(crew, ""), _people.filter(func(person: Dictionary) -> bool: return person.crew == crew), _wave_is_here)


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_hurt = {}
		"person_hurt":
			# A second hit in the same fall names the same person, so the last one says it all.
			_hurt[event.crew] = {"person": event.person, "down": event.down}


func report(whole_run: bool) -> String:
	# A whole run would be a long list of names.
	if whole_run:
		return ""
	var lines: Array[String] = []
	for person: Dictionary in _people:
		if _hurt.has(person.crew) and _hurt[person.crew].person == person.id:
			var line := PeopleText.hurt(PeopleText.full_name(person), _hurt[person.crew].down)
			lines.append(tr("people.report.crew").format({"crew": _crew_names[person.crew], "line": line}))
	return "\n".join(lines)
