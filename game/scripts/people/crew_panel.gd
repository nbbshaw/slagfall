class_name CrewPanel
extends PanelContainer
## Shows the three people in the crew that is chosen. Hidden while people are off.

## On screens smaller than this either way, it starts as one line, to leave the map in view, and
## is hidden while enemies are here.
const SMALL_SCREEN := 500.0
const WIDTH := 280.0

## The names of all crews by their id, for what people remember.
var crew_names := {}

var _crew_name := ""
## The people in the chosen crew, as the snapshot gives them.
var _people: Array = []
var _wave_is_here := false

@onready var _title: Label = %CrewTitle
@onready var _details: Button = %CrewDetails
@onready var _list: Container = %CrewPeople


func _ready() -> void:
	_details.toggled.connect(func(_on: bool) -> void: _show())
	get_viewport().size_changed.connect(_show)
	add_to_group(TextSize.GROUP)
	_show()


## `people` is empty while no crew is chosen.
func show_crew(crew_name: String, people: Array, wave_is_here: bool) -> void:
	# This is called on every step, and people seldom change.
	if people == _people and wave_is_here == _wave_is_here:
		return
	_people = people
	_wave_is_here = wave_is_here
	_crew_name = crew_name
	_show()


func fit_text() -> void:
	_show()


func _show() -> void:
	if not is_node_ready():
		return
	var room := get_viewport().get_visible_rect().size
	var small := minf(room.x, room.y) < SMALL_SCREEN
	visible = not _people.is_empty() and not (small and _wave_is_here)
	if not visible:
		return
	custom_minimum_size.x = minf(WIDTH * TextSize.factor, SafeArea.room(self).x)
	var whole := _details.button_pressed
	var given := _people.map(PeopleText.given_name)
	_title.text = tr("people.list").join(given) if small and not whole else _crew_name
	_title.theme_type_variation = &"" if small and not whole else &"TitleLabel"
	_list.visible = whole or not small
	while _list.get_child_count() < 2 * _people.size():
		_list.add_child(_new_label(&""))
		_list.add_child(_new_label(&"SmallLabel"))
	for index in _list.get_child_count() / 2:
		var line: Label = _list.get_child(2 * index)
		var story: Label = _list.get_child(2 * index + 1)
		line.visible = index < _people.size()
		story.visible = line.visible and whole
		if line.visible:
			line.text = PeopleText.name_and_job(_people[index])
			story.text = PeopleText.story(_people[index], crew_names)


func _new_label(type: StringName) -> Label:
	var label := Label.new()
	label.theme_type_variation = type
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label
