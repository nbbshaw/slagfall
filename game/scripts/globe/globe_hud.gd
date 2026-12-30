class_name GlobeHud
extends CanvasLayer
## The panel, the buttons and the list of regions over the globe. Shows what it is told and
## reports presses.

signal region_pressed(region: int)
signal enter_pressed
signal leave_pressed
signal closer_pressed
signal further_pressed

const KINDS: Array[String] = [
	"globe.kind.glass_desert", "globe.kind.slag_sea", "globe.kind.fungus_forest", "globe.kind.polar_ice",
	"globe.kind.canyon", "globe.kind.megastructure", "globe.kind.caves",
]

## How many names planets.csv has. Another number would rename the planets that people know.
const NAMES := 24

@onready var _title: Label = %Title
@onready var _about: Label = %About
@onready var _status: Label = %Status
@onready var _list: Control = %List
@onready var _regions: Container = %Regions
@onready var _show_list: Button = %ShowList
@onready var _enter: Button = %Enter
@onready var _leave: Button = %Leave
@onready var _closer: Button = %Closer
@onready var _further: Button = %Further

var _facts := {}
var _chosen := -1
var _rows: Dictionary[int, Button] = {}


func _ready() -> void:
	_show_list.toggled.connect(func(open: bool) -> void: _list.visible = open)
	_enter.pressed.connect(enter_pressed.emit)
	_leave.pressed.connect(leave_pressed.emit)
	_closer.pressed.connect(closer_pressed.emit)
	_further.pressed.connect(further_pressed.emit)
	show_planet({})


## The key of a planet's name. Planet 1 has the first name, planet 25 has it again.
static func name_key(planet_seed: String) -> String:
	return "planets.name.%d" % (posmod(planet_seed.to_int() - 1, NAMES) + 1)


## Describes a planet from PlanetLink's facts, or none if they are empty.
func show_planet(facts: Dictionary) -> void:
	_facts = facts
	_rows.clear()
	for row in _regions.get_children():
		row.queue_free()
	if not facts.is_empty():
		_fill_list()
	show_region(-1)
	show_place(true)


func show_region(region: int) -> void:
	_chosen = region
	for index in _rows:
		_rows[index].set_pressed_no_signal(index == region)
	_title.visible = not _facts.is_empty()
	_about.visible = not _facts.is_empty()
	if _facts.is_empty():
		return
	if region < 0:
		var count: int = _facts.regions.size()
		_title.text = tr(name_key(_facts.seed))
		# The number always goes with the name, because many planets share a name.
		_about.text = tr("globe.planet").format({"seed": _facts.seed}) + "\n" + tr("globe.choose").format({"count": count})
		return
	var near: Array = _facts.regions[region].neighbours
	_title.text = _region_name(region)
	_about.text = tr("globe.neighbours").format({
		"first": near[0] + 1, "second": near[1] + 1, "third": near[2] + 1, "fourth": near[3] + 1,
	})
	if region == _facts.landing_region:
		_about.text += "\n" + tr("globe.first_landing")


## Shows the buttons for the globe, or for a region's map.
func show_place(on_globe: bool) -> void:
	_enter.visible = on_globe
	_enter.disabled = _chosen < 0
	_leave.visible = not on_globe
	_show_list.visible = on_globe
	_list.visible = on_globe and _show_list.button_pressed
	for button: Button in [_closer, _further, _show_list]:
		button.disabled = _facts.is_empty()


## Shows a line about what is going on, from a key in globe.csv, or nothing.
func show_status(key: String) -> void:
	_status.text = tr(key) if not key.is_empty() else ""
	_status.visible = not key.is_empty()


func _fill_list() -> void:
	var of_kind: Dictionary[int, Array] = {}
	for region: Dictionary in _facts.regions:
		of_kind.get_or_add(region.kind, []).append(region.index)
	var kinds := of_kind.keys()
	kinds.sort()
	for kind: int in kinds:
		var heading := Label.new()
		heading.text = tr("globe.kind_count").format({"kind": _kind_name(kind), "count": of_kind[kind].size()})
		heading.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_regions.add_child(heading)
		for region: int in of_kind[kind]:
			var row := Button.new()
			row.text = _region_name(region)
			row.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			row.toggle_mode = true
			row.custom_minimum_size = Vector2(0, 48)
			row.focus_mode = Control.FOCUS_ACCESSIBILITY
			row.theme_type_variation = &"ChoiceButton"
			row.pressed.connect(region_pressed.emit.bind(region))
			_regions.add_child(row)
			_rows[region] = row


func _region_name(region: int) -> String:
	return tr("globe.region").format({"number": region + 1, "kind": _kind_name(_facts.regions[region].kind)})


func _kind_name(kind: int) -> String:
	return tr(KINDS[kind] if kind < KINDS.size() else "globe.kind.unknown")
