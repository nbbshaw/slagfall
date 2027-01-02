class_name RigsFeature
extends RegionFeature
## Guard rigs on the region screen: machines that fight for the player. The player chooses one,
## some or all of them, and the next place on the map is where they go. In the rules, the code and
## the models they are called fighters.

const KEY := &"rigs"
const BUY_KEY := &"buy_rig"

var row := RigRow.new()

var _offer := new_button("GuardRig", "")
var _snapshot := {}
var _step := -1
var _drawn_part := -1.0
var _rigs: Dictionary[int, RigShape] = {}
## What is left of lost ones, by the pile that holds their metal.
var _wrecks: Dictionary[int, Node3D] = {}
## The rig that was lost in this step, just before its pile comes, or 0.
var _just_lost := 0
## Who goes to the next place that is chosen.
var _chosen: Array[int] = []
var _was_refused := false
## The step in which rigs went home because of slag, until a message has told of it, or -1.
var _went_home_at := -1
## The landing zone that each one was told to be in.
var _zones: Dictionary[int, int] = {}
## Every rig that was lost since the last report, and how many of them were in a report already.
var _lost: Array[int] = []
var _told := 0


func _ready() -> void:
	_offer.pressed.connect(_buy)
	KeyBindings.add_hint(_offer, BUY_KEY)
	row.rig_pressed.connect(_toggle)
	row.all_pressed.connect(_choose_all)
	row.opened.connect(_on_opened)
	row.closed.connect(_let_go)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("fighters")


func clear() -> void:
	_snapshot = {}
	_step = -1
	_chosen.clear()
	_zones.clear()
	_went_home_at = -1
	_just_lost = 0
	_lost.clear()
	_told = 0
	for drawn: Node3D in _rigs.values() + _wrecks.values():
		drawn.queue_free()
	_rigs.clear()
	_wrecks.clear()
	_offer.hide()
	row.clear()


func offers() -> Array[Button]:
	return [_offer]


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	var moved: bool = snapshot.step != _step
	_step = snapshot.step
	# No pile comes for ground that nobody has seen.
	_just_lost = 0
	_snapshot = snapshot
	_drawn_part = -1.0
	var rigs: Dictionary = snapshot.fighters
	for id: int in _rigs.keys():
		if _find(id).is_empty():
			_rigs[id].queue_free()
			_rigs.erase(id)
			_chosen.erase(id)
	for place: int in rigs.all.size():
		var rig: Dictionary = rigs.all[place]
		if rig.id not in _rigs:
			_rigs[rig.id] = RigShape.new(rig)
			add_child(_rigs[rig.id])
		_rigs[rig.id].show_upgrade("" if RigWords.is_ram(snapshot, rig.id) else UpgradeParts.on(snapshot, "fighter", 0))
		_rigs[rig.id].update(rig, RigWords.full_health(rig, rigs), moved, _place_of_enemy(rig.enemy), place)
		_rigs[rig.id].reach = rig.get("reach", rigs.reach)
	_show_warnings()
	# The message about slag comes first, and has its time.
	if _went_home_at >= 0 and _step >= _went_home_at + NoticePanel.SHOW_TIME * steps_per_second:
		_went_home_at = -1
		_say_who_waits()
	var piles: Array = snapshot.piles.map(func(pile: Dictionary) -> int: return pile.id)
	for pile: int in _wrecks.keys():
		if pile not in piles:
			_wrecks[pile].queue_free()
			_wrecks.erase(pile)
	_offer.text = tr("rigs.offer").format({"metal": rigs.metal_cost})
	_offer.visible = snapshot.outcome == null
	if _offer.visible:
		allow(_offer, tr("screen.refused.too_many_fighters") if rigs.all.size() + rigs.ready_at_steps.size() >= rigs.most
				else why_not_paid(snapshot, rigs.metal_cost))
	row.is_used = snapshot.outcome == null
	if _chosen.is_empty() and orders.placing == self:
		# The last of those that were chosen is gone.
		orders.clear.call_deferred()
	_show_chosen()


func draw(part_step: float) -> void:
	if part_step == _drawn_part:
		return
	_drawn_part = part_step
	for rig: RigShape in _rigs.values():
		rig.draw(part_step, get_process_delta_time())


func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for id in _rigs:
		found.merge(_rigs[id].solids(id))
	for pile in _wrecks:
		found["rig wreck %d" % pile] = _wrecks[pile]
	return found


## As with crews, the badges of those that drive would push the others about.
func labels() -> Array[MapLabel]:
	var found: Array[MapLabel] = []
	for rig: RigShape in _rigs.values():
		if rig.standing:
			found.append(rig.badge)
	return found


func things(snapshot: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for rig: Dictionary in snapshot.fighters.all:
		found.append({"kind": "rig", "id": rig.id, "x": rig.x, "y": rig.y, "width": 1.6, "height": 2.5, "hidden": rig.sheltered,
				"text": RigWords.about(rig, RigWords.full_health(rig, snapshot.fighters), _is_in_zone(rig)) + ("" if RigWords.is_ram(snapshot, rig.id) else UpgradeWords.fitted(snapshot, "fighter", 0))})
	return found


func leads_units() -> bool:
	return true


func unit_at_badge(at: Vector2, reach: float) -> Dictionary:
	var view := get_viewport().get_camera_3d()
	var found := {}
	var closest := INF
	for rig: Dictionary in _snapshot.get("fighters", {}).get("all", []):
		var place := _rigs[rig.id].badge._rect_on_screen(view).grow(reach)
		var distance := place.get_center().distance_to(at)
		if place.has_point(at) and distance < closest:
			closest = distance
			found = {"kind": "rig", "id": rig.id, "x": rig.x, "y": rig.y, "feature": self, "badge": true}
	return found


## A crew that waits for an order is sent to the place of a rig, unless its badge was meant.
func pick(target: Dictionary, crew: int) -> bool:
	if crew != 0 and not target.get("badge", false):
		return false
	_toggle(target.id)
	return true


## The rigs that are chosen, for other features that do something with them.
func chosen_rigs() -> Array[int]:
	return _chosen.duplicate()


## All that are chosen go there, or to where an enemy will be when they can meet it.
func place(at: Vector2i, thing: Dictionary) -> void:
	if thing.get("kind") == "rig" and Vector2(at).distance_to(Vector2(thing.x, thing.y)) <= Orders.SAME_PLACE:
		_toggle(thing.id)
		return
	if thing.get("kind") == "enemy":
		at = _where_to_meet(thing)
	_was_refused = false
	order_given.emit({"type": "send_fighters", "fighters": _chosen.duplicate(), "x": at.x, "y": at.y})
	# As with a crew, an order lets go, and a refused one does not.
	if not _was_refused:
		orders.clear()


## Another choice ends this one, and puts the row away.
func show_choice(_crew: int, _thing: int, placing: bool) -> void:
	if not placing:
		_chosen.clear()
		if orders.choice != Orders.Choice.NOTHING:
			row.open(false)
	if not _snapshot.is_empty():
		_show_chosen()


func show_event(event: Dictionary) -> void:
	match event.type:
		"order_refused":
			_was_refused = true
		"fighter_bought":
			# The snapshot with the next price comes after the events.
			_say_bought.call_deferred(event)
		"fighter_ready":
			notice_wanted.emit(tr("rigs.ready").format({"number": event.fighter}))
		"fighter_goes_home":
			if event.reason == "damage":
				notice_wanted.emit(tr("rigs.goes_home").format({"number": event.fighter}))
			else:
				_went_home_at = event.step
		"fighter_in_zone":
			_zones[event.fighter] = event.zone
			_show_warnings()
		"fighter_lost":
			_just_lost = event.fighter
			_lost.append(event.fighter)
			notice_wanted.emit(tr("rigs.lost").format({"number": event.fighter}))
		"wreck_left":
			if _just_lost != 0:
				_wrecks[event.pile] = RigShape.wreck(Ground.to_world(event.x, event.y), _just_lost)
				add_child(_wrecks[event.pile])
			_just_lost = 0
		"phase_started":
			if event.phase == "salvage":
				_told = _lost.size()
			elif event.phase == "warning":
				_lost = _lost.slice(_told)
				_told = 0


func report(whole_run: bool) -> String:
	if whole_run or _lost.is_empty():
		return ""
	return tr_n("rigs.report", "rigs.report.many", _lost.size()).format({"rigs": RigWords.names(_lost)})


func losses() -> int:
	return _lost.size()


## Chooses all of them at once. Again, it puts them away.
func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(BUY_KEY) and is_order_key(event, _offer):
		if not is_refused(_offer):
			_buy()
	elif event.is_action_pressed(KEY) and is_order_key(event, row.opener):
		if row.is_open:
			row.open(false)
		else:
			row.open(true)
			_choose_all()


func _buy() -> void:
	order_given.emit({"type": "buy_fighter"})


## Those that were sent out again by now know better.
func _say_who_waits() -> void:
	var count: int = _snapshot.fighters.all.filter(func(rig: Dictionary) -> bool: return rig.home == "slag").size()
	if count == 0 or _snapshot.phase not in ["warning", "fall"] or _snapshot.outcome != null:
		return
	var key := "rigs.waits.machines" if _snapshot.get("waves", {}).get("here") != null else "rigs.waits"
	notice_wanted.emit(tr_n(key, key + ".many", count))


func _say_bought(event: Dictionary) -> void:
	if _snapshot.is_empty():
		return
	var words := tr("rigs.bought").format({"seconds": ceili(float(event.ready_at_step - event.step) / orders.steps_per_second)})
	var price: int = _snapshot.fighters.metal_cost
	if price > event.metal:
		words += " " + tr("rigs.bought.price").format({"metal": price, "more": price - event.metal})
	notice_wanted.emit(words)


func _on_opened() -> void:
	# A crew that waits for an order would take the next tap.
	if orders.choice != Orders.Choice.NOTHING and orders.placing != self:
		orders.clear()
	if _chosen.is_empty() and _all_ids().size() == 1:
		_choose_all()


func _let_go() -> void:
	if orders.placing == self:
		orders.clear()


func _choose_all() -> void:
	_chosen = _all_ids()
	_ask_for_place()


func _toggle(id: int) -> void:
	if _snapshot.outcome != null:
		notice_wanted.emit(tr("screen.refused.run_over"))
		return
	if id in _chosen:
		_chosen.erase(id)
	else:
		_chosen.append(id)
		_chosen.sort()
	_ask_for_place()


func _ask_for_place() -> void:
	if _chosen.is_empty():
		_let_go()
		return
	orders.lead_with(self, tr_n("rigs.chosen", "rigs.chosen.many", _chosen.size()).format({"rigs": RigWords.names(_chosen)}))
	row.open(true)


## A rig that has left, or is under a shield by now, needs no warning any more.
func _show_warnings() -> void:
	for id in _rigs:
		var is_warned := _is_in_zone(_find(id))
		if not is_warned:
			_zones.erase(id)
		_rigs[id].warn(is_warned)


func _is_in_zone(rig: Dictionary) -> bool:
	if rig.id not in _zones or rig.sheltered or WeatherFeature.is_covered(_snapshot, Vector2i(rig.x, rig.y)):
		return false
	var here := Vector2(rig.x, rig.y)
	return _snapshot.zones.any(func(zone: Dictionary) -> bool: return zone.zone == _zones[rig.id] and (
			FallForecast.nearest(zone, here).distance_to(here) <= zone.radius + zone.blast_radius))


func _show_chosen() -> void:
	for id in _rigs:
		_rigs[id].choose(id in _chosen)
	row.show_rigs(_snapshot.fighters, _chosen)


func _all_ids() -> Array[int]:
	var found: Array[int] = []
	for rig: Dictionary in _snapshot.get("fighters", {}).get("all", []):
		found.append(rig.id)
	return found


func _find(id: int) -> Dictionary:
	for rig: Dictionary in _snapshot.fighters.all:
		if rig.id == id:
			return rig
	return {}


## In metres, or null when nobody sees it.
func _place_of_enemy(id: Variant) -> Variant:
	if id != null:
		for enemy: Dictionary in _snapshot.get("waves", {}).get("enemies", []):
			if enemy.id == id:
				return Ground.to_world(enemy.x, enemy.y)
	return null


func _where_to_meet(thing: Dictionary) -> Vector2i:
	for enemy: Dictionary in _snapshot.get("waves", {}).get("enemies", []):
		if enemy.id == thing.id and not enemy.at_pad and _snapshot.waves.here != null:
			var first := _find(_chosen[0])
			return Vector2i(WaveRoute.ahead_of(_snapshot.waves.here.route, Vector2(enemy.x, enemy.y),
					Vector2(first.x, first.y), _snapshot.pad.radius).round())
	return Vector2i(thing.x, thing.y)
