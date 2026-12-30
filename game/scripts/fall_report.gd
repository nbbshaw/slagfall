class_name FallReport
## Collects what one fall did, and says why, so that players can explain their losses.

const SIZES: Dictionary[int, String] = {1: "small", 2: "medium", 3: "large"}
const WHY: Dictionary[String, String] = {
	"none": "no shield reached that far",
	"down": "the shield there was not working",
	"failed": "the slag broke the shield there",
}

var _lines: Array[String] = []
var _stopped := 0


func clear() -> void:
	_lines.clear()
	_stopped = 0


## `crew_names` gives the name for each crew's id.
func add(event: Dictionary, crew_names: Dictionary) -> void:
	match event.type:
		"shield_held":
			_stopped += 1
		"pad_damaged":
			_lines.append("The pad lost %d health to %s slag: %s." % [event.damage, _size(event), _why(event)])
		"crew_hurt":
			var crew: String = crew_names.get(event.crew, "A crew")
			var result := "was knocked out by" if event.health == 0 else "lost %d health to" % event.damage
			_lines.append("%s %s %s slag: %s." % [crew, result, _size(event), _why(event)])


func text() -> String:
	var all := _lines.duplicate()
	if all.is_empty():
		all.append("Nothing was hurt.")
	if _stopped == 1:
		all.append("Shields stopped 1 piece of slag.")
	elif _stopped > 1:
		all.append("Shields stopped %d pieces of slag." % _stopped)
	return "\n".join(all)


func _size(event: Dictionary) -> String:
	return SIZES.get(int(event.size), "huge")


func _why(event: Dictionary) -> String:
	return WHY.get(event.shield, "nothing stopped it")
