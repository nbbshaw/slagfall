class_name UpgradesFeature
extends RegionFeature
## Fitting upgrades to a chosen crew, shield or building, or to all guard rigs at once. The simulation says what there is, what it does
## and what it costs, and whether an order is allowed. UpgradeParts draws what is fitted.

const PANEL := preload("res://scenes/upgrades/upgrade_panel.tscn")

var _panel: UpgradePanel = PANEL.instantiate()
var _button := new_button("Upgrade", "upgrades.upgrade")

var _snapshot := {}
## What an upgrade would be for: `crew`, `shield`, `building`, `fighter` or nothing, and which one.
## What is for the rigs is for all of them, so that has the id 0.
var _on := ""
var _id := 0
var _open := false
## The rigs have a button of their own for this, because they take the place of the usual one.
var _rig_row: RigRow
## The rigs that are chosen.
var _rigs: Array[int] = []
## The part that is being looked at, by name.
var _part := ""


func _ready() -> void:
	_button.toggle_mode = true
	_button.theme_type_variation = &"ChoiceButton"
	_button.pressed.connect(_press_upgrade)
	KeyBindings.add_hint(_button, &"upgrade")
	_panel.part_pressed.connect(_look_at_part)
	_panel.fit_pressed.connect(_fit)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("upgrades")


func order_panel() -> Control:
	return _panel


func buttons() -> Array[Button]:
	return [_button]


func clear() -> void:
	_snapshot = {}
	_on = ""
	_id = 0
	_rigs = []
	_open = false
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot


## Comes with every change of choice, and after every snapshot.
func show_choice(crew: int, _thing: int, _placing: bool) -> void:
	var shield := orders.chosen_shield()
	var building := orders.chosen_building()
	var rigs := orders.placing as RigsFeature
	if rigs != null and _rig_row == null:
		_rig_row = rigs.row
		_rig_row.upgrade.pressed.connect(_press_upgrade)
	_rigs = rigs.chosen_rigs() if rigs != null else ([] as Array[int])
	var on := "crew" if crew != 0 else "shield" if shield != 0 else "building" if building != 0 else "fighter" if not _rigs.is_empty() else ""
	if on != _on or crew + shield + building != _id:
		_on = on
		_id = crew + shield + building
		_open = false
	elif on == "building":
		_open = orders.looks_closer
	_show_panel()


func show_event(event: Dictionary) -> void:
	if event.type == "upgrade_fitted":
		var on: String = event.on
		if on == "shield" and _snapshot.shields.any(
				func(shield: Dictionary) -> bool: return shield.id == event.id and shield.health == 0):
			on = "broken_shield"
		elif on == "building" and _snapshot.buildings.placed.any(
				func(building: Dictionary) -> bool: return building.id == event.id and GunWords.is_gun(building)):
			on = "gun"
		notice_wanted.emit(tr("upgrades.fitted." + on).format({"part": UpgradeWords.title(event.upgrade)}))


func _unhandled_key_input(event: InputEvent) -> void:
	# The beacon sells its own while a place for it is chosen.
	var button := _rig_row.upgrade if _on == "fighter" and _rig_row.upgrade.is_visible_in_tree() else _button
	if not is_order_key(event, button) or orders.placing != null and _on != "fighter":
		return
	if event.is_action_pressed(&"upgrade"):
		_look_at_next_part()
	elif event.is_action_pressed(&"fit_upgrade") and _open:
		_fit()


func _press_upgrade() -> void:
	if is_refused(_button):
		return
	_set_open(not _open)


## With keys, each press goes on to the next part.
func _look_at_next_part() -> void:
	if is_refused(_button):
		return
	var names := _parts().map(func(part: Dictionary) -> String: return part.upgrade)
	if _open and not names.is_empty():
		_part = names[(names.find(_part) + 1) % names.size()]
	_set_open(true)


func _look_at_part(part: String) -> void:
	_part = part
	_show_panel()


func _fit() -> void:
	var order := {"type": "fit_upgrade", "upgrade": _part, "id": _id}
	if _on == "shield":
		# Or the next tap on the map would move it.
		orders.clear()
	_set_open(false)
	order_given.emit(order)


## The panel of a building makes way for this one.
func _set_open(on: bool) -> void:
	_open = on
	if _on == "building":
		orders.look_closer(on)
	_show_panel()


func _show_panel() -> void:
	var parts := _parts()
	allow(_button, tr("upgrades.nothing" if _on != "" else "upgrades.choose_first") if parts.is_empty() else "")
	_open = _open and not parts.is_empty()
	if _on == "fighter":
		_rig_row.offer_upgrade(not parts.is_empty(), _open)
	_button.set_pressed_no_signal(_open)
	if not _open:
		_panel.hide()
		return
	var seen := parts.filter(func(part: Dictionary) -> bool: return part.upgrade == _part)
	var part: Dictionary = parts[0] if seen.is_empty() else seen[0]
	_part = part.upgrade
	_panel.show_parts(parts, part, _words(part), _snapshot.phase == "calm" and not _is_out_of_use())


## Everything that can be fitted next to what is chosen. The one in place is left out.
func _parts() -> Array:
	var chosen := _chosen()
	if chosen.is_empty() or chosen.health == 0 and _on == "crew" or _snapshot.outcome != null:
		return []
	var fitted := _fitted()
	var after := [fitted.get("upgrade")]
	if fitted.get("needs") != null:
		after.append(fitted.needs)
	return _snapshot.upgrades.parts.filter(func(part: Dictionary) -> bool:
		return part.on == _on and part.needs in after and part.upgrade != fitted.get("upgrade") \
				and (_on != "building" or part.kind == chosen.kind))


## What a part changes, and what stands in the way or follows from it.
func _words(part: Dictionary) -> String:
	var lines: Array[String] = [UpgradeWords.changes(part, _now())]
	if _snapshot.phase != "calm":
		lines.append(tr("upgrades.only_in_calm"))
	elif _is_out_of_use():
		lines.append(tr("screen.refused.out_of_use" if _chosen().health == 0 else "upgrades.not_ready"))
	elif _on == "building" and GunWords.is_gun(_chosen()):
		lines.append(tr("upgrades.gun_sets_up_again"))
	elif _on == "building":
		lines.append(tr("upgrades.stops_work").format({"seconds": _kind().build_seconds}))
	elif _on == "shield":
		lines.append(tr("upgrades.stays_broken" if _chosen().health == 0 else "upgrades.sets_up_again"))
	elif _on == "fighter":
		lines.append(tr("upgrades.for_all_rigs"))
	elif Vector2(_chosen().x - _snapshot.pad.x, _chosen().y - _snapshot.pad.y).length() > _snapshot.pad.radius:
		lines.append(tr("screen.refused.not_at_pad"))
	return " ".join(lines)


## The numbers of what is chosen as it is, by the same names as those of a part.
func _now() -> Dictionary:
	var fitted := _fitted()
	if not fitted.is_empty():
		return fitted
	if _on == "building" and GunWords.is_gun(_chosen()):
		return _kind()
	if _on == "building":
		return {"work_percent": 100, "takes_percent": 100, "damage_per_size": _kind().damage_per_size}
	if _on == "fighter":
		return _snapshot.fighters
	var now := {"damage_per_size": _snapshot.damage_per_size[_on]}
	if _on == "shield":
		now["radius"] = _chosen().radius
	else:
		now["hot_gather_percent"] = 100
		if _snapshot.upgrades.has("crew_speed_per_second"):
			now["speed_per_second"] = _snapshot.upgrades.crew_speed_per_second
	return now


## The part that is in place, or nothing.
func _fitted() -> Dictionary:
	var name := UpgradeParts.on(_snapshot, _on, _id)
	for part: Dictionary in _snapshot.upgrades.parts:
		if part.upgrade == name:
			return part
	return {}


func _chosen() -> Dictionary:
	if _on.is_empty() or _snapshot.is_empty():
		return {}
	if _on == "fighter":
		# A ram is a fighter too, but gets none of the parts.
		for rig: Dictionary in _snapshot.fighters.all:
			if rig.id in _rigs and not RigWords.is_ram(_snapshot, rig.id):
				return rig
		return {}
	var all: Array = _snapshot.crews if _on == "crew" else _snapshot.shields if _on == "shield" \
			else _snapshot.buildings.placed
	for one: Dictionary in all:
		if one.id == _id:
			return one
	return {}


## Whether it is a building that is broken or not finished, which gets no upgrade.
func _is_out_of_use() -> bool:
	return _on == "building" and (_chosen().health == 0 or _chosen().ready_at_step > _snapshot.step)


## What the simulation says about buildings like the chosen one.
func _kind() -> Dictionary:
	var kind: String = _chosen().kind
	return _snapshot.buildings.kinds.filter(func(one: Dictionary) -> bool: return one.kind == kind)[0]
