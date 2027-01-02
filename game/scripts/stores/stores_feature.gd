class_name StoresFeature
extends RegionFeature
## The list of everything that is stored. It opens with a press on the stores at the top,
## or with a key.

var _panel := PanelContainer.new()
var _title := Label.new()
var _list := Label.new()
var _close := new_button("CloseStores", "stores.close")
var _snapshot := {}


func _init() -> void:
	_panel.name = "StoresPanel"
	_panel.hide()
	var rows := VBoxContainer.new()
	var top := HBoxContainer.new()
	_title.text = "stores.title"
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_close.custom_minimum_size = Vector2(72.0, 48.0)
	_close.show()
	_close.pressed.connect(_panel.hide)
	_list.name = "StoresList"
	_list.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_panel.add_child(rows)
	rows.add_child(top)
	rows.add_child(_list)
	top.add_child(_title)
	top.add_child(_close)


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	if _panel.is_inside_tree():
		var room := SafeArea.room(_panel).x - _panel.get_theme_stylebox(&"panel").get_minimum_size().x
		_list.custom_minimum_size.x = minf(280.0 * TextSize.factor, room)


func _shortcut_input(event: InputEvent) -> void:
	if _panel.is_visible_in_tree() and event.is_action_pressed(&"cancel"):
		_panel.hide()
		get_viewport().set_input_as_handled()


func top_panel() -> Control:
	return _panel


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("chains")


func clear() -> void:
	_snapshot = {}
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	if _panel.visible:
		_show_list()


## In a warning the map counts more.
func show_event(event: Dictionary) -> void:
	if event.type == "phase_started" and event.phase == "warning":
		_panel.hide()


## Opens the list, or closes it. Returns false if this run stores nothing, and then does nothing.
func toggle() -> bool:
	if _snapshot.is_empty() or not is_on(_snapshot):
		return false
	_panel.visible = not _panel.visible
	if _panel.visible:
		fit_text()
		_show_list()
	return true


func _show_list() -> void:
	var lines := StoreWords.lines(_snapshot)
	# Large text leaves this out of the workshop's panel, so here is where it can always be read.
	var powder := ChargeWords.what_for(_snapshot)
	if not powder.is_empty():
		lines.append(powder)
	lines.append(tr("screen.rare_metal"))
	var words := "\n".join(lines)
	if _list.text != words:
		_list.text = words
