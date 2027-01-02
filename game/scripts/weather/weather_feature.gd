class_name WeatherFeature
extends RegionFeature
## Weather: says what is coming, draws it, and shows how long each crew can stay out in it.
## The rules are in crates/sim/src/weather. The kinds are acid fog, the
## cold snap, the dust storm, the gale and the solar flare.

## Warnings that come this close together, in seconds of the game, share one message.
const TOGETHER := 2
## How far a frost star reaches beside its pile. The star itself is 3 metres to the tip.
const STAR_REACH := 0.7
## How far marks stay from the middle of slag, in metres, for the slag and its words.
const ROOM_FOR_SLAG := 5.0
## Times in the list are rounded to this, so that they do not change all the time.
const ROUND_TO := 5

var _panel := WeatherPanel.new()
## Null until this run has weather to draw.
var _ground: GroundWeather
## Which kind that is.
var _kind := ""
## Which way the gale blows that is drawn.
var _wind := ""
## A frost star around each pile of slag that the cold cracked, by the pile's id.
var _cracked: Dictionary[int, MeshInstance3D] = {}
## Whether it was made for reduced motion, which it only looks at once.
var _made_reduced := false
var _was_here := false
## Whether this run has told of weather. From then on this is on, to clear up after it.
var _seen := false
## How many more seconds each crew out in the fog can stay there.
var _outside: Dictionary[int, int] = {}
var _names: Dictionary[int, String] = {}
var _steps_per_second := 1
## What the last fall's fog did, by the names of the crews.
var _hurt: Array[String] = []
var _downed: Array[String] = []
## The crews in the message about danger, and in the one about crews that went down.
var _warned := Group.new()
var _lost := Group.new()


## Crews that one message names together.
class Group:
	var names: Array[String] = []
	var first_step := 0
	var seconds := 0

	func add(name: String, step: int, within: int, seconds_left := 0) -> void:
		if names.is_empty() or step - first_step > within:
			names.clear()
			first_step = step
			seconds = seconds_left
		if name not in names:
			names.append(name)
		seconds = mini(seconds, seconds_left)


func is_on(snapshot: Dictionary) -> bool:
	# A run can be opened from a save in the calm after a flare.
	return _seen or snapshot.has("weather") or snapshot.get("power", {}).get("weakened_by_flare", false)


func clear() -> void:
	_panel.hide()
	_drop_ground()
	_outside.clear()
	_show_cracked([])
	_seen = false
	_hurt.clear()
	_downed.clear()
	_warned = Group.new()
	_lost = Group.new()


func top_panel() -> Control:
	return _panel


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_seen = true
	_steps_per_second = steps_per_second
	for crew: Dictionary in snapshot.crews:
		_names[crew.id] = crew.name
	var weather: Dictionary = snapshot.get("weather", {})
	# While slag is on its way, the map has to show where. Large text leaves no room for both.
	var gives_way: bool = snapshot.phase in ["warning", "fall"] and _panel.is_small_screen() and (
			not weather.get("is_here", true) or TextSize.factor >= OrderBar.LARGE_TEXT)
	_panel.show_weather({} if gives_way else weather, snapshot.get("power", {}), snapshot.has("waves"))
	_show_ground(snapshot, weather)
	_show_crews(snapshot, weather)
	_show_cracked(snapshot.piles)


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				_hurt.clear()
				_downed.clear()
		"fog_hurt_crew":
			var who := _name_of(event.crew)
			if event.health > 0:
				if who not in _hurt:
					_hurt.append(who)
				return
			_hurt.erase(who)
			_downed.append(who)
			_lost.add(who, event.step, TOGETHER * _steps_per_second)
			notice_wanted.emit(_with_names("weather.acid_fog.down", _lost.names))
		"fog_endangers_crew":
			_warned.add(_name_of(event.crew), event.step, TOGETHER * _steps_per_second, event.seconds_left)
			notice_wanted.emit(_with_names("weather.acid_fog.danger", _warned.names).format({"seconds": _warned.seconds}))


func words_at(kind: String, at: Vector2i) -> String:
	var weather: Dictionary = sim.snapshot().get("weather", {})
	var power: Dictionary = sim.snapshot().get("power", {})
	if weather.is_empty():
		return _panel.after_flare(power) if kind == "pad" else ""
	if kind == "pad":
		return "\n".join([_panel.words(weather, sim.snapshot().has("waves"))] + _outside.keys().map(func(crew: int) -> String:
			return tr("weather.acid_fog.crew").format({"crew": _names[crew], "seconds": _rounded(_outside[crew])})))
	if not weather.is_here or weather.kind != "acid_fog":
		return ""
	return tr("weather.acid_fog.place_covered" if is_covered(sim.snapshot(), at) else "weather.acid_fog.place")


func crew_notes() -> Dictionary[int, String]:
	var notes: Dictionary[int, String] = {}
	for crew in _outside:
		notes[crew] = tr("weather.acid_fog.seconds").format({"seconds": _outside[crew]})
	return notes


func losses() -> int:
	return _downed.size() + _hurt.size()


func report(_whole_run: bool) -> String:
	var lines: Array[String] = []
	if not _downed.is_empty():
		lines.append(_with_names("weather.acid_fog.report_down", _downed))
	if not _hurt.is_empty():
		lines.append(_with_names("weather.acid_fog.report_hurt", _hurt))
	return "\n".join(lines)


## Whether a working shield keeps the weather off this place.
static func is_covered(snapshot: Dictionary, at: Vector2i) -> bool:
	return snapshot.shields.any(func(shield: Dictionary) -> bool:
		return _works(shield, snapshot) and Vector2(at.x - shield.x, at.y - shield.y).length() <= shield.radius)


static func _works(shield: Dictionary, snapshot: Dictionary) -> bool:
	return shield.health > 0 and shield.ready_at_step <= snapshot.step


func _show_ground(snapshot: Dictionary, weather: Dictionary) -> void:
	if weather.is_empty():
		if _ground != null and _was_here:
			_ground.leave()
		_was_here = false
		return
	var is_new: bool = _ground == null or _kind != weather.kind or _wind != weather.get("blows_to", _wind) or _made_reduced != Motion.reduced
	if is_new:
		_drop_ground()
		_ground = _new_ground(weather, snapshot)
		add_child(_ground)
	if _ground is AcidFog:
		_ground.set_clear(_clear_circles(snapshot))
	else:
		_ground.set_clear(_piles_to_see(snapshot))
	_ground.keep_off(_blasts(snapshot), _drifts(snapshot))
	if weather.is_here and (is_new or not _was_here):
		_ground.arrive()
	elif not weather.is_here and (is_new or not _ground.visible):
		_ground.forecast()
	_was_here = weather.is_here


func _new_ground(weather: Dictionary, snapshot: Dictionary) -> GroundWeather:
	_kind = weather.kind
	_made_reduced = Motion.reduced
	var size: Vector2 = Vector2.ONE * snapshot.map_size / Ground.UNITS_PER_METRE
	var height_at := Ground.land.height_at if Ground.land != null else Callable()
	match _kind:
		"cold_snap":
			return ColdSnap.new(size, height_at)
		"dust_storm":
			return DustStorm.new(size, height_at)
		"gale":
			_wind = weather.blows_to
			return Gale.new(size, WeatherPanel.wind(_wind), height_at)
		"solar_flare":
			return SolarFlare.new(size, height_at)
		_:
			return AcidFog.new(size, height_at)


func _drop_ground() -> void:
	if _ground != null:
		_ground.queue_free()
		_ground = null
	_was_here = false


## The dashed outlines on the map, which must not get lost among the marks.
func _blasts(snapshot: Dictionary) -> Array[Vector3]:
	var circles: Array[Vector3] = []
	for zone: Dictionary in snapshot.zones:
		circles.append(Vector3(zone.x, zone.y, zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE)
	return circles


## How far a gale may carry each of them.
func _drifts(snapshot: Dictionary) -> Array[Vector2]:
	var ways: Array[Vector2] = []
	for zone: Dictionary in snapshot.zones:
		var to: Dictionary = zone.get("drifts_to", zone)
		ways.append(Vector2(to.x - zone.x, to.y - zone.y) / Ground.UNITS_PER_METRE)
	return ways


## The shelter comes first, because only the first few circles are drawn.
func _clear_circles(snapshot: Dictionary) -> Array[Vector3]:
	var circles: Array[Vector3] = [_circle(snapshot.pad)]
	for shield: Dictionary in snapshot.shields:
		if _works(shield, snapshot):
			circles.append(_circle(shield))
	return circles


## Slag and deposits, which marks must not hide. What is hot comes first, because only the first
## few circles are drawn.
func _piles_to_see(snapshot: Dictionary) -> Array[Vector3]:
	var piles: Array = snapshot.piles.duplicate()
	piles.sort_custom(func(one: Dictionary, other: Dictionary) -> bool:
		if (one.cools_at_step == null) != (other.cools_at_step == null):
			return other.cools_at_step == null
		return one.id < other.id)
	var circles: Array[Vector3] = []
	for pile: Dictionary in piles + snapshot.get("chains", {}).get("deposits", []):
		circles.append(Vector3(pile.x / Ground.UNITS_PER_METRE, pile.y / Ground.UNITS_PER_METRE, ROOM_FOR_SLAG))
	return circles


func _circle(thing: Dictionary) -> Vector3:
	return Vector3(thing.x, thing.y, thing.radius) / Ground.UNITS_PER_METRE


## They outlast the cold, because the slag stays quick to gather.
func _show_cracked(piles: Array) -> void:
	var gone := _cracked.duplicate()
	for pile: Dictionary in piles:
		if not pile.get("cracked", false):
			continue
		gone.erase(pile.id)
		if pile.id not in _cracked:
			_cracked[pile.id] = _new_star(pile)
			add_child(_cracked[pile.id])
	for id: int in gone:
		_cracked[id].queue_free()
		_cracked.erase(id)


func _new_star(pile: Dictionary) -> MeshInstance3D:
	var star := MeshInstance3D.new()
	star.mesh = ColdSnap.star()
	var material := StandardMaterial3D.new()
	material.albedo_color = Palette.shown(Palette.FROST)
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	star.material_override = material
	star.position = Ground.to_world(pile.x, pile.y) + Vector3.UP * GroundWeather.HEIGHT
	star.scale = Vector3.ONE * SlagEffects.lump_radius(pile.size) * STAR_REACH
	return star


func _show_crews(snapshot: Dictionary, weather: Dictionary) -> void:
	_outside.clear()
	if not weather.get("is_here", false) or weather.kind != "acid_fog":
		return
	for crew: Dictionary in snapshot.crews:
		if (crew.health > 0 and not CrewShape.is_sheltered(crew)
				and not is_covered(snapshot, Vector2i(crew.x, crew.y))):
			_outside[crew.id] = ceili(float(crew.health) / weather.crew_damage_per_second)


## Never more than is left, apart from the last few seconds.
static func _rounded(seconds: int) -> int:
	return maxi(seconds / ROUND_TO * ROUND_TO, ROUND_TO)


func _name_of(crew: int) -> String:
	return _names.get(crew, tr("screen.crew.unknown"))


func _with_names(key: String, names: Array[String]) -> String:
	return tr_n(key, key + ".many", names.size()).format({"crews": tr("screen.list.names").join(names)})
