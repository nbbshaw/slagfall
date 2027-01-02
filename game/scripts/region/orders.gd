class_name Orders
extends Node
## Turns choices and taps into commands. Whether an order is allowed is for the
## simulation to say: it answers every command, and refuses with a reason.

signal command_given(command: Dictionary)
signal choice_changed
signal notice_wanted(text: String)
## What this message asks for can no longer be done, because the choice is gone.
signal notice_outdated(text: String)
## The player is about to send a crew away from slag, and a message would cover where to.
signal map_needed

enum Choice { NOTHING, CREW, SHIELD, NEW_SHIELD, PLACE, THING }

## How close a tap must be to the edge of something to mean it, in layout units.
const REACH := 32.0
## The same while a crew waits for its order, so that short trips can be ordered.
const ORDER_REACH := 24.0
## The same for the crew that is chosen, which a tap lets go.
const OWN_REACH := 8.0
## The same for leaving a chosen shield where it is, so that it can also be moved a little.
const STAY_REACH := 16.0
## Something this close to another thing stands at it, in the simulation's units.
const SAME_PLACE := Ground.UNITS_PER_TILE / 2.0
## More crews than this are counted in a message and not named.
const MOST_NAMES := 4
## The orders that every chosen crew gets. The others are for one crew, such as driving a truck,
## and go to the one that was chosen first.
const FOR_SEVERAL: Array[String] = ["move_crew", "shelter_crew", "gather", "repair_pad", "repair_shield",
		"repair_building", "repair_belt", "repair_road", "repair_truck", "repair_mender",
		"set_up_building", "raise_wall", "break_site", "break_nest", "break_pods", "build_memorial", "fetch_charge"]

## With fewer seconds of the warning left than this, no crew is called out of the shelter.
const TIME_TO_REPAIR := 10

var choice := Choice.NOTHING
## The chosen crew or shield, or 0.
var chosen := 0
## How fast the simulation counts, for telling times in seconds.
var steps_per_second := 1
## Gives the things of every feature that can be chosen.
var feature_things := func() -> Array[Dictionary]: return []
## Gives the feature that a tap on the outpost opens now, or null.
var at_outpost := func() -> RegionFeature: return null
## Gives the id of the crew whose badge is at a place on the screen, or 0.
var crew_at_badge := func(_at: Vector2) -> int: return 0
## The same for a unit of a feature, which comes as a thing with `badge`. A press may miss the
## badge by the second number.
var unit_at_badge := func(_at: Vector2, _reach: float) -> Dictionary: return {}
## The feature that the next chosen place is for.
var placing: RegionFeature
## Said first when the player starts to place a new shield, for example that it will lack power.
var new_shield_warning := ""
## Shows what a new shield would cover at a chosen place, and gives the order once that is confirmed.
var shield_placer: RegionFeature
## Whether an order for supplies pays the rare metal of the shield that waits for a place.
var shield_with_goods := false
## Lays belts. The panel of a chosen building offers one from there.
var belt_layer: ChainsFeature

## Whether this run lets a player choose several crews for one order.
var allows_several := false
## While true, choosing a crew adds it to those that are chosen, or takes it out again. An order
## ends this, and so does letting go. Shift does the same while it is held.
var adding := false:
	set(on):
		if adding != on:
			adding = on
			choice_changed.emit()

## The crews that were chosen after the first one, which is `chosen`.
var _others: Array[int] = []

## The feature that the chosen thing belongs to.
var _thing_of: RegionFeature
## Whether another feature's panel takes the place of the one for the chosen thing.
var looks_closer := false

var _snapshot := {}
## The message that says what to tap for the present choice.
var _hint := ""
## What the screen says about the order that is being given, unless it was refused or something
## more urgent has to be said.
var words_if_taken := ""
## Crews that have to leave at once.
var crews_to_move: Array[int] = []


## Takes in what there is to choose from. Drops a choice that is gone.
func update(snapshot: Dictionary) -> void:
	_snapshot = snapshot
	# One that goes down takes no orders. The last one stays chosen, so that it can be treated.
	for id in chosen_crews():
		if not _others.is_empty() and not _can_join(_find(snapshot.crews, id)):
			_drop(id)
	if choice == Choice.CREW and _find(snapshot.crews, chosen).is_empty():
		clear()
	elif choice == Choice.SHIELD and _find(snapshot.shields, chosen).is_empty():
		clear()
	elif choice == Choice.THING and not feature_things.call().any(
			func(thing: Dictionary) -> bool: return thing.feature == _thing_of and thing.id == chosen):
		clear()


func clear() -> void:
	_choose(Choice.NOTHING, 0)


func chosen_crew() -> int:
	return chosen if choice == Choice.CREW else 0


## Every chosen crew, the first one first.
func chosen_crews() -> Array[int]:
	var found: Array[int] = []
	if choice == Choice.CREW:
		found.append(chosen)
		found.append_array(_others)
	return found


## Chooses every crew that can take orders.
func choose_all_crews() -> void:
	for crew: Dictionary in _snapshot.crews:
		if _can_join(crew) and crew.id not in chosen_crews():
			# One that is down takes no orders, so it cannot stay the first of them.
			if choice != Choice.CREW or chosen_crew_is_down():
				_choose(Choice.CREW, crew.id)
			else:
				_others.append(crew.id)
	adding = false
	choice_changed.emit()
	_ask_for_target()


## An order as the simulation takes it: one for each chosen crew, if it is for several.
func for_each_crew(command: Dictionary) -> Array[Dictionary]:
	var found: Array[Dictionary] = [command]
	if not _others.is_empty() and command.get("crew", 0) == chosen and command.type in FOR_SEVERAL:
		for id in _others:
			found.append(command.merged({"crew": id}, true))
	return found


## Whether an order goes to only one of several chosen crews.
func is_for_one(command: Dictionary) -> bool:
	return not _others.is_empty() and command.get("crew", 0) == chosen and command.type not in FOR_SEVERAL


## Lets go of the crew that took this order, so that the next tap does not send it off again by
## mistake. Those that `refused` it stay chosen for another try. An order that a feature gives by
## itself to a crew that is not chosen changes nothing.
func end_order(command: Dictionary, refused: Array[int]) -> void:
	adding = false
	if command.crew not in chosen_crews():
		return
	if refused.is_empty():
		clear()
	elif not is_for_one(command):
		for id in chosen_crews():
			if id not in refused:
				_drop(id)


func chosen_crew_is_down() -> bool:
	var crew := _find(_snapshot.get("crews", []), chosen_crew())
	return not crew.is_empty() and crew.health == 0


func chosen_crew_can_be_treated() -> bool:
	var crew := _find(_snapshot.get("crews", []), chosen_crew())
	return not crew.is_empty() and crew.can_be_treated


func chosen_shield() -> int:
	return chosen if choice == Choice.SHIELD else 0


## Chooses a crew, or lets it go if it was already chosen.
func toggle_crew(id: int) -> void:
	if choice == Choice.CREW and _adds():
		_add_or_drop(id)
		return
	if chosen_crew() == id and _others.is_empty():
		clear()
		notice_wanted.emit(tr("screen.crew.let_go").format({"crew": _find(_snapshot.crews, id).name}))
		return
	_choose(Choice.CREW, id)
	var crew := _find(_snapshot.crews, id)
	if _snapshot.outcome != null:
		notice_wanted.emit(tr("screen.refused.run_over"))
	elif crew.health == 0:
		notice_wanted.emit(how_to_treat(crew))
	else:
		_ask_for_target()


## Whether a crew can carry this one home. Without fetching, a crew has no `home`.
static func can_be_fetched(crew: Dictionary) -> bool:
	return crew.get("health", 1) == 0 and not crew.get("home", true)


## What it costs to treat this crew. With fetching, one that was brought home costs less.
static func price_to_treat(crew: Dictionary, snapshot: Dictionary) -> int:
	return crew.get("treatment_cost", snapshot.treatment_cost)


## Whether the next crew that is chosen joins the others, or leaves them.
func _adds() -> bool:
	return allows_several and (adding or Input.is_key_pressed(KEY_SHIFT))


func _add_or_drop(id: int) -> void:
	var crew := _find(_snapshot.crews, id)
	if id in chosen_crews():
		_drop(id)
		if choice == Choice.NOTHING:
			notice_wanted.emit(tr("screen.crew.let_go").format({"crew": crew.name}))
			return
	elif crew.health == 0:
		notice_wanted.emit(how_to_treat(crew))
		return
	elif not _can_join(crew):
		notice_wanted.emit(tr("screen.refused.crew_resting"))
		return
	elif chosen_crew_is_down():
		# Nothing can be ordered from the two of them together.
		_choose(Choice.CREW, id)
		adding = true
	else:
		_others.append(id)
	choice_changed.emit()
	_ask_for_target()


func _drop(id: int) -> void:
	if id != chosen:
		_others.erase(id)
	elif _others.is_empty():
		clear()
	else:
		chosen = _others.pop_front()


func _can_join(crew: Dictionary) -> bool:
	return not crew.is_empty() and crew.health > 0 and crew.get("food", "") != "resting"


## Says who is chosen, and what an order needs.
func _ask_for_target() -> void:
	if chosen_crews().any(func(id: int) -> bool: return id in crews_to_move):
		map_needed.emit()
	elif choice == Choice.CREW:
		_give_hint(tr("screen.crew.chosen").format({"crew": names_of(
				chosen_crews().map(func(id: int) -> String: return _find(_snapshot.crews, id).name))}))


## The names of crews as a list, or how many they are if that would be long.
static func names_of(names: Array) -> String:
	if names.size() > MOST_NAMES:
		return str(TranslationServer.translate("screen.list.crews")).format({"count": names.size()})
	var first: String = names[0]
	for name: String in names.slice(1, -1):
		first = str(TranslationServer.translate("screen.list.comma")).format({"names": first, "name": name})
	return first if names.size() == 1 else str(TranslationServer.translate("screen.list.names")).join([first, names[-1]])


## What a player can do for a crew that is down.
func how_to_treat(crew: Dictionary) -> String:
	if crew.can_be_treated:
		return tr("screen.crew.chosen_treatable").format({"crew": crew.name, "rare": price_to_treat(crew, _snapshot)})
	if can_be_fetched(crew):
		return tr("fetching.chosen_down").format({"crew": crew.name})
	return tr("screen.crew.chosen_down").format({"crew": crew.name, "rare": price_to_treat(crew, _snapshot)})


## Why the simulation refused an order, in words.
func why_refused(reason: String) -> String:
	var crew := _find(_snapshot.get("crews", []), chosen_crew())
	if reason == "crew_down" and not crew.is_empty() and crew.health == 0:
		return how_to_treat(crew)
	return ""


## Waits for a place to build a shield at, or stops waiting. The panel of `shield_placer` says how.
func toggle_new_shield(with_goods := false) -> void:
	if choice == Choice.NEW_SHIELD:
		clear()
		return
	shield_with_goods = with_goods
	_choose(Choice.NEW_SHIELD, 0)


## The next places that are chosen are for this feature, until `clear`. Again, it stops.
## Leave the hint empty if the feature's own panel says what to do.
func place_with(feature: RegionFeature, hint: String) -> void:
	if placing == feature:
		clear()
		return
	_choose(Choice.PLACE, 0, feature)
	_give_hint(hint)


## The same for units that a feature leads. Goes on if that is so already, with a new hint.
func lead_with(feature: RegionFeature, hint: String) -> void:
	_choose(Choice.PLACE, 0, feature)
	_give_hint(hint)


## Chooses a thing of a feature, until something else is chosen or it is gone.
func choose_thing(feature: RegionFeature, id: int, hint: String) -> void:
	_choose(Choice.THING, id, feature)
	_give_hint(hint)


## The chosen thing of this feature, or 0.
func chosen_thing(feature: RegionFeature) -> int:
	return chosen if choice == Choice.THING and _thing_of == feature else 0


## The chosen building, or 0, for other features that do something with one.
func chosen_building() -> int:
	return chosen if choice == Choice.THING and _thing_of is BuildingsFeature else 0


## Shows or hides what another feature says about the chosen thing, in place of its usual panel.
func look_closer(on: bool) -> void:
	if looks_closer != on:
		looks_closer = on
		choice_changed.emit()


func shelter() -> void:
	_order_crew({"type": "shelter_crew"})


## Without a chosen crew, the first one that is down and can be treated.
func treat() -> void:
	var waiting := waits_for_treatment(_snapshot.get("crews", []))
	if choice == Choice.CREW or waiting.is_empty():
		_order_crew({"type": "treat_crew"})
	else:
		# It costs score, so the player has to hear whom it is for.
		_give({"type": "treat_crew", "crew": waiting.id}, tr("screen.crew.treating").format({
				"crew": waiting.name, "rare": price_to_treat(waiting, _snapshot)}))


## The first crew that can be treated now, or nothing.
static func waits_for_treatment(crews: Array) -> Dictionary:
	for crew: Dictionary in crews:
		if crew.health == 0 and crew.can_be_treated:
			return crew
	return {}


## Without a chosen crew, one that is free goes. The same for shields.
func repair_pad() -> void:
	if choice == Choice.CREW:
		_order_crew({"type": "repair_pad"})
	else:
		_send_free_crew({"type": "repair_pad"}, _snapshot.get("pad", {}))


## Repairs the chosen shield, or else the damaged one closest to the chosen crew or the outpost,
## first of those that no other crew is repairing. A tap picks another one.
func repair_shield() -> void:
	var shield := _find(_snapshot.get("shields", []), chosen_shield())
	if not shield.is_empty() and shield.health < shield.max_health:
		_send_free_crew({"type": "repair_shield", "shield": shield.id}, shield)
		return
	var crew := _find(_snapshot.get("crews", []), chosen_crew())
	if crew.is_empty():
		crew = _snapshot.get("pad", {})
	if crew.is_empty():
		return
	var damaged: Array = _snapshot.shields.filter(func(shield: Dictionary) -> bool: return shield.health < shield.max_health)
	if damaged.is_empty():
		notice_wanted.emit(tr("screen.shield.none_damaged"))
		return
	var busy: Array = _snapshot.crews.filter(func(other: Dictionary) -> bool: return (
			other.health > 0 and other.task == "repair_shield" and other.id not in chosen_crews())).map(
			func(other: Dictionary) -> int: return _closest(_snapshot.shields, other.target_x, other.target_y).id)
	var free := damaged.filter(func(shield: Dictionary) -> bool: return shield.id not in busy)
	var to := _closest(damaged if free.is_empty() else free, crew.x, crew.y)
	var command := {"type": "repair_shield", "shield": to.id}
	if choice == Choice.CREW:
		_order_crew(command)
	else:
		_send_free_crew(command, to)


## Sends the chosen crew to slag, or a crew that is free, and says who goes where. While rare metal
## cools, a crew that repairs something goes too, because that can wait.
func gather() -> void:
	var piles: Array = _snapshot.get("piles", [])
	if piles.is_empty():
		notice_wanted.emit(tr("screen.order.nothing_to_gather"))
		return
	var best := {}
	if choice == Choice.CREW:
		var crew := _find(_snapshot.crews, chosen)
		if crew.health == 0:
			_order_crew({"type": "gather", "pile": piles[0].id})
			return
		best = GatherChoice.best([crew], _snapshot, steps_per_second, chosen_crews())
	else:
		best = GatherChoice.best(_free_crews(), _snapshot, steps_per_second)
		if best.is_empty():
			best = GatherChoice.best(_snapshot.crews.filter(func(crew: Dictionary) -> bool: return (
					_can_join(crew) and crew.task.begins_with("repair_"))), _snapshot, steps_per_second)
			if best.is_empty() or not best.is_hot:
				notice_wanted.emit(_why_none_free())
				return
	var command := {"type": "gather", "pile": best.pile.id, "crew": best.crew.id}
	var names := [best.crew.name]
	if choice == Choice.CREW:
		names = chosen_crews().map(func(id: int) -> String: return _find(_snapshot.crews, id).name)
	else:
		clear()
	_give(command, GatherChoice.words(names, best, _snapshot))


## Those that wait for an order. In the phases in `from_shelter`, also those in the shelter.
func _free_crews(from_shelter: Array[String] = ["calm", "salvage"]) -> Array:
	var is_called: bool = _snapshot.phase in from_shelter
	return _snapshot.crews.filter(func(crew: Dictionary) -> bool: return (
			_can_join(crew) and (crew.task == "idle" or is_called and crew.task == "shelter")))


## Crews in the shelter are not busy, so the words have to say what keeps them there.
func _why_none_free() -> String:
	if not _snapshot.crews.any(func(crew: Dictionary) -> bool: return _can_join(crew) and crew.task == "shelter"):
		return tr("screen.crew.none_free")
	return tr("screen.crew.stay_in.warning" if _snapshot.phase == "warning" else "screen.crew.stay_in")


## Gives an order to the free crew closest to where it is needed, and says which one goes. Then
## nothing stays chosen, so that the next tap does not move the shield. A repair also calls crews out
## of the shelter in a warning, because it helps most before the slag lands. In the last seconds
## they would only stand outside as it does.
func _send_free_crew(command: Dictionary, to: Dictionary) -> void:
	if to.is_empty():
		return
	var phases: Array[String] = ["calm", "salvage"]
	if _snapshot.phase_ends_at_step - _snapshot.step >= TIME_TO_REPAIR * steps_per_second:
		phases.append("warning")
	var free := _free_crews(phases)
	if free.is_empty():
		notice_wanted.emit(_why_none_free())
		return
	var crew := _closest(free, to.x, to.y)
	command["crew"] = crew.id
	clear()
	_give(command, tr("screen.crew.sent." + command.type).format({"crew": crew.name}))


func _closest(things: Array, x: int, y: int) -> Dictionary:
	var away := func(thing: Dictionary) -> float: return Vector2(thing.x - x, thing.y - y).length()
	return things.reduce(func(best: Dictionary, thing: Dictionary) -> Dictionary:
		return thing if away.call(thing) < away.call(best) else best)


## Works out what a tap on the map means. `to_screen` turns a place in the world into a
## place on the screen. Returns false when the tap chose or ordered nothing.
func tap(point: Vector3, to_screen: Callable) -> bool:
	if _snapshot.is_empty():
		return false
	var at := Ground.to_units(point)
	var tapped: Vector2 = to_screen.call(point)
	var target := {}
	var badge := _tapped_badge(at, tapped)
	match choice:
		Choice.CREW, Choice.SHIELD, Choice.NOTHING, Choice.THING when not badge.is_empty():
			target = badge
		Choice.PLACE when not badge.is_empty() and placing.leads_units():
			target = badge
		Choice.SHIELD:
			target = _tapped_with_shield(tapped, to_screen)
		Choice.CREW:
			target = _tapped_with_crew(at, tapped, to_screen)
		Choice.NOTHING, Choice.THING:
			target = _tapped_with_nothing(at, tapped, to_screen)
		Choice.PLACE:
			target = {"kind": "place", "id": 0, "x": at.x, "y": at.y,
					"thing": _nearest(_things_in_sight(), tapped, to_screen, REACH)}
	return pick(target if not target.is_empty() else {"kind": "place", "id": 0, "x": at.x, "y": at.y})


## Chooses a thing or a place, or gives the order it stands for, depending on what is chosen
## already. A target has an `x`, a `y`, an `id`, and a `kind`, which is pad, crew, shield,
## pile, zone, place, or belongs to its `feature`. Returns false when it chose or ordered nothing.
func pick(target: Dictionary) -> bool:
	if _snapshot.is_empty():
		return false
	if target.get("badge", false):
		return target.feature.pick(target, 0)
	match choice:
		Choice.PLACE when target.kind == "crew" and placing.leads_units():
			toggle_crew(target.id)
		Choice.NEW_SHIELD:
			shield_placer.place(Vector2i(target.x, target.y), {})
		Choice.PLACE:
			var thing: Dictionary = target if target.has("feature") else target.get("thing", {})
			placing.place(Vector2i(target.x, target.y), thing)
		Choice.SHIELD:
			_pick_with_shield(target)
		Choice.CREW:
			_pick_with_crew(target)
		Choice.THING:
			# A press beside it lets it go.
			var was := chosen
			if not _pick_with_nothing(target) and chosen == was:
				clear()
		_:
			return _pick_with_nothing(target)
	return true


func _pick_with_shield(target: Dictionary) -> void:
	var shield := chosen
	if target.kind == "shield" and target.id == shield:
		clear()
		notice_wanted.emit(tr("screen.shield.stays"))
	elif target.kind == "crew":
		toggle_crew(target.id)
	else:
		clear()
		_give({"type": "move_shield", "shield": shield, "x": target.x, "y": target.y})


func _pick_with_crew(target: Dictionary) -> void:
	match target.kind:
		"pad":
			shelter()
		"pile":
			_order_crew({"type": "gather", "pile": target.id})
		"shield":
			_order_crew({"type": "repair_shield", "shield": target.id})
		"crew":
			if can_be_fetched(_find(_snapshot.crews, target.id)) and not _adds() and not chosen_crew_is_down():
				_order_crew({"type": "fetch_crew", "other": target.id})
			else:
				toggle_crew(target.id)
		_:
			if not _pick_from_feature(target):
				_order_crew({"type": "move_crew", "x": target.x, "y": target.y})


func _pick_with_nothing(target: Dictionary) -> bool:
	match target.kind:
		"crew":
			toggle_crew(target.id)
		"shield":
			_choose(Choice.SHIELD, target.id)
			var shield := _find(_snapshot.shields, target.id)
			_give_hint(tr("screen.shield.repair_or_move" if shield.health < shield.max_health else "screen.shield.tap_to_move"))
		"pile":
			var pile := _find(_snapshot.piles, target.id)
			notice_wanted.emit(tr("screen.refused.no_such_pile") if pile.is_empty() else _describe(pile))
		"pad" when at_outpost.call() != null:
			at_outpost.call().open_at_outpost()
		_:
			return _pick_from_feature(target)
	return true


func _pick_from_feature(target: Dictionary) -> bool:
	return target.has("feature") and (target.feature as RegionFeature).pick(target, chosen_crew())


## The crew whose badge was tapped. A badge hides what is under it, so nothing else is meant.
## Only the pad comes first while slag threatens, or for a shield, because safety matters more.
## Crews in the shelter count too, because their badges show above it.
## The badge of a crew that is chosen already lets it go, as its button does.
func _tapped_badge(at: Vector2i, tapped: Vector2) -> Dictionary:
	var pad: Dictionary = _snapshot.pad
	var on_pad: bool = Vector2(at.x - pad.x, at.y - pad.y).length() <= pad.radius
	if on_pad and (choice == Choice.SHIELD or choice in [Choice.CREW, Choice.PLACE] and _snapshot.phase in ["warning", "fall"]):
		return {}
	var unit: Dictionary = unit_at_badge.call(tapped, 0.0)
	var id: int = crew_at_badge.call(tapped) if unit.is_empty() else 0
	if id == 0:
		return unit if not unit.is_empty() else unit_at_badge.call(tapped, RegionView.BADGE_REACH)
	return _target("crew", _find(_snapshot.crews, id))


func _tapped_with_shield(tapped: Vector2, to_screen: Callable) -> Dictionary:
	var shield := _nearest([_find(_snapshot.shields, chosen)], tapped, to_screen, STAY_REACH)
	if not shield.is_empty():
		return _target("shield", shield)
	return _target("crew", _nearest(_crews_in_sight(), tapped, to_screen, ORDER_REACH))


## The nearest thing counts. Metal and shields come before a crew at work on them, so that a
## second crew can join in. The pad comes before a shield on it, and before metal too while
## slag threatens, so that a tap there brings the crew to safety.
func _tapped_with_crew(at: Vector2i, tapped: Vector2, to_screen: Callable) -> Dictionary:
	var pile := _nearest(_snapshot.piles, tapped, to_screen, ORDER_REACH)
	var shield := _nearest(_snapshot.shields, tapped, to_screen, ORDER_REACH)
	var others := _crews_in_sight().filter(func(crew: Dictionary) -> bool: return _adds() or crew.id not in chosen_crews())
	var other := _nearest(others, tapped, to_screen, ORDER_REACH)
	if other.is_empty():
		# The crew itself lets it go. Less near than for another one, it can be sent a short way.
		other = _nearest(_crews_in_sight(), tapped, to_screen, OWN_REACH)
	var thing := _nearest(_things_in_sight(), tapped, to_screen, ORDER_REACH)
	if _is_at(other, pile) or _is_at(other, shield) or _is_at(other, thing):
		other = {}
	var pad: Dictionary = _snapshot.pad
	var on_pad: bool = Vector2(at.x - pad.x, at.y - pad.y).length() <= pad.radius
	var danger: bool = _snapshot.phase in ["warning", "fall"]
	if on_pad and (danger or pile.is_empty()):
		return _target("pad", pad)
	var target := _nearest_target(pile, shield, thing, other, tapped, to_screen)
	if not target.is_empty() or danger:
		return target
	# Under slag, the ground in a dome is a place to be safe. Otherwise the shield is meant, if
	# there is something to repair.
	var dome := _dome_at(at, tapped, to_screen)
	return _target("shield", dome) if not dome.is_empty() and dome.health < dome.max_health else {}


## A shield comes before a crew standing at it, because a crew also has its button. The outpost
## comes before its shield while it can be levelled up. The rest of the dome still means the shield.
func _tapped_with_nothing(at: Vector2i, tapped: Vector2, to_screen: Callable) -> Dictionary:
	var pad: Dictionary = _snapshot.pad
	if Vector2(at.x - pad.x, at.y - pad.y).length() <= pad.radius and at_outpost.call() != null:
		return _target("pad", pad)
	var crew := _nearest(_crews_in_sight(), tapped, to_screen, REACH)
	var shield := _nearest(_snapshot.shields, tapped, to_screen, REACH)
	var thing := _nearest(_things_in_sight(), tapped, to_screen, REACH)
	if _is_at(crew, shield) or _is_at(crew, thing):
		crew = {}
	var pile := _nearest(_snapshot.piles, tapped, to_screen, REACH)
	var target := _nearest_target(pile, shield, thing, crew, tapped, to_screen)
	return target if not target.is_empty() else _target("shield", _dome_at(at, tapped, to_screen))


func _nearest_target(pile: Dictionary, shield: Dictionary, from_feature: Dictionary, crew: Dictionary,
		tapped: Vector2, to_screen: Callable) -> Dictionary:
	var things := [pile, shield, from_feature, crew].filter(func(thing: Dictionary) -> bool: return not thing.is_empty())
	var closest := _nearest(things, tapped, to_screen, INF)
	if closest.has("feature"):
		return closest
	return _target("pile" if closest == pile else "shield" if closest == shield else "crew", closest)


## The shield whose dome, or the ground it covers, is under a tap. Nothing if there is none.
func _dome_at(at: Vector2i, tapped: Vector2, to_screen: Callable) -> Dictionary:
	# Half a circle, facing the camera, is the outline of a dome as it is seen.
	var up := Vector3(0.0, cos(MapCamera.PITCH), sin(MapCamera.PITCH))
	for shield: Dictionary in _snapshot.shields:
		if Vector2(at.x - shield.x, at.y - shield.y).length() <= shield.radius:
			return shield
		var middle := Ground.to_world(shield.x, shield.y)
		var radius: float = shield.radius / Ground.UNITS_PER_METRE
		var outline := PackedVector2Array()
		for corner in 13:
			var turn := PI * corner / 12.0
			outline.append(to_screen.call(middle + (Vector3.RIGHT * cos(turn) + up * sin(turn)) * radius))
		if Geometry2D.is_point_in_polygon(tapped, outline):
			return shield
	return {}


func _is_at(crew: Dictionary, thing: Dictionary) -> bool:
	return (not crew.is_empty() and not thing.is_empty()
			and Vector2(crew.x - thing.x, crew.y - thing.y).length() <= SAME_PLACE)


## What features have on the map that can be touched. The list of the map has more, such as what is
## in the shelter.
func _things_in_sight() -> Array:
	return feature_things.call().filter(func(thing: Dictionary) -> bool: return not thing.get("hidden", false))


## Something from the snapshot as a target, or nothing for nothing.
func _target(kind: String, thing: Dictionary) -> Dictionary:
	if thing.is_empty():
		return {}
	return {"kind": kind, "id": thing.get("id", 0), "x": thing.x, "y": thing.y}


## What a pile holds, and what cooling will soon take from it.
func _describe(pile: Dictionary) -> String:
	if pile.get("scrap", false):
		return tr("screen.pile.scrap").format({"metal": pile.metal})
	if pile.get("vent", false):
		return VentWords.open(_snapshot, steps_per_second)
	var cools: bool = pile.cools_at_step != null and pile.rare_metal_after_cooling < pile.rare_metal
	var text := tr("screen.pile.cooling" if cools else "screen.pile.steady")
	var words := {"metal": pile.metal, "rare": pile.rare_metal}
	if cools:
		words["rare_later"] = pile.rare_metal_after_cooling
		words["seconds"] = ceili(float(pile.cools_at_step - _snapshot.step) / steps_per_second)
	if pile.get("cracked", false):
		text += " " + tr("weather.cold_snap.cracked")
	if pile.get("dusted", false):
		text += " " + tr("weather.dust_storm.dusted")
	return text.format(words)


## Crews that can be touched. A sheltered crew is out of sight, and has its button.
func _crews_in_sight() -> Array:
	return _snapshot.crews.filter(func(crew: Dictionary) -> bool: return not CrewShape.is_sheltered(crew))


## The thing closest to a tap, if it is within reach, or nothing.
func _nearest(things: Array, tapped: Vector2, to_screen: Callable, reach: float) -> Dictionary:
	var nearest := {}
	for thing: Dictionary in things:
		var distance := _distance(thing, tapped, to_screen)
		if distance < reach:
			reach = distance
			nearest = thing
	return nearest


## How far a tap is from the edge of something as it is drawn. Below 0 on the thing itself.
func _distance(thing: Dictionary, tapped: Vector2, to_screen: Callable) -> float:
	var place := Ground.to_world(thing.x, thing.y)
	var size := _drawn_size(thing)
	var foot: Vector2 = to_screen.call(place)
	var top: Vector2 = to_screen.call(place + Vector3.UP * size.y)
	var side: Vector2 = to_screen.call(place + Vector3.RIGHT * size.x)
	return Geometry2D.get_closest_point_to_segment(tapped, foot, top).distance_to(tapped) - foot.distance_to(side)


## About how wide, from the middle, and how tall something is drawn, in metres. Crews count as
## larger than they are, because people are small.
func _drawn_size(thing: Dictionary) -> Vector2:
	if thing.has("feature"):
		return Vector2(thing.width, thing.height)
	if thing.has("task"):
		return Vector2(1.8, 5.0 if thing.health > 0 else 1.0)
	if thing.has("ready_at_step"):
		return Vector2(1.6, 4.0)
	return Vector2(1.5 + 0.7 * thing.size, 1.0)


func _order_crew(command: Dictionary) -> void:
	if choice != Choice.CREW:
		notice_wanted.emit(tr("screen.crew.choose"))
		return
	command["crew"] = chosen
	_give(command)


func _give(command: Dictionary, words := "") -> void:
	words_if_taken = words
	command_given.emit(command)
	words_if_taken = ""


func _give_hint(text: String) -> void:
	_hint = text
	if not text.is_empty():
		notice_wanted.emit(text)


func _choose(what: Choice, id: int, feature: RegionFeature = null) -> void:
	if not _hint.is_empty():
		notice_outdated.emit(_hint)
		_hint = ""
	choice = what
	chosen = id
	_others.clear()
	placing = feature if what == Choice.PLACE else null
	_thing_of = feature if what == Choice.THING else null
	looks_closer = false
	if adding:
		adding = false
	else:
		choice_changed.emit()


func _find(things: Array, id: int) -> Dictionary:
	for thing: Dictionary in things:
		if thing.id == id:
			return thing
	return {}
