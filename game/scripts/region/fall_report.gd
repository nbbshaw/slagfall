class_name FallReport
## Collects what one fall did, and says why, so that players can explain their losses.

var _lines: Array[String] = []
## The lines that are about the pad.
var _pad_lines: Array[String] = []
var _fall := 1
## For each fall that hurt the pad in this run: the health it lost, and every reason.
var _pad_losses: Dictionary[int, Dictionary] = {}
## What shields saved. A name appears once however often it was saved.
var _saved: Array[String] = []
## Names of the crews that were safe at the pad.
var _sheltered: Array[String] = []
var _stopped := 0
## The health that shields lost to slag that landed beside them.
var _paid := 0
## The health that enemies took from the pad since the last report, and in the whole run.
var _enemies_took := 0
var _enemies_took_in_run := 0
## Enemies also come between two falls. What they do once the report was shown is kept here
## for the next one.
var _is_told := false
var _enemies_took_since := 0
var _lines_since: Array[String] = []
var _next_is_partial := false
## Whether part of the last fall, or of the run, came before a saved run was opened.
var _fall_is_partial := false
var _run_is_partial := false


func start_run() -> void:
	_forget_since()
	start_fall(1)
	_pad_losses.clear()
	_enemies_took_in_run = 0
	_run_is_partial = false


## Begins in the middle of a run that was opened from a save. With enemies, something can
## have happened before the fall as well.
func continue_run(fall: int, phase: String, has_enemies := false) -> void:
	start_run()
	start_fall(fall)
	_fall_is_partial = phase == "fall" or (has_enemies and phase == "warning" and fall > 1)
	_next_is_partial = has_enemies and (phase == "salvage" or (phase == "calm" and fall > 1))
	_is_told = phase in ["salvage", "calm"]
	_run_is_partial = fall > 1 or phase in ["fall", "salvage"]


## Forgets the last fall, but not what the pad has lost in the run, nor what enemies did since
## the last report.
func start_fall(fall: int) -> void:
	_fall = fall
	_lines.clear()
	_pad_lines.clear()
	_saved.clear()
	_sheltered.clear()
	_stopped = 0
	_paid = 0
	_enemies_took = _enemies_took_since
	_lines.append_array(_lines_since)
	_fall_is_partial = _next_is_partial
	_forget_since()


## The report of this fall was shown. What enemies do from now on belongs to the next one.
func end_fall() -> void:
	_is_told = true


## `crew_names` gives the name for each crew's id.
func add(event: Dictionary, crew_names: Dictionary) -> void:
	match event.type:
		"shield_held":
			_stopped += 1
		"pad_saved":
			_add_once(_saved, tr("screen.report.the_pad"))
		"crew_saved":
			# What walls did is for their own lines to say.
			if event.reason != "wall":
				_add_once(_sheltered if event.reason == "shelter" else _saved, _crew(event, crew_names))
		"shield_failed":
			_lines.append(tr("screen.report.shield_failed.%d" % _size(event)))
		"shield_took_blast":
			_paid += event.damage
			if event.health == 0:
				_lines.append(tr("screen.report.shield_broke_beside.%d" % _size(event)))
		"pad_damaged":
			_pad_lines.append(_loss("pad_damaged", event, crew_names))
			_lines.append(_pad_lines[-1])
			var loss: Dictionary = _pad_losses.get_or_add(_fall, {"damage": 0, "reasons": []})
			loss.damage += event.damage
			if event.cover not in loss.reasons:
				loss.reasons.append(event.cover)
		"crew_hurt":
			_lines.append(_loss("crew_down" if event.health == 0 else "crew_hurt", event, crew_names))
		"enemy_hit_pad":
			if _is_told:
				_enemies_took_since += event.damage
			else:
				_enemies_took += event.damage
			_enemies_took_in_run += event.damage
		"enemy_hit_crew":
			if event.health == 0:
				_add_any_time(tr("waves.report.crew_down").format({"crew": _crew(event, crew_names)}))
		"explosion_hurt_crew":
			if event.health == 0:
				_add_any_time(tr("stores.report.crew_down").format({"crew": _crew(event, crew_names)}))
		"explosion_hurt_shield":
			if event.health == 0:
				_add_any_time(tr("stores.report.shield_broke"))


## `more` is how many losses others add to the report.
func title(more := 0) -> String:
	if _fall_is_partial:
		return tr("screen.report.partial_fall").format({"fall": _fall})
	var losses := _lines.size() + (1 if _enemies_took > 0 else 0) + more
	if losses == 0:
		return tr("screen.report.no_losses").format({"fall": _fall})
	return tr_n("screen.report.loss", "screen.report.losses", losses).format({"fall": _fall, "count": losses})


## `more` is as for `title`.
func text(more := 0) -> String:
	var all := _lines.duplicate()
	# Hot slag lies there for the first time as this opens. Later, a player knows.
	if _fall == 1:
		all.push_front(tr("screen.rare_metal"))
	if _fall_is_partial:
		all.push_front(tr("screen.report.since_continue"))
	if _enemies_took > 0:
		all.append(tr("waves.report.pad").format({"damage": _enemies_took}))
	elif _lines.is_empty() and more == 0:
		all.append(tr("screen.report.nothing_hurt"))
	if _stopped > 0:
		all.append(tr_n("screen.report.stopped_one", "screen.report.stopped_many", _stopped).format({"count": _stopped}))
	if _paid > 0:
		all.append(tr("screen.report.shields_paid").format({"damage": _paid}))
	if not _saved.is_empty():
		all.append(tr("screen.report.shields_saved").format({"names": _list(_saved)}))
	if not _sheltered.is_empty():
		all.append(tr("screen.report.sheltering_saved").format({"names": _list(_sheltered)}))
	return "\n".join(all)


## What hurt the pad in the whole run, and whatever else the last fall did.
func run_text() -> String:
	var all: Array[String] = []
	if _run_is_partial:
		all.append(tr("screen.report.since_continue"))
	for fall in _pad_losses:
		var loss := _pad_losses[fall]
		var reasons: Array = loss.reasons.map(func(cover: String) -> String: return tr("screen.report.reason." + cover))
		all.append(tr("screen.report.fall_hurt_pad").format(
				{"fall": fall, "damage": loss.damage, "reasons": tr("screen.list.reasons").join(reasons)}))
	if _enemies_took_in_run > 0:
		all.append(tr("waves.report.run").format({"damage": _enemies_took_in_run}))
	elif _pad_losses.is_empty():
		all.append(tr("screen.report.pad_never_hurt"))
	for line in _lines + _lines_since:
		if line not in _pad_lines:
			all.append(line)
	return "\n".join(all)


func _forget_since() -> void:
	_is_told = false
	_enemies_took_since = 0
	_lines_since.clear()
	_next_is_partial = false


## A whole sentence for each kind of loss, reason and size, because other languages
## cannot put one together from the same pieces.
func _loss(what: String, event: Dictionary, crew_names: Dictionary) -> String:
	return tr("screen.report.%s.%s.%d" % [what, event.cover, _size(event)]).format(
			{"crew": _crew(event, crew_names), "damage": event.damage})


func _crew(event: Dictionary, crew_names: Dictionary) -> String:
	return crew_names.get(event.get("crew"), tr("screen.crew.unknown"))


func _list(names: Array[String]) -> String:
	return tr("screen.list.names").join(names)


## For harm that enemies can also do between two falls.
func _add_any_time(line: String) -> void:
	(_lines_since if _is_told else _lines).append(line)


func _add_once(names: Array[String], what: String) -> void:
	if what not in names:
		names.append(what)


## Slag that a beacon called can be larger than huge. The report has no other word for it.
func _size(event: Dictionary) -> int:
	return mini(event.size, FallForecast.HUGE)
