class_name RigRow
extends Control
## The buttons for guard rigs: one that shows them all, one for each rig, and "Select all rigs".
## The order bar decides where each of them stands.

signal rig_pressed(rig: int)
signal all_pressed
signal opened
signal closed
## The bar has to work out its rows again.
signal changed

## There is always room for this many, so that no button moves when one is bought or lost.
const LEAST_PLACES := 6

## Whether this run has rigs.
var is_used := false:
	set(on):
		if is_used != on:
			is_used = on
			changed.emit()
var is_open := false
var opener := RigButton.new(true)
var all := Button.new()
## Takes the place of `all` once all rigs are chosen, while something can be fitted to them.
var upgrade := Button.new()
var close := Button.new()

var _offers_upgrade := false
var _all_chosen := false
var _places: Array[RigButton] = []
## By place, the id of the rig that has it, or 0.
var _ids: Array[int] = []
## Every rig by its id, and the health of a whole one.
var _rigs: Dictionary[int, Dictionary] = {}
## As the snapshot has them.
var _all := {}


func _init() -> void:
	name = "RigRow"
	mouse_filter = MOUSE_FILTER_IGNORE
	opener.name = "Rigs"
	all.name = "AllRigs"
	all.text = "rigs.all"
	upgrade.name = "UpgradeRig"
	upgrade.text = "upgrades.upgrade"
	upgrade.toggle_mode = true
	upgrade.theme_type_variation = &"ChoiceButton"
	KeyBindings.add_hint(upgrade, &"upgrade")
	close.name = "CloseRigs"
	close.text = "rigs.close"
	opener.pressed.connect(func() -> void: open(not is_open))
	all.pressed.connect(all_pressed.emit)
	close.pressed.connect(open.bind(false))
	add_child(opener)
	for button: Button in [all, upgrade, close]:
		button.focus_mode = Control.FOCUS_ACCESSIBILITY
		add_child(button)
	_make_places(LEAST_PLACES)


func open(on: bool) -> void:
	opener.set_pressed_no_signal(on)
	if is_open == on:
		return
	is_open = on
	changed.emit()
	(opened if on else closed).emit()


## The buttons of the row, with null for a place that no rig has.
func places() -> Array:
	return range(_places.size()).map(func(index: int) -> Button: return _places[index] if _ids[index] != 0 else null)


func opener_width() -> float:
	return maxf(opener.width_for(opener.words), OrderBar.FINGER)


## The button after the rigs.
func last() -> Button:
	return upgrade if _offers_upgrade and _all_chosen else all


## Whether there is an upgrade for the chosen rigs, and whether the player is looking at it.
func offer_upgrade(on: bool, is_seen: bool) -> void:
	upgrade.set_pressed_no_signal(is_seen)
	if _offers_upgrade != on:
		_offers_upgrade = on
		changed.emit()


func clear() -> void:
	_ids.fill(0)
	_offers_upgrade = false
	_all_chosen = false
	open(false)
	is_used = false


func show_rigs(rigs: Dictionary, chosen: Array[int]) -> void:
	_make_places(maxi(rigs.most, rigs.all.size()))
	_all_chosen = not chosen.is_empty() and chosen.size() == rigs.all.size()
	_offers_upgrade = _offers_upgrade and not chosen.is_empty()
	_all = rigs
	_rigs.clear()
	for rig: Dictionary in rigs.all:
		_rigs[rig.id] = rig
	for index in _ids.size():
		if _ids[index] not in _rigs:
			_ids[index] = 0
	for id in _rigs:
		if id not in _ids:
			_ids[_ids.find(0)] = id
		var button := _places[_ids.find(id)]
		button.name = "Rig%d" % id
		button.set_pressed_no_signal(id in chosen)
	var is_large := TextSize.factor >= OrderBar.LARGE_TEXT
	opener.show_rig(_rigs.size(), "" if is_large else tr("rigs.button"),
			tr("rigs.button.all_words").format({"count": _rigs.size()}), 1, 1)
	all.text = "rigs.all.short" if is_large else "rigs.all"
	RegionFeature.grey_out(all, tr("rigs.none") if _rigs.is_empty() else "")
	changed.emit()


## Says what each rig does if all of them have room for that in this width, and only their numbers
## if not. `for_upgrade` is the width that the button for an upgrade gets.
func fit_words(width: float, for_upgrade: float) -> void:
	# Measured, and not asked of the button, whose answer depends on the words it has now.
	var words := upgrade.get_theme_font(&"font").get_string_size(
			tr("upgrades.upgrade"), HORIZONTAL_ALIGNMENT_LEFT, -1, upgrade.get_theme_font_size(&"font_size")).x
	var edges := upgrade.get_theme_stylebox(&"normal").get_minimum_size().x
	upgrade.text = "upgrades.upgrade" if ceilf(words) + edges <= for_upgrade else "rigs.upgrade.short"
	# Not only the present ones, or the words would come and go as a rig gets something else to do.
	var with_tasks := TextSize.factor < OrderBar.LARGE_TEXT and not RigWords.STATES.any(
			func(state: String) -> bool: return opener.width_for("\n" + tr("rigs.short." + state)) > width)
	for index in _ids.size():
		if _ids[index] != 0:
			var rig := _rigs[_ids[index]]
			var full := RigWords.full_health(rig, _all)
			var task := tr("rigs.short." + RigWords.state(rig, full)) if with_tasks else ""
			_places[index].show_rig(rig.id, task, RigWords.about(rig, full), rig.health, full)


func _make_places(count: int) -> void:
	while _places.size() < count:
		var place := _places.size()
		var button := RigButton.new()
		button.name = "RigPlace%d" % place
		button.pressed.connect(func() -> void: rig_pressed.emit(_ids[place]))
		button.hide()
		add_child(button)
		_places.append(button)
		_ids.append(0)
