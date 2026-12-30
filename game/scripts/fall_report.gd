class_name FallReport
## Collects what one fall did, and says why, so that players can explain their losses.

const SIZES: Dictionary[int, String] = {1: "small", 2: "medium", 3: "large"}
const WHY: Dictionary[String, String] = {
	"none": "no shield reached that far",
	"broken": "the shield there was already broken",
	"setting_up": "the shield there was still setting up",
	"failed": "the slag broke the shield there",
}

var _lines: Array[String] = []
## The lines that are about the pad.
var _pad_lines: Array[String] = []
var _fall := 1
## For each fall that hurt the pad in this run: the health it lost, and every reason.
var _pad_losses: Dictionary[int, Dictionary] = {}
## What shields saved. A name appears once however often it was saved.
var _saved: Array[String] = []
## Names of the crews that were safe at the pad.
var _sheltered: Array[String] = []
var _stopped := 0


func start_run() -> void:
	start_fall(1)
	_pad_losses.clear()


## Forgets the last fall, but not what the pad has lost in the run.
func start_fall(fall: int) -> void:
	_fall = fall
	_lines.clear()
	_pad_lines.clear()
	_saved.clear()
	_sheltered.clear()
	_stopped = 0


## `crew_names` gives the name for each crew's id.
func add(event: Dictionary, crew_names: Dictionary) -> void:
	match event.type:
		"shield_held":
			_stopped += 1
		"pad_saved":
			_add_once(_saved, "the pad")
		"crew_saved":
			_add_once(_sheltered if event.reason == "shelter" else _saved, crew_names.get(event.crew, "a crew"))
		"shield_failed":
			_lines.append("A shield broke under %s slag." % _size(event))
		"pad_damaged":
			_pad_lines.append("The pad lost %d health to %s slag: %s." % [event.damage, _size(event), _why(event)])
			_lines.append(_pad_lines[-1])
			var loss: Dictionary = _pad_losses.get_or_add(_fall, {"damage": 0, "reasons": []})
			loss.damage += event.damage
			if _why(event) not in loss.reasons:
				loss.reasons.append(_why(event))
		"crew_hurt":
			var crew: String = crew_names.get(event.crew, "A crew")
			var result := "was knocked out by" if event.health == 0 else "lost %d health to" % event.damage
			_lines.append("%s %s %s slag: %s." % [crew, result, _size(event), _why(event)])


func summary() -> String:
	if _lines.is_empty():
		return "no losses"
	return "1 loss" if _lines.size() == 1 else "%d losses" % _lines.size()


func text() -> String:
	var all := _lines.duplicate()
	if all.is_empty():
		all.append("Nothing was hurt or broken.")
	if _stopped == 1:
		all.append("Shields stopped 1 piece of slag.")
	elif _stopped > 1:
		all.append("Shields stopped %d pieces of slag." % _stopped)
	if not _saved.is_empty():
		all.append("Shields saved %s." % " and ".join(_saved))
	if not _sheltered.is_empty():
		all.append("Sheltering saved %s." % " and ".join(_sheltered))
	return "\n".join(all)


## What hurt the pad in the whole run, and whatever else the last fall did.
func run_text() -> String:
	var all: Array[String] = []
	for fall in _pad_losses:
		var loss := _pad_losses[fall]
		all.append("Fall %d took %d health from the pad: %s." % [fall, loss.damage, ", and ".join(loss.reasons)])
	if all.is_empty():
		all.append("The pad was never hurt.")
	for line in _lines:
		if line not in _pad_lines:
			all.append(line)
	return "\n".join(all)


func _add_once(names: Array[String], what: String) -> void:
	if what not in names:
		names.append(what)


func _size(event: Dictionary) -> String:
	return SIZES.get(int(event.size), "huge")


func _why(event: Dictionary) -> String:
	return WHY.get(event.cover, "nothing stopped it")
