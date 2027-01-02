class_name SupplyFeature
extends RegionFeature
## Orders for supplies, and the relief crews that come for them. The buttons stand in the panel of
## the outpost, in `LevelPanel`. This tells what came and who leaves.

var _snapshot := {}
var _steps_per_second := 1


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("supply_orders")


func clear() -> void:
	_snapshot = {}


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	_steps_per_second = steps_per_second


## Beside the hourglass. In the calm the word says what that means. Later the task matters more,
## until the crew is about to leave.
func crew_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.has("relief") and crew.health > 0 and (crew.relief != "here" or _snapshot.phase == "calm"):
			found[crew.id] = tr("supply.note." + crew.relief)
	return found


## Where the word has no room, the hourglass says it alone.
func short_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	for id in crew_notes():
		found[id] = ""
	return found


func words_for_crew(id: int) -> String:
	return SupplyWords.of_crew(_find(id))


func show_event(event: Dictionary) -> void:
	match event.type:
		"supply_order_filled" when event.reward == "metal":
			notice_wanted.emit(tr("supply.metal_came").format(
					{"count": event.count, "goods": ChainWords.goods(event.goods), "metal": event.metal}))
		"shield_ordered":
			notice_wanted.emit(tr("supply.shield_came").format(
					{"count": event.count, "goods": ChainWords.goods(event.goods), "rare": event.rare_metal_saved}))
		"relief_arrived":
			notice_wanted.emit(tr("supply.relief_came").format({"crew": event.name}))
		"relief_leaves_soon":
			var seconds := MapTargets.seconds(event.leaves_at_step - event.step, _steps_per_second)
			news_wanted.emit(tr_n("supply.leaves_soon", "supply.leaves_soon.many", seconds).format(
					{"crew": _name_of(event.crew), "seconds": seconds}))
		"relief_goes_home":
			news_wanted.emit(tr("supply.goes_home").format({"crew": _name_of(event.crew)}))
		"relief_left":
			news_wanted.emit(tr("supply.left_down" if event.down else "supply.left").format({"crew": event.name}))


func _find(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}


func _name_of(id: int) -> String:
	return _find(id).get("name", tr("screen.crew.unknown"))
