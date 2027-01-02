class_name AuditReceipt
extends RefCounted
## Chooses the lines of Tally's receipt for a run that has ended, from the rules in
## res://text/receipt.json.
##
## Only reads what it is given, so it cannot change a run. The same run always gets the same one.

const FILE := "res://text/receipt.json"
const WON := "survived"

static var _from_file := {}


## The receipt for the run that `event`, a `run_ended`, ends. Nothing if `sim`, which is a SimLink,
## keeps no `ledger` of what happened.
static func for_run(sim: Object, event: Dictionary) -> Dictionary:
	var ledger: Object = sim.get(&"ledger")
	if ledger == null:
		return {}
	var totals: Dictionary = ledger.totals()
	return make(totals, totals.get("biome", ""), event.outcome, str(sim.snapshot().seed).to_int())


## The lines of the receipt, each with `text`, which is a key, and `value`, which is a key or a
## number, and its `verdict`, which is a key.
##
## `counts` holds what happened in the whole run, by name. One that is missing is 0. With `partial`
## in it, some of the run is not in them, and nothing is said that needs all of it.
## `land` is the kind of land, or empty.
static func make(counts: Dictionary, land: String, outcome: String, run_seed: int, rules := shipped_rules()) -> Dictionary:
	var won := outcome == WON
	var all: bool = not counts.get("partial", false)
	var fitting: Array = rules.facts.filter(func(fact: Dictionary) -> bool: return _fits(fact, counts, won, all))
	var chosen: Array = fitting.filter(func(fact: Dictionary) -> bool: return fact.get("always", false))
	var others: Array = fitting.filter(func(fact: Dictionary) -> bool: return not fact.get("always", false))
	var random := RandomNumberGenerator.new()
	random.seed = run_seed
	var room: int = rules.most_lines - (1 if rules.lands.has(land) else 0)
	while chosen.size() < room and not others.is_empty():
		chosen.append(others.pop_at(random.randi_range(0, others.size() - 1)))
	var lines: Array[Dictionary] = []
	# In the order of the file, so that receipts are easy to compare.
	for fact: Dictionary in rules.facts:
		if fact in chosen:
			lines.append({"text": fact.key, "value": str(int(counts[fact.count])) if fact.has("count") else fact.key + ".value"})
	if rules.lands.has(land):
		lines.append({"text": rules.lands[land], "value": rules.lands[land] + ".value"})
	var verdict := "lost"
	if won:
		verdict = "won" if all and counts.get("casualties", 0) == 0 else "won_with_casualties"
	return {"lines": lines, "verdict": rules.verdicts[verdict]}


static func shipped_rules() -> Dictionary:
	if _from_file.is_empty():
		_from_file = JSON.parse_string(FileAccess.get_file_as_string(FILE))
	return _from_file


static func _fits(fact: Dictionary, counts: Dictionary, won: bool, all: bool) -> bool:
	if fact.get("won", won) != won:
		return false
	if fact.get("about_people", false) and counts.get("casualties", 0) > 0:
		return false
	if fact.has("none_of"):
		return all and counts.get(fact.none_of, 0) == 0
	return counts.get(fact.count, 0) > 0
