extends "screen_test.gd"
## Tally's site audit receipt, at the end of the report on a run.

const LANDS: Array[String] = ["canyon", "fungus_forest", "glass_desert", "megastructure", "polar_ice", "slag_sea"]
const BUSY := {"guns_clicked_empty": 4, "orders_refused": 11, "nests_hit_by_slag": 2, "belts_cut": 7, "trucks_broken": 1,
		"slag_cooled": 23, "shields_held_large": 5, "audits_passed": 1, "food_ran_out_count": 2}


## Stands in for SimLink, and for the ledger it keeps.
class Run:
	var ledger: Object
	var counts := {}

	func snapshot() -> Dictionary:
		return {"seed": "-7"}

	func totals() -> Dictionary:
		return counts


func test_it_reads_the_ledger_of_the_run() -> void:
	var run := Run.new()
	var event := {"type": "run_ended", "outcome": "survived"}
	_check(AuditReceipt.for_run(run, event).is_empty(), "without a ledger there is no receipt")
	var ledger := Run.new()
	ledger.counts = BUSY.merged({"biome": "canyon", "partial": false, "casualties": 0})
	run.ledger = ledger
	_check(AuditReceipt.for_run(run, event) == AuditReceipt.make(BUSY, "canyon", "survived", -7), "with one it is about that run")


func test_every_count_has_its_line() -> void:
	for count: String in BUSY:
		var receipt := AuditReceipt.make({count: 3}, "", "pad_lost", 1)
		_check(receipt.lines.size() == 1 and receipt.lines[0] == {"text": "receipt." + count, "value": "3"}, "%s alone gives %s" % [count, receipt.lines])
		_check(tr("receipt." + count) != "receipt." + count, count + " has words")
	_check(AuditReceipt.make({"belts_cut": 0}, "", "pad_lost", 1).lines.is_empty(), "nothing is said of what never happened")
	# Counts that were read from a file are not whole numbers.
	_check(AuditReceipt.make({"belts_cut": 3.0}, "", "pad_lost", 1).lines[0].value == "3", "a count never shows a fraction")


func test_every_land_has_its_line() -> void:
	for outcome: String in ["survived", "pad_lost", "not_secured"]:
		for land in LANDS:
			for run_seed in 20:
				var lines: Array = AuditReceipt.make(BUSY, land, outcome, run_seed).lines
				_check(lines.size() == 4, "a busy run fills the receipt in %s" % land)
				_check(lines[-1].text == "receipt." + land, "its last line is about %s" % land)
				var about_land := lines.filter(func(line: Dictionary) -> bool: return line.text.trim_prefix("receipt.") in LANDS)
				_check(about_land.size() == 1, "and no other line is about land")
				_check(tr(lines[-1].value) != lines[-1].value, "%s has a value" % land)
	for land: String in ["", "caves"]:
		_check(AuditReceipt.make(BUSY, land, "pad_lost", 1).lines.size() == 4, "without a line for the land, others fill it")


func test_the_same_run_gets_the_same_receipt() -> void:
	var seen := {}
	for run_seed in 60:
		var receipt := AuditReceipt.make(BUSY, "canyon", "pad_lost", run_seed)
		_check(receipt == AuditReceipt.make(BUSY, "canyon", "pad_lost", run_seed), "seed %d always gives the same" % run_seed)
		for line: Dictionary in receipt.lines:
			seen[line.text] = true
	_check(seen.size() == BUSY.size() + 1, "every line has its turn in some run: %s" % [seen.keys()])


func test_verdicts_and_the_dead() -> void:
	_check(AuditReceipt.make({}, "", "survived", 1).verdict == "receipt.verdict.won", "a win without a death")
	_check(AuditReceipt.make({"casualties": 2}, "", "survived", 1).verdict == "receipt.verdict.won_with_casualties", "a win with one")
	for outcome: String in ["pad_lost", "not_secured"]:
		for dead: int in [0, 2]:
			_check(AuditReceipt.make({"casualties": dead}, "", outcome, 1).verdict == "receipt.verdict.lost", outcome + " is a loss")
	_check(_keys(AuditReceipt.make({}, "", "survived", 1)) == ["receipt.no_casualties"], "a win says that nobody died")
	_check(_keys(AuditReceipt.make({}, "", "pad_lost", 1)).is_empty(), "a loss does not")
	for run_seed in 40:
		var keys := _keys(AuditReceipt.make(BUSY.merged({"casualties": 2}), "slag_sea", "survived", run_seed))
		_check("receipt.casualties" in keys, "the dead are always named")
		for joke: String in ["receipt.no_casualties", "receipt.orders_refused", "receipt.food_ran_out_count"]:
			_check(joke not in keys, "no %s beside them" % joke)
	# Part of a run that was opened from a save may be unknown.
	var partial := AuditReceipt.make({"partial": true}, "", "survived", 1)
	_check(partial.lines.is_empty() and partial.verdict == "receipt.verdict.won_with_casualties", "it never claims what nobody knows")


func test_only_the_end_of_a_run_shows_it() -> void:
	_new_paused_run()
	var receipt := AuditReceipt.make(BUSY, "slag_sea", "pad_lost", 1)
	hud.report.show_report("The end", "Facts.", true, receipt)
	_check(_control("Receipt").visible, "the end shows it")
	_check(_control("ReceiptLines").get_child_count() == 4, "with its lines")
	_check(hud.report.button.is_visible_in_tree() and not _control("ReportScroll").is_ancestor_of(hud.report.button),
			"Play again does not scroll away with it")
	hud.report.show_report("Fall 1", "Facts.", false)
	_check(not _control("Receipt").visible, "the report on a fall does not")
	Settings.write(JokeSection.SECTION, JokeSection.JOKES, 0)
	hud.report.show_report("The end", "Facts.", true, receipt)
	_check(not _control("Receipt").visible, "nor does the end for a player without jokes")
	Settings.write(JokeSection.SECTION, JokeSection.JOKES, JokeSection.NORMAL)
	hud.report.hide()


func test_it_fits_phones_and_large_text() -> void:
	_new_paused_run()
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360), Vector2i(937, 421), Vector2i(1280, 720)]:
			tree.root.size = size
			for land in LANDS:
				var receipt := AuditReceipt.make({"slag_cooled": 23, "belts_cut": 7}, land, "survived", 3)
				hud.report.show_report("The outpost survived every fall", "Facts.\n".repeat(5), true, receipt)
				for frame in 8:
					await tree.process_frame
				var when := "%s, %d%% text at %s" % [land, roundi(factor * 100), size]
				var view_of_it := _control("Receipt").get_global_rect()
				var scroll := _control("ReportScroll").get_global_rect()
				_check(view_of_it.position.x >= scroll.position.x and view_of_it.end.x <= scroll.end.x, "it is no wider than the report: " + when)
				_check(scroll.end.x <= size.x, "the report stays on the screen: " + when)
				for label: Label in _control("Receipt").find_children("*", "Label", true, false):
					var words := label.get_global_rect()
					_check(words.position.x >= view_of_it.position.x - 1 and words.end.x <= view_of_it.end.x + 1, "%s is inside it: %s" % [label.text, when])
					_check(label.get_visible_line_count() == label.get_line_count(), "%s is whole: %s" % [label.text, when])
				_control("ReportScroll").scroll_vertical = 100000
				await tree.process_frame
				_check(scroll.grow(1).encloses(_control("ReceiptVerdict").get_global_rect()) or _control("ReceiptVerdict").size.y > scroll.size.y,
						"the verdict can be scrolled to: " + when)
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func _keys(receipt: Dictionary) -> Array:
	return receipt.lines.map(func(line: Dictionary) -> String: return line.text)
