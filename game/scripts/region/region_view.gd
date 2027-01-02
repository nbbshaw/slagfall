class_name RegionView
extends Node3D
## Draws the simulation's snapshot and events in plain shapes. Decides nothing.

## Heights that keep flat shapes from flickering into each other.
const CRATER_HEIGHT := 0.05
## The pad is sunk into the ground, so that landing zones show on top of it.
const PAD_HEIGHT := 0.1
const ZONE_HEIGHT := 0.25
const FLASH_HEIGHT := 0.35
## How long a glow stays after the last repair, which comes once a second at normal speed.
const GLOW_SECONDS := 1.6
## Within this many metres, the same words are shown only once at a time.
const SAME_WORDS_APART := 16.0
## A finger may miss a badge by this much, in layout units.
const BADGE_REACH := 4.0
## How far the ring around new metal reaches, in metres. The one of a hint lies around it.
const NEW_RING := 4.0

var _crews: Dictionary[int, CrewShape] = {}
var _shields: Dictionary[int, ShieldShape] = {}
var _piles: Dictionary[int, MeshInstance3D] = {}
var _zones: Dictionary[int, Node3D] = {}
## What is drawn of each zone that is a rough area. It lasts when areas join or part.
var _areas_shown: Dictionary[int, Dictionary] = {}
var _craters := Node3D.new()
var _pad: Node3D
var _pad_top: Node3D
## In metres.
var _pad_radius := 0.0
var _pad_label: MapLabel
## Crews that have gathered metal since their last order.
var _gatherers: Dictionary[int, bool] = {}
## Metal that slag uncovered and no crew has reached yet.
var _uncovered: Array[int] = []
var _step := -1
## Whether metal has to be carried home before it counts.
var _carrying := false
var _crew_chosen := false
var _part_step := 0.0
## Balls and rings that brighten and fade. FlashLimit allows each one.
var _flashes := Node3D.new()
## Steady rings where crews repair, by simulation position.
var _glows: Dictionary[Vector2i, MeshInstance3D] = {}
## Draws landings, craters and piles instead of the plain shapes. Null while Looks.models is off.
var _slag: SlagEffects
## Shadows and glow on the ground. Null unless both Looks.models and Looks.land are on.
var _light: RegionLight
## How far slag of size 1 does harm, in metres. Every size does harm that many times as far.
var _blast_per_size := 0.0
## Gives the parts of the screen that lie under a panel or a button.
var covered := func() -> Array[Rect2]: return []
## Gives the part of the screen without cameras and rounded corners.
var safe_part := func() -> Rect2: return Rect2()
## Gives the words on the map that belong to features.
var feature_labels := func() -> Array: return []
## How far what a feature has at a place reaches, in metres. Takes the place and the snapshot.
var feature_width := Callable()
## Gives what features have standing on the ground, for its shadow: `standing` and `crowds`.
var feature_things := func() -> Dictionary[String, Node3D]: return {}
var feature_crowds := func() -> Dictionary[Mesh, Dictionary]: return {}
## Gives the landing zones whose size a feature says itself.
var named_zones := func() -> Array: return []
## Whether the run stands still, so that nobody walks.
var is_paused := func() -> bool: return false
## Gives the places that enemies come from now.
var ways_in := func() -> Array[Vector3]: return []
## Where a shield covers the outpost from, while the player places one.
var _reach: ShieldReach
## Points to landing zones and enemies outside the view. Set by whoever owns the map.
var pointers: ZonePointers
## Words that rise from the map now.
var _rising: Array = []
## How many times as fast a crew with a charge gathers.
var _charge_times := 1
## That part of the snapshot, for the words over a gun that loads.
var _buildings := {}
## The step and the zone of the last slag that something was saved from.
var _last_saved := Vector2i(-1, -1)
## The settings that the shields and landing zones were made with: colours and movement.
var _made_with := _look()


func _ready() -> void:
	add_child(_craters)
	add_child(_flashes)
	# Made with the map, because loading its models at the first landing would be felt.
	if Looks.models:
		_slag = SlagEffects.new()
		_slag.draws_craters = false
		add_child(_slag)


## Draws moving things part of the way, from 0 to 1, between the last two steps.
func draw(part_step: float) -> void:
	_part_step = part_step
	for crew: CrewShape in _crews.values():
		crew.draw(part_step)
	if _light != null and not FrameSaver.saving:
		_light.show_things(_standing_things())
		_light.show_crowds(feature_crowds.call())
	_spread_labels()


## Keeps the words that a player decides by from covering each other.
func _spread_labels() -> void:
	var camera := get_viewport().get_camera_3d()
	# While nothing moves, this would only cost battery.
	if camera == null or _pad == null or FrameSaver.saving:
		return
	var named: Array = named_zones.call()
	for zone in _zones:
		(_zones[zone].get_child(0) as MapLabel).visible = zone not in named
		_clear_ring(_zones[zone], camera)
	# While slag is on its way, sizes and crews matter more than numbers that the panel tells too.
	# The panel at the top has the same number.
	_pad_label.may_go = true
	for shield: ShieldShape in _shields.values():
		# Nobody has to act on a whole one, so its number never pushes others away or strays.
		shield.label.may_go = shield.is_whole()
	for label: MapLabel in _amounts():
		label.visible = _shows_amounts()
	# Zones come first and keep their places, so that nobody has to guess which one is meant.
	# Those that land within seconds go before the rough areas.
	var is_rough := func(zone: Node) -> bool: return zone.get_meta(&"place")[-1]
	var zones: Array = _zones.values().filter(func(zone: Node) -> bool: return not is_rough.call(zone)) + _zones.values().filter(is_rough)
	# Words for many at once must not push away the numbers of rare metal.
	var is_last := func(zone: Node) -> bool: return zone is RoughArea and zone.pieces > 1 and not _is_tight()
	var labels: Array = zones.filter(func(zone: Node) -> bool: return not is_last.call(zone)).map(func(zone: Node) -> Node: return zone.get_child(0))
	labels += _standing_numbers()
	var piles: Array = _piles.values().map(func(pile: Node) -> Node: return pile.get_child(0))
	# Rare metal comes first, because it is what is lost by waiting.
	var rare := piles.filter(func(label: Node) -> bool: return not label.get_meta("metal_only", true))
	var joined := zones.filter(is_last).map(func(zone: Node) -> Node: return zone.get_child(0))
	labels += rare + joined
	labels += _shields.values().map(func(shield: ShieldShape) -> MapLabel: return shield.label)
	labels.append(_pad_label)
	labels += feature_labels.call()
	labels += _amounts()
	var parts: Array[Rect2] = covered.call()
	if pointers != null:
		var places: Array[Vector3] = []
		for zone: Node3D in _zones.values():
			places.append(_middle_of(zone))
			# Areas drawn as one still bring a piece of slag each, and arrows count those.
			for more in range(1, zone.pieces if zone is RoughArea else 1):
				places.append(_middle_of(zone))
		pointers.follow(places, camera, parts, safe_part.call(), _pad_on_screen(camera), ways_in.call())
		parts.append_array(pointers.covers())
	MapLabel.spread(labels, camera, parts, safe_part.call())
	for crew: CrewShape in _crews.values():
		crew.number.follow()
	# The badges of other units.
	for label: MapLabel in labels:
		if label is CrewBadge:
			(label as CrewBadge).follow()


func _pad_on_screen(camera: Camera3D) -> Rect2:
	var middle := _pad.global_position
	if camera.is_position_behind(middle):
		return Rect2()
	var found := Rect2(camera.unproject_position(middle), Vector2.ZERO)
	for side: Vector3 in [Vector3.LEFT, Vector3.RIGHT, Vector3.FORWARD, Vector3.BACK]:
		if not camera.is_position_behind(middle + side * _pad_radius):
			found = found.expand(camera.unproject_position(middle + side * _pad_radius))
	return found


## Puts a zone's words above its ring where the ring is narrower than they are, because they
## would hide it. The words of a wider one stay in its middle.
func _clear_ring(zone: Node3D, camera: Camera3D) -> void:
	var words: MapLabel = zone.get_child(0)
	var radius: float = zone.get_meta(&"radius")
	var at := _middle_of(zone)
	if radius == 0.0 or camera.is_position_behind(at):
		return
	var middle := camera.unproject_position(words.global_position)
	var side := camera.unproject_position(at + camera.global_basis.x * radius)
	var size := words.font_size_on_map()
	var zoom := words._screen_units(camera)
	var above := 0.0
	if absf(side.x - middle.x) * 2.0 < size.x * zoom:
		var away := camera.global_basis.x.cross(Vector3.DOWN).normalized()
		var top := minf(camera.unproject_position(at + away * radius).y,
				camera.unproject_position(at - away * radius).y)
		above = roundf((middle.y - top) / zoom + size.y / 2.0)
	words.home = Vector2(0.0, above)


## The numbers of crews that stand still. The others would push the words about as they walk, so
## they count only in a pause.
func _standing_numbers() -> Array:
	return _crews.values().filter(func(crew: CrewShape) -> bool: return crew.standing or is_paused.call()).map(
			func(crew: CrewShape) -> MapLabel: return crew.number)


func show_crew_notes(notes: Dictionary[int, String]) -> void:
	for id: int in _crews:
		_crews[id].number.note = notes.get(id, "")


## Marks the crews that carry a charge.
func show_charges(carriers: Array) -> void:
	for id: int in _crews:
		_crews[id].number.has_charge = id in carriers


## Draws shadows and glow into this run's land. Comes after `clear`.
func light(ground: Ground, sun: DirectionalLight3D) -> void:
	_light = RegionLight.new(ground, sun)
	add_child(_light)


## Forgets everything drawn, for a new run.
func clear() -> void:
	var drawn: Array = _crews.values() + _shields.values() + _piles.values() + _zones.values()
	drawn += _craters.get_children() + _flashes.get_children() + _glows.values()
	if _pad != null:
		drawn.append(_pad)
	for node: Node in drawn:
		node.queue_free()
	show_reach(0, false)
	_pad = null
	_step = -1
	_crews.clear()
	_shields.clear()
	_piles.clear()
	_zones.clear()
	_areas_shown.clear()
	_glows.clear()
	_gatherers.clear()
	_uncovered.clear()
	if _slag != null:
		_slag.clear()
	if _light != null:
		_light.queue_free()
		_light = null


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	# The same step comes twice when an order is given while paused.
	var moved: bool = snapshot.step != _step
	if _step == -1:
		# A run that was saved has no events for these.
		for pile: Dictionary in snapshot.piles:
			if pile.get("uncovered", false):
				_uncovered.append(pile.id)
	_step = snapshot.step
	_charge_times = snapshot.get("charges", {}).get("gather_times", 1)
	_buildings = snapshot.get("buildings", {})
	_carrying = snapshot.crews.any(func(crew: Dictionary) -> bool: return crew.has("load"))
	if _made_with != _look():
		_made_with = _look()
		# They are made again below.
		_match(_shields, [], "id", Callable())
		_match(_zones, [], "zone", Callable())
	_show_pad(snapshot.pad)
	_match(_crews, snapshot.crews, "id", func(crew: Dictionary) -> Node3D: return CrewShape.new(crew))
	var drivers: Array = snapshot.get("trucks", {}).get("placed", []).map(func(truck: Dictionary) -> Variant: return truck.driver)
	for crew: Dictionary in snapshot.crews:
		_crews[crew.id].drives = crew.id in drivers
		_crews[crew.id].update(crew, moved)
		_crews[crew.id].fit(UpgradeParts.on(snapshot, "crew", crew.id))
		_crews[crew.id].draw(_part_step)
		_crews[crew.id].stand_beside(_width_at(crew, snapshot), crew.id, _shares_place(crew, snapshot))
	_match(_shields, snapshot.shields, "id", func(shield: Dictionary) -> Node3D: return ShieldShape.new(shield))
	var lacks_power: bool = snapshot.get("power", {}).get("is_short", false)
	for shield: Dictionary in snapshot.shields:
		_shields[shield.id].update(shield, _step, steps_per_second, lacks_power)
		_shields[shield.id].fit(UpgradeParts.on(snapshot, "shield", shield.id))
	_match(_piles, snapshot.piles, "id", _new_pile)
	_forget_uncovered(snapshot)
	for pile: Dictionary in snapshot.piles:
		_show_pile(pile)
	if _slag != null:
		_slag.show_piles(snapshot.piles)
	if _light != null:
		_light.show_piles(snapshot.piles, _slag.lump_meshes())
	var zones := RoughArea.joined(snapshot.zones, _areas_shown)
	for zone: Dictionary in zones:
		# The slag beacon can move one, and then it is drawn anew.
		if zone.zone in _zones and not _still_shows(_zones[zone.zone], zone):
			_zones[zone.zone].queue_free()
			_zones.erase(zone.zone)
	_match(_zones, zones, "zone", _new_zone)
	_areas_shown.clear()
	for zone: Dictionary in zones:
		if zone.get("rough", false):
			_follow_area(zone, steps_per_second)
		if zone.has("parts"):
			var label: MapLabel = _zones[zone.zone].get_child(0)
			label.text = RoughArea.words(zone.parts.size(), _largest(zone.parts, snapshot), _is_tight())
			continue
		_blast_per_size = zone.blast_radius / Ground.UNITS_PER_METRE / zone.likely_size
		var size := mini(zone.likely_size, FallForecast.HUGE)
		var words := tr("screen.map.size.short.%d" % size) if _is_tight() else tr("screen.map.size.%d" % size)
		if FallForecast.is_certain(zone):
			words = tr("screen.map.size.certain").format({"size": zone.likely_size})
		elif FallForecast.is_unknown(zone):
			words = tr("weather.dust_storm.size")
			size = 0
		elif FallForecast.hides_a_huge_one(snapshot):
			# Any of a shower's pieces may be the huge one, until it is down.
			words = tr("screen.map.size.unsure")
			size = 0
		if zone.get("rough", false):
			words = tr("rough.zone.%d" % size) if size > 0 and not _is_tight() else tr("rough.zone").format({"size": words})
		elif zone.has("lands_at_step"):
			words = tr("rough.zone_lands").format({"size": words, "seconds": RoughFeature.seconds_to(zone.lands_at_step, _step, steps_per_second)})
		(_zones[zone.zone].get_child(0) as MapLabel).text = words


## Whether another crew stands still in the very same place.
func _shares_place(crew: Dictionary, snapshot: Dictionary) -> bool:
	return crew.x == crew.target_x and crew.y == crew.target_y and snapshot.crews.any(
			func(other: Dictionary) -> bool: return other.id != crew.id and other.x == crew.x and other.y == crew.y \
					and other.target_x == other.x and other.target_y == other.y)


## How far the pile, shield or nest that a crew works on reaches from its middle, in metres.
func _width_at(crew: Dictionary, snapshot: Dictionary) -> float:
	if crew.x != crew.target_x or crew.y != crew.target_y:
		return 0.0
	for pile: Dictionary in snapshot.piles:
		if pile.x == crew.x and pile.y == crew.y:
			return _pile_radius(pile)
	for shield: Dictionary in snapshot.shields:
		if shield.x == crew.x and shield.y == crew.y:
			return ShieldShape.POST
	return feature_width.call(Vector2i(crew.x, crew.y), snapshot) if feature_width.is_valid() else 0.0


func _pile_radius(pile: Dictionary) -> float:
	return SlagEffects.lump_radius(pile.size) if _slag != null else 1.5 + 0.7 * pile.size


## The part of a crew that moves, for hanging things on it. Null when the crew is not drawn.
func crew_body(id: int) -> Node3D:
	return _crews[id].body if id in _crews else null


## The crew whose badge is at a place on the screen, or 0.
func crew_at_badge(at: Vector2) -> int:
	var camera := get_viewport().get_camera_3d()
	var found := 0
	var closest := INF
	for id in _crews:
		var badge := _crews[id].number
		if camera == null or not badge.is_visible_in_tree():
			continue
		var place := badge._rect_on_screen(camera)
		# One that is chosen can also be sent a short way, so its badge takes no more room than it shows.
		if not _crews[id].ring.visible:
			place = place.grow(BADGE_REACH)
		var distance := place.get_center().distance_to(at)
		if place.has_point(at) and distance < closest:
			closest = distance
			found = id
	return found


## Lights the rings under what is chosen. 0 means no shield.
func choose(crews: Array[int], shield: int) -> void:
	_crew_chosen = not crews.is_empty()
	for label: MapLabel in _amounts():
		label.visible = _shows_amounts()
	for id in _crews:
		_crews[id].choose(id in crews)
	for id in _shields:
		_shields[id].choose(id == shield)


## Shows from where that shield, or a new one, would cover the outpost. 0 means no shield.
func show_reach(shield: int, is_new: bool) -> void:
	if _reach != null:
		_reach.queue_free()
		_reach = null
	if _pad == null or _shields.is_empty():
		return
	var radius := 0.0
	if is_new:
		# Parts may have made some of them larger.
		radius = _shields.values().map(func(shape: ShieldShape) -> float: return shape.radius).min()
	elif shield in _shields:
		radius = _shields[shield].radius
	if radius > 0.0:
		_reach = ShieldReach.new(radius)
		_reach.position = Ground.to_world(roundi(_pad.position.x * Ground.UNITS_PER_METRE), roundi(_pad.position.z * Ground.UNITS_PER_METRE))
		add_child(_reach)


## Answers an event with something to see.
func show_event(event: Dictionary) -> void:
	_count_metal(event)
	if not (event.has("x") and event.has("y")):
		return
	var at := Ground.to_world(event.x, event.y)
	match event.type:
		"crew_ordered":
			_flash(at, 3.0, Palette.HULL_LIGHT, tr("screen.map.on_the_way"))
		"crew_arrived":
			_flash(at, 4.0, Palette.LAMP, tr("screen.map.arrived"))
		"crew_seeks_shelter":
			# The event says where it goes. The words belong over the crew.
			var crew := crew_body(event.crew)
			_say(crew.global_position if crew != null else at, tr("screen.map.seeks_shelter"), Palette.LAMP)
		"crew_lifted":
			_say(at, tr("fetching.map.lifted"), Palette.LAMP)
		"crew_put_down":
			_say(at, tr("fetching.map.put_down"), Palette.DANGER)
		"charge_taken":
			_say_once(at, tr("charges.map.taken"), Palette.LAMP)
		"charge_used":
			_say(at, tr("charges.map.used").format({"times": _charge_times}), Palette.LAMP)
		"gun_loaded":
			_say(at, GunWords.just_loaded(event.building, event.count, _buildings), Palette.LAMP)
		"crew_recovered":
			_say(at, tr("screen.map.recovered"), Palette.LAMP)
		"crew_awaits_treatment":
			_say(at, tr("screen.map.needs_treatment"), Palette.DANGER)
		"crew_hurt":
			_say(at, "-%d" % event.damage, Palette.DANGER)
			_flash(at, 5.0, Palette.DANGER)
		"pad_damaged":
			_say(at, tr("screen.map.pad_hurt").format({"damage": event.damage}), Palette.DANGER)
			_flash(at, 14.0, Palette.DANGER)
		"pad_repaired", "shield_repaired":
			_glow(Vector2i(event.x, event.y))
		"metal_gathered":
			_say_gain(at, event.metal, event.rare_metal)
		"truck_built":
			_flash(at, 14.0, Palette.LAMP, tr("trucks.map.new"))
		"truck_damaged":
			_say(at, tr("trucks.map.hurt").format({"damage": event.damage}), Palette.DANGER)
		"truck_repaired":
			_glow(Vector2i(event.x, event.y))
		"load_set_off":
			_say(at, tr("loads.map.home"), Palette.LAMP)
		"load_goes_on":
			_say(at, tr("loads.map.goes_on"), Palette.LAMP)
		"load_delivered":
			var gain := "loads.map.metal" if event.rare_metal == 0 else "loads.map.rare" if event.metal == 0 else "loads.map.both"
			_say(at, tr(gain).format({"metal": event.metal, "rare": event.rare_metal}),
					Palette.SLAG_CORE if event.rare_metal > 0 else Palette.HULL_LIGHT)
		"load_dropped":
			_say(at, tr("loads.map.dropped").format({"count": event.metal + event.rare_metal}), Palette.HULL_LIGHT)
		"slag_landed":
			_land_slag(at, event.size)
		"slag_cooled":
			var key := "screen.map.cooler" if event.heat > 0 else "screen.map.cold"
			if event.rare_metal_lost > 0:
				key += "_with_loss"
			_say(at, tr(key).format({"count": event.rare_metal_lost}), Palette.HULL_LIGHT)
		"shield_placed":
			_flash(at, 16.0, Palette.SHIELD, tr("screen.map.shield_placed"))
		"shield_ready":
			_flash(at, 16.0, Palette.SHIELD, tr("screen.map.shield_ready"))
		"pad_saved", "crew_saved", "truck_saved":
			# One piece can spare the pad, trucks and every crew. The rings show which, so one word will do.
			var piece := Vector2i(event.step, event.zone)
			if piece != _last_saved:
				_last_saved = piece
				_say(at, tr("screen.map.saved"), Palette.SHIELD)
			_flash(at, 6.0, Palette.SHIELD)
		"shield_held":
			var shield: ShieldShape = _shields.get(event.shield)
			if _slag != null and shield != null:
				_slag.stop(at, event.size, shield.position, shield.radius)
			else:
				_burst(at, event.size, Palette.SHIELD)
			_say_once(at, tr("screen.map.stopped"), Palette.SHIELD)
		"metal_uncovered":
			_uncovered.append(event.pile)
		"scrap_left":
			_say(at, tr("screen.map.scrap").format({"count": event.metal}), Palette.HULL_LIGHT)
		"shield_failed":
			_say(at, tr("screen.map.shield_broke"), Palette.DANGER)
			_flash(at, 16.0, Palette.DANGER)
		"shield_took_blast":
			# The slag has landed beside the shield, so this is no burst and does not say "Stopped".
			# Its words go above the shield's own, clear of "Saved" on a pad in its middle.
			var above: float = _shields[event.shield].label.home.y + 50.0 if event.shield in _shields else 50.0
			if event.health > 0:
				_say(at, tr("screen.map.shield_paid").format({"damage": event.damage}), Palette.SHIELD, above)
			else:
				_say(at, tr("screen.map.shield_broke"), Palette.DANGER, above)
				_flash(at, 16.0, Palette.DANGER)


## The crane swings once for all that a crew has gathered, when it stops or gets a new order.
func _count_metal(event: Dictionary) -> void:
	match event.type:
		"metal_gathered":
			# While metal is carried, the crane has work once a load is home.
			if not _carrying:
				_gatherers[event.crew] = true
		"load_delivered":
			if _pad_top is OutpostModel:
				(_pad_top as OutpostModel).swing_crane()
		"crew_ordered", "crew_finished":
			if _gatherers.erase(event.crew) and _pad_top is OutpostModel:
				(_pad_top as OutpostModel).swing_crane()


func _show_pad(pad: Dictionary) -> void:
	if _pad == null:
		_pad = Node3D.new()
		_pad.position = Ground.to_world(pad.x, pad.y)
		var radius: float = pad.radius / Ground.UNITS_PER_METRE
		_pad_radius = radius
		if Ground.land != null:
			# The landing site is not quite level. The pad stands on its highest part, and on a
			# base that fills the gap where the ground falls away.
			_pad.position.y = Ground.land.highest_around(_pad.position, radius)
			var base := _new_slab(radius, 3.0)
			base.position.y = -1.51
			_pad.add_child(base)
		_pad_top = _new_pad(radius)
		_pad.add_child(_pad_top)
		_pad_label = MapLabel.new("", 0.8)
		# Below the middle, clear of a shield on the pad and of the crews in it.
		_pad_label.home.y = -40.0
		_pad.add_child(_pad_label)
		add_child(_pad)
	_pad_label.text = tr("screen.map.pad").format({"health": pad.health})
	if _pad_top is OutpostModel:
		(_pad_top as OutpostModel).show_health(pad.health, pad.max_health)


## Everything but slag that throws a shadow, by a name of its own. The name also says which
## model is drawn, so that a new model counts as a new thing.
func _standing_things() -> Dictionary[String, Node3D]:
	var things: Dictionary[String, Node3D] = {}
	if _pad != null:
		things["pad"] = _pad_top
	for id in _shields:
		things[("shield %d %s" % [id, _shields[id].look()]).strip_edges()] = _shields[id].stand
	for id in _crews:
		things[("crew %d %s" % [id, _crews[id].look()]).strip_edges()] = _crews[id].figure()
	things.merge(feature_things.call())
	return things


func _new_pad(radius: float) -> Node3D:
	if Looks.models:
		var model := OutpostModel.new()
		model.scale = Vector3(radius / OutpostModel.RADIUS, 1.0, radius / OutpostModel.RADIUS)
		return model
	var drawn := _new_slab(radius, 0.6)
	drawn.position.y = PAD_HEIGHT - 0.3
	return drawn


func _new_slab(radius: float, height: float) -> MeshInstance3D:
	var slab := CylinderMesh.new()
	slab.top_radius = radius
	slab.bottom_radius = radius
	slab.height = height
	return Shapes.shape(slab, Palette.HULL, true)


func _new_pile(pile: Dictionary) -> MeshInstance3D:
	if _slag != null:
		# Only the words. SlagEffects draws the pile.
		var words := MeshInstance3D.new()
		words.position = Ground.to_world(pile.x, pile.y)
		words.add_child(MapLabel.new("", 0.0, true))
		# In front of the pile, so that its colour and puffs stay in sight.
		words.get_child(0).position.z = SlagEffects.lump_radius(pile.size) + 3.0
		return words
	var lump := SphereMesh.new()
	lump.radial_segments = 6
	lump.rings = 2
	lump.radius = _pile_radius(pile)
	lump.height = lump.radius * 1.4
	var drawn := Shapes.shape(lump, Palette.SLAG_COLD, true)
	drawn.position = Ground.to_world(pile.x, pile.y)
	drawn.add_child(MapLabel.new("", 5.0, true))
	return drawn


## Hot slag glows and says how much rare metal is left, and other metal how much there is. Its colour drops a step each time it cools.
func _show_pile(pile: Dictionary) -> void:
	var drawn := _piles[pile.id]
	if drawn.mesh != null:
		var material: StandardMaterial3D = (drawn.mesh as PrimitiveMesh).material
		material.albedo_color = Palette.slag(pile.heat)
	var label: MapLabel = drawn.get_child(0)
	label.gives_way = true
	var is_new: bool = pile.id in _uncovered
	label.short_reach = MapLabel.RARE_REACH if pile.rare_metal > 0 or is_new else MapLabel.SHORT_REACH
	_mark_new(drawn, is_new)
	# Ordinary metal is always there, so its amount shows only while a crew waits for an order.
	label.set_meta("metal_only", pile.rare_metal == 0 and not is_new)
	# What is in a vent stands in the words of the vent.
	label.visible = not pile.get("vent", false) and (pile.rare_metal > 0 or is_new or _shows_amounts())
	label.modulate = Palette.LAMP if is_new else Palette.HULL_LIGHT
	label.text = (
			tr("screen.map.rare").format({"count": pile.rare_metal}) if pile.rare_metal > 0
			else tr("screen.map.metal.new" if is_new else "screen.map.metal").format({"count": pile.metal}))


## A ring around new metal. On a small screen there may be no room for its words.
func _mark_new(drawn: Node3D, is_new: bool) -> void:
	var ring := drawn.get_node_or_null(^"NewRing") as Node3D
	if is_new and ring == null:
		ring = LandMarking.ring(NEW_RING - 0.8, NEW_RING, Palette.LAMP)
		ring.name = "NewRing"
		if ring is LandMarking:
			# Under the badges of crews.
			(ring as LandMarking).material_override.render_priority = 0
		drawn.add_child(ring)
	elif not is_new and ring != null:
		drawn.remove_child(ring)
		ring.queue_free()


## New metal is no news once a crew works there, or when the calm is over.
func _forget_uncovered(snapshot: Dictionary) -> void:
	if _uncovered.is_empty():
		return
	if snapshot.phase not in ["salvage", "calm"]:
		_uncovered.clear()
	for pile: Dictionary in snapshot.piles:
		if snapshot.crews.any(func(crew: Dictionary) -> bool: return (
				crew.task == "gather" and Vector2(crew.x - pile.x, crew.y - pile.y).length() <= Orders.SAME_PLACE)):
			_uncovered.erase(pile.id)


## Not while slag is on its way, when the map has more urgent things to say.
func _shows_amounts() -> bool:
	return _crew_chosen and _zones.is_empty()


## The labels of piles that hold only ordinary metal.
func _amounts() -> Array:
	return _piles.values().map(func(pile: Node) -> Node: return pile.get_child(0)).filter(
			func(label: Node) -> bool: return label.get_meta("metal_only", true))


## Whether large text on a small phone leaves room for only one line of words about a zone.
func _is_tight() -> bool:
	var screen := get_viewport().get_visible_rect().size
	return TextSize.factor >= OrderBar.LARGE_TEXT and minf(screen.x, screen.y) < OrderBar.SMALL_SCREEN


## The largest size that is likely among these, or 0 if any may be larger than it seems.
func _largest(zones: Array, snapshot: Dictionary) -> int:
	if FallForecast.hides_a_huge_one(snapshot) or zones.any(FallForecast.is_unknown):
		return 0
	return zones.reduce(func(most: int, zone: Dictionary) -> int: return maxi(most, zone.likely_size), 0)


## Rough areas narrow down, which one that is there follows.
func _still_shows(drawn: Node3D, zone: Dictionary) -> bool:
	if zone.get("rough", false):
		return drawn is RoughArea and (drawn as RoughArea).fits(zone.get("parts", [zone]))
	return drawn.get_meta(&"place") == _place_of(zone)


func _place_of(zone: Dictionary) -> Array:
	return [zone.x, zone.y, zone.radius, zone.blast_radius, zone.get("drifts_to"), zone.get("rough", false)]


func _new_zone(zone: Dictionary) -> Node3D:
	if zone.get("rough", false):
		return _new_area(zone)
	var from := Ground.to_world(zone.x, zone.y)
	var to := from
	if zone.has("drifts_to"):
		to = Ground.to_world(zone.drifts_to.x, zone.drifts_to.y)
	# Without doubt about the place, only the ring of the blast is left.
	var drawn := Node3D.new() if zone.radius == 0 \
			else ZoneRing.new(from, to, zone.radius / Ground.UNITS_PER_METRE, 0.12 * zone.likely_size, false)
	drawn.set_meta(&"place", _place_of(zone))
	# A strip is longer than its words, which stay in its middle.
	drawn.set_meta(&"radius", 0.0 if zone.has("drifts_to") else zone.radius / Ground.UNITS_PER_METRE)
	drawn.position = ZoneRing.middle(from, to) + Vector3.UP * ZONE_HEIGHT
	var words := MapLabel.new("", 1.0)
	# A crew that walks past must not hide the size.
	words.put_on_top()
	drawn.add_child(words)
	# How far from the ring's centre a crew is usually hurt.
	var reach: float = (zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE
	drawn.add_child(ZoneRing.new(from, to, reach, 1.2 / reach, true))
	if zone.has("lands_at_step"):
		for ring: Node in [drawn, drawn.get_child(1)]:
			if ring is ZoneRing:
				(ring as ZoneRing).put_on_top()
	return drawn


## Nobody can keep away from where it may hurt yet, so it has no line for that.
func _new_area(zone: Dictionary) -> Node3D:
	var drawn := RoughArea.new(zone.get("parts", [zone]), _areas_shown)
	drawn.set_meta(&"place", [true])
	drawn.position += Vector3.UP * ZONE_HEIGHT
	var words := MapLabel.new("", 1.0)
	words.put_on_top()
	# The dots tell of it too, so its words may go where there is no room.
	words.may_go = true
	drawn.add_child(words)
	return drawn


func _follow_area(zone: Dictionary, steps_per_second: int) -> void:
	var drawn: RoughArea = _zones[zone.zone]
	var heart := drawn.follow(zone.get("parts", [zone]), _step, steps_per_second)
	# Words stay in the middle of a strip or of several areas.
	drawn.set_meta(&"radius", 0.0 if zone.has("parts") or zone.has("drifts_to") else zone.radius / Ground.UNITS_PER_METRE)
	(drawn.get_child(0) as Node3D).position = Ground.to_world(roundi(heart.x), roundi(heart.y)) - drawn.position + Vector3.UP * ZONE_HEIGHT
	_areas_shown.merge(drawn.shown(), true)


## Where its words are, which for a rough area need not be the middle of what it is drawn on.
func _middle_of(zone: Node3D) -> Vector3:
	return (zone.get_child(0) as Node3D).global_position if zone is RoughArea else zone.global_position


func _land_slag(at: Vector3, size: int) -> void:
	_add_crater(at, size)
	if _slag != null:
		_slag.land(at, size, _blast_per_size * size)
	else:
		_burst(at, size, Palette.SLAG_CORE, tr("screen.map.impact"))


## Draws the craters of a run that goes on, without the landings.
func show_craters(craters: Array[Dictionary]) -> void:
	for crater in craters:
		_add_crater(Ground.to_world(crater.x, crater.y), crater.size)


func _add_crater(at: Vector3, size: int) -> void:
	if _light != null:
		_light.add_crater(at, size)
	elif _slag != null:
		_slag.add_crater(at, size)
	elif Ground.land != null:
		var mark := LandMarking.new(0.0, 2.0 * size, Palette.ASH_DARK, LandMarking.DISC_LIFT)
		mark.position = at
		_craters.add_child(mark)
	else:
		var crater := CylinderMesh.new()
		crater.top_radius = 2.0 * size
		crater.bottom_radius = crater.top_radius
		crater.height = 0.02
		var scorch := Shapes.shape(crater, Palette.ASH_DARK)
		scorch.position = at + Vector3.UP * CRATER_HEIGHT
		_craters.add_child(scorch)


## A bright ball. Shows `instead`, if there is any, when there have been too many flashes.
func _burst(at: Vector3, size: int, colour: Color, instead := "") -> void:
	if Motion.reduced:
		_flash(at, 4.0 * size, colour, instead)
		return
	if not _may_flash(at, colour, instead):
		return
	var ball := SphereMesh.new()
	ball.radius = 2.0 * size
	ball.height = ball.radius * 2.0
	ball.radial_segments = 16
	ball.rings = 8
	var burst := Shapes.shape(ball, Palette.shown(colour))
	burst.position = at
	_flashes.add_child(burst)
	var tween := burst.create_tween()
	tween.tween_property(burst, "scale", Vector3.ONE * 1.6, 0.15).from(Vector3.ONE * 0.3)
	tween.tween_property(burst, "scale", Vector3.ONE * 0.01, 0.6).set_ease(Tween.EASE_IN)
	tween.tween_callback(burst.queue_free)


## Says it only if the same words are not already showing close by. Many copies that rise
## across each other flicker enough to break the flash limit, and nobody could read them.
func _say_once(at: Vector3, text: String, colour: Color) -> void:
	for words: Variant in _rising:
		if is_instance_valid(words) and not words.is_queued_for_deletion() and words.text == text \
				and words.get_meta("at").distance_to(at) < SAME_WORDS_APART:
			return
	_say(at, text, colour)


## Words that rise from a place and disappear.
func _say(at: Vector3, text: String, colour: Color, above := 0.0) -> void:
	var words := MapLabel.new(text, 0.0)
	words.home.y = above
	words.modulate = Palette.shown(colour)
	words.position = at + Vector3.UP * 6.0
	_rising = _rising.filter(func(other: Variant) -> bool: return is_instance_valid(other) and not other.is_queued_for_deletion())
	add_child(words)
	var camera := get_viewport().get_camera_3d()
	if camera != null:
		# Metal and the crew that gathers it are in one place, so words start above both.
		words.stack_on(_rising + _standing_numbers() + _piles.values().map(
				func(pile: Node) -> Node: return pile.get_child(0)).filter(
				func(label: Node) -> bool: return label.is_visible_in_tree()), camera)
	words.set_meta("at", at)
	_rising.append(words)
	var tween := words.create_tween()
	if Motion.reduced:
		tween.tween_interval(1.2)
	else:
		tween.tween_property(words, "position:y", at.y + 14.0, 1.2)
	tween.tween_callback(words.queue_free)


## Metal comes many times a second at 4x. What comes while the last words are still there is
## added to them.
func _say_gain(at: Vector3, metal: int, rare: int) -> void:
	if metal + rare == 0:
		return
	var kind := "rare" if rare > 0 else "metal"
	for words: Variant in _rising:
		if is_instance_valid(words) and not words.is_queued_for_deletion() and words.get_meta("gain", "") == kind \
				and words.get_meta("at") == at:
			var sum: Vector2i = words.get_meta("sum") + Vector2i(metal, rare)
			words.set_meta("sum", sum)
			words.text = _gain_text(sum)
			return
	_say(at, _gain_text(Vector2i(metal, rare)), Palette.SLAG_CORE if rare > 0 else Palette.HULL_LIGHT)
	var added: MapLabel = _rising[-1]
	added.set_meta("gain", kind)
	added.set_meta("sum", Vector2i(metal, rare))


## `sum` is metal and rare metal. A crew can gather both at once.
func _gain_text(sum: Vector2i) -> String:
	if sum.y == 0:
		return "+%d" % sum.x
	if sum.x == 0:
		return tr("screen.map.rare_gained").format({"count": sum.y})
	return tr("screen.map.both_gained").format({"metal": sum.x, "rare": sum.y})


## A ring that spreads out and disappears. Shows `instead`, if there is any, when there have
## been too many flashes.
func _flash(at: Vector3, radius: float, colour: Color, instead := "") -> void:
	if not _may_flash(at, colour, instead):
		return
	var ring := LandMarking.ring(0.85, 1.0, Palette.shown(colour))
	ring.position = at + Vector3.UP * FLASH_HEIGHT
	_flashes.add_child(ring)
	var tween := ring.create_tween()
	ring.scale = Vector3(radius, 1.0, radius)
	if not Motion.reduced:
		tween.tween_property(ring, "scale", ring.scale, 0.5).from(Vector3(0.5, 1.0, 0.5))
	tween.parallel().tween_property(ring, "transparency", 1.0, 0.5)
	tween.tween_callback(ring.queue_free)


func _may_flash(at: Vector3, colour: Color, instead: String) -> bool:
	if FlashLimit.allow():
		return true
	if not instead.is_empty():
		_say_once(at, instead, colour)
	return false


## A ring that keeps the same brightness for as long as repairs go on, so it never flashes.
func _glow(place: Vector2i) -> void:
	var ring: MeshInstance3D = _glows.get(place)
	if ring == null:
		ring = LandMarking.ring(4.25, 5.0, Palette.LAMP)
		ring.position = Ground.to_world(place.x, place.y) + Vector3.UP * FLASH_HEIGHT
		ring.transparency = 1.0
		_glows[place] = ring
		add_child(ring)
	if ring.has_meta("tween"):
		(ring.get_meta("tween") as Tween).kill()
	var tween := ring.create_tween()
	ring.set_meta("tween", tween)
	tween.tween_property(ring, "transparency", 0.0, 0.5)
	tween.tween_interval(GLOW_SECONDS)
	tween.tween_property(ring, "transparency", 1.0, 0.5)
	tween.tween_callback(func() -> void:
		_glows.erase(place)
		ring.queue_free())


func _look() -> Array[bool]:
	return [Palette.colour_blind_friendly, Motion.reduced]


## Makes a shape for each new thing, and removes those of things that are gone.
func _match(drawn: Dictionary, things: Array, key: String, make: Callable) -> void:
	var seen := {}
	for thing: Dictionary in things:
		seen[thing[key]] = true
		if thing[key] not in drawn:
			drawn[thing[key]] = make.call(thing)
			add_child(drawn[thing[key]])
	for id: int in drawn.keys():
		if id not in seen:
			drawn[id].queue_free()
			drawn.erase(id)
