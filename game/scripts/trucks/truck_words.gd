class_name TruckWords
## What the game says about trucks, in whole sentences.


static func title(id: int) -> String:
	return _tr("trucks.title").format({"number": id})


## What a truck is good for, beside its price. One truck alone hardly helps, so this says how
## many crews still have none.
static func about(snapshot: Dictionary) -> String:
	var trucks: Dictionary = snapshot.trucks
	var words := _tr("trucks.about").format({"road": times(trucks.road_speed_percent), "open": times(trucks.open_speed_percent)})
	if snapshot.crews.any(func(crew: Dictionary) -> bool: return crew.has("load")):
		words += " " + _tr("trucks.carries_more")
	return words + " " + _tr("trucks.for_vents" if snapshot.has("vents") else "trucks.one_each").format({"trucks": trucks.placed.size(), "crews": snapshot.crews.size()})


## How a truck without a driver is, for the panel and for the list of the map.
static func state(truck: Dictionary) -> String:
	return _tr("trucks.state.broken" if truck.health == 0 else "trucks.state.free").format(
			{"truck": title(truck.id), "health": truck.health, "max_health": truck.max_health})


## What a truck costs, with rare metal only where it costs some.
static func price(key: String, snapshot: Dictionary) -> String:
	var rare: int = snapshot.trucks.get("truck_rare_metal_cost", 0)
	return _tr(key + ".rare" if rare > 0 else key).format({"metal": snapshot.trucks.truck_metal_cost, "rare": rare})


## 300 percent is 3 times, and 150 percent 1.5 times.
static func times(percent: int) -> String:
	return String.num(percent / 100.0, 1).trim_suffix(".0")


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
