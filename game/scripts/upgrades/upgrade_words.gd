class_name UpgradeWords
## What the game says about upgrades.


## The name of a part. One without a name yet shows what the simulation calls it.
static func title(upgrade: String) -> String:
	var key := "upgrades.part." + upgrade
	var words := _tr(key)
	return upgrade.capitalize() if words == key else words


## A line that says what is fitted to one thing, or nothing.
static func fitted(snapshot: Dictionary, on: String, id: int) -> String:
	var upgrade := UpgradeParts.on(snapshot, on, id)
	return "" if upgrade.is_empty() else "\n" + _tr("upgrades.has").format({"part": title(upgrade)})


## For the button that pays for a part.
static func price(part: Dictionary) -> String:
	return _tr("upgrades.fit" if part.rare_metal == 0 else "upgrades.fit_with_rare").format(
			{"metal": part.metal, "rare": part.rare_metal})


## What becomes better or worse than it is `now`, as a short sentence for each.
static func changes(part: Dictionary, now: Dictionary) -> String:
	var lines: Array[String] = []
	_add(lines, part, now, "radius", "upgrades.wider", "upgrades.narrower")
	_add(lines, part, now, "speed_per_second", "upgrades.faster", "upgrades.slower")
	_add(lines, part, now, "hot_gather_percent", "upgrades.cuts_faster", "upgrades.cuts_slower")
	_add(lines, part, now, "work_percent", "upgrades.works_faster", "upgrades.works_slower")
	_add(lines, part, now, "takes_percent", "upgrades.takes_more", "upgrades.takes_less")
	_add(lines, part, now, "damage_per_second", "upgrades.hits_harder", "upgrades.hits_softer")
	_add(lines, part, now, "reach", "upgrades.reaches_further", "upgrades.reaches_less_far")
	_add(lines, part, now, "max_health", "upgrades.more_health", "upgrades.less_health")
	_add(lines, part, now, "damage_per_size", "upgrades.weaker." + part.on, "upgrades.tougher." + part.on)
	return " ".join(lines)


static func _add(lines: Array[String], part: Dictionary, now: Dictionary, what: String, more: String, less: String) -> void:
	# Crews have no radius, and only they walk.
	if not part.has(what) or not now.has(what) or now[what] == 0:
		return
	var percent := roundi(100.0 * part[what] / now[what]) - 100
	if percent != 0:
		lines.append(_tr(more if percent > 0 else less).format({"percent": absi(percent)}))


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
