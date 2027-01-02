class_name VentsFeature
extends RegionFeature
## Vents: places far from the outpost that are on the map from the start. After each fall one of
## them opens with rare metal for a short time, and nobody knows before which.

## How far its two rings reach, in metres.
const INNER := 2.5
const OUTER := 6.0
const LINE := 1.0
## How high its words stand, in metres.
const HEIGHT := 4.0
## How far above that they stand on the screen, in the label's own pixels, so that the rings show.
const ABOVE := 70.0
## How much of it a tap finds, in metres.
const TALL := 2.0

var _snapshot := {}
var _steps_per_second := 1
var _marks: Array[Node3D] = []
var _labels: Array[MapLabel] = []
## Which mark is drawn as open, or -1.
var _open := -1


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("vents")


func clear() -> void:
	_snapshot = {}
	_steps_per_second = 1
	_open = -1
	for mark in _marks:
		mark.queue_free()
	_marks.clear()
	_labels.clear()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	var open := _find_open()
	if _marks.is_empty() or open != _open:
		_open = open
		_draw_marks()
	for index in _labels.size():
		_labels[index].text = VentWords.on_map(snapshot, index == open, steps_per_second)


func labels() -> Array[MapLabel]:
	return _labels


## The open one is a pile, which can be chosen as every pile.
func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	var open := VentWords.pile(snapshot)
	for index: int in snapshot.vents.places.size():
		var place: Dictionary = snapshot.vents.places[index]
		if open.is_empty() or open.x != place.x or open.y != place.y:
			found.append({"kind": "vent", "id": index + 1, "x": place.x, "y": place.y, "width": OUTER, "height": TALL,
					"text": VentWords.closed(snapshot)})
	return found


## A crew may wait at a closed one.
func pick(target: Dictionary, crew: int) -> bool:
	if crew != 0:
		return false
	notice_wanted.emit(VentWords.closed(_snapshot))
	return true


func show_event(event: Dictionary) -> void:
	match event.type:
		"vents_stir":
			news_wanted.emit(_with_truck(tr("vents.stir").format({"rare": event.rare_metal})))
		"vent_opened":
			var seconds := ceili(float(event.closes_at_step - event.step) / sim.steps_per_second())
			var words := tr("vents.opened").format({"seconds": seconds})
			news_wanted.emit(words + " " + MapTargets.new().where(event.x, event.y, _snapshot.pad))


func _with_truck(words: String) -> String:
	return words + " " + tr("vents.truck") if _snapshot.has("trucks") else words


func _find_open() -> int:
	var open := VentWords.pile(_snapshot)
	for index: int in _snapshot.vents.places.size():
		var place: Dictionary = _snapshot.vents.places[index]
		if not open.is_empty() and open.x == place.x and open.y == place.y:
			return index
	return -1


func _draw_marks() -> void:
	for mark in _marks:
		mark.queue_free()
	_marks.clear()
	_labels.clear()
	for index: int in _snapshot.vents.places.size():
		var place: Dictionary = _snapshot.vents.places[index]
		var colour := Palette.LAMP if index == _open else Palette.HULL_LIGHT
		var mark := Node3D.new()
		mark.position = Ground.to_world(place.x, place.y)
		# One ring for a closed vent and two for an open one, so that colour is not all that tells.
		mark.add_child(LandMarking.ring(OUTER - LINE, OUTER, colour))
		if index == _open:
			mark.add_child(LandMarking.ring(OUTER + INNER - LINE, OUTER + INNER, colour))
		else:
			mark.add_child(LandMarking.ring(INNER - LINE, INNER, colour))
		var label := MapLabel.new("", HEIGHT)
		label.home.y = ABOVE
		mark.add_child(label)
		add_child(mark)
		_marks.append(mark)
		_labels.append(label)
