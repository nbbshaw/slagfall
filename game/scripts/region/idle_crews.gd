class_name IdleCrews
extends RefCounted
## Crews that wait for an order while there is time to work, and the metal that they could fetch.


static func is_idle(crew: Dictionary, snapshot: Dictionary) -> bool:
	return crew.task == "idle" and crew.health > 0 and snapshot.outcome == null and snapshot.phase in ["calm", "salvage"]


## For a player who lacks metal: who is idle, and how much lies outside. Nothing if either is missing.
static func advice(snapshot: Dictionary) -> String:
	var names: Array = snapshot.crews.filter(func(crew: Dictionary) -> bool: return is_idle(crew, snapshot)).map(
			func(crew: Dictionary) -> String: return crew.name)
	var metal: int = snapshot.piles.reduce(func(sum: int, pile: Dictionary) -> int: return sum + pile.metal, 0)
	if names.is_empty() or metal == 0:
		return ""
	return str(TranslationServer.translate_plural("screen.crew.idle", "screen.crew.idle.many", names.size())).format(
			{"crews": Orders.names_of(names), "metal": metal})
