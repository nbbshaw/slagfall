class_name WeatherFeature
extends RegionFeature
## Weather: says what is coming, draws it, and shows how long each crew can stay out in it.
## The rules are in crates/sim/src/weather. The only kind so far is acid fog.

## Warnings that come this close together, in seconds of the game, share one message.
const TOGETHER := 2

var _panel := WeatherPanel.new()
## Null until this run has fog to draw.
var _fog: AcidFog
## Whether the fog was made for reduced motion, which it only looks at once.
var _made_reduced := false
var _was_here := false
## Whether this run has told of weather. From then on this is on, to clear up after it.
var _seen := false
var _outside: Dictionary[int, CrewInFog] = {}
var _names: Dictionary[int, String] = {}
var _steps_per_second := 1
var _part_step := 0.0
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
	return _seen or snapshot.has("weather")


func clear() -> void:
	_panel.hide()
	_drop_fog()
	for crew: CrewInFog in _outside.values():
		crew.queue_free()
	_outside.clear()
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
	_panel.show_weather(weather)
	_show_fog(snapshot, weather)
	_show_crews(snapshot, weather)


func draw(part_step: float) -> void:
	# In a pause nothing moves, and moving it anyway would cost battery.
	if part_step == _part_step:
		return
	_part_step = part_step
	for crew: CrewInFog in _outside.values():
		crew.draw(part_step)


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
	if weather.is_empty():
		return ""
	if kind == "pad":
		return "\n".join([_panel.words(weather)] + _outside.values().map(func(crew: CrewInFog) -> String:
			return tr("weather.acid_fog.crew").format({"crew": _names[crew.id], "seconds": crew.rounded_seconds()})))
	if not weather.is_here:
		return ""
	return tr("weather.acid_fog.place_covered" if is_covered(sim.snapshot(), at) else "weather.acid_fog.place")


## The shortest time first, because that crew matters most.
func labels() -> Array[MapLabel]:
	var crews := _outside.values()
	crews.sort_custom(func(a: CrewInFog, b: CrewInFog) -> bool:
		return a.seconds < b.seconds if a.seconds != b.seconds else a.id < b.id)
	var found: Array[MapLabel] = []
	for crew: CrewInFog in crews:
		found.append(crew.label)
	return found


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


func _show_fog(snapshot: Dictionary, weather: Dictionary) -> void:
	if weather.is_empty():
		if _fog != null and _was_here:
			_fog.leave()
		_was_here = false
		return
	var is_new := _fog == null or _made_reduced != Motion.reduced
	if is_new:
		_drop_fog()
		_fog = _new_fog(snapshot)
		add_child(_fog)
	_fog.set_clear(_clear_circles(snapshot))
	if weather.is_here and (is_new or not _was_here):
		_fog.arrive()
	elif not weather.is_here and (is_new or not _fog.visible):
		_fog.forecast()
	_was_here = weather.is_here


func _new_fog(snapshot: Dictionary) -> AcidFog:
	_made_reduced = Motion.reduced
	var size: Vector2 = Vector2.ONE * snapshot.map_size / Ground.UNITS_PER_METRE
	return AcidFog.new(size, Ground.land.height_at if Ground.land != null else Callable())


func _drop_fog() -> void:
	if _fog != null:
		_fog.queue_free()
		_fog = null
	_was_here = false


## The shelter comes first, because only the first few circles are drawn.
func _clear_circles(snapshot: Dictionary) -> Array[Vector3]:
	var circles: Array[Vector3] = [_circle(snapshot.pad)]
	for shield: Dictionary in snapshot.shields:
		if _works(shield, snapshot):
			circles.append(_circle(shield))
	return circles


func _circle(thing: Dictionary) -> Vector3:
	return Vector3(thing.x, thing.y, thing.radius) / Ground.UNITS_PER_METRE


func _show_crews(snapshot: Dictionary, weather: Dictionary) -> void:
	var out: Array[int] = []
	for crew: Dictionary in snapshot.crews if weather.get("is_here", false) else []:
		if (crew.health == 0 or CrewShape.is_sheltered(crew) or is_covered(snapshot, Vector2i(crew.x, crew.y))):
			continue
		out.append(crew.id)
		if crew.id not in _outside:
			_outside[crew.id] = CrewInFog.new(crew)
			add_child(_outside[crew.id])
		_outside[crew.id].update(crew, snapshot.step, ceili(float(crew.health) / weather.crew_damage_per_second))
		_outside[crew.id].draw(_part_step)
	for id: int in _outside.keys():
		if id not in out:
			_outside[id].queue_free()
			_outside.erase(id)


func _name_of(crew: int) -> String:
	return _names.get(crew, tr("screen.crew.unknown"))


func _with_names(key: String, names: Array[String]) -> String:
	return tr_n(key, key + ".many", names.size()).format({"crews": tr("screen.list.names").join(names)})
