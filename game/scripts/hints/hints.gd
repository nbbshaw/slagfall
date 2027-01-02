class_name Hints
extends Node
## Helps new players through their first falls. The map shows what to tap, and words come only
## for a player who is stuck. A hint stops for good once the player has done what it is about.
##
## Does nothing at all while `enabled` is false. Holds no game rules and gives no orders.

## Whether the game has hints at all. The player's own choice is SHOW.
static var enabled := true

const SECTION := "hints"
## Whether the player wants hints.
const SHOW := "show"
## A calm with nothing left to do lasts this many seconds before the fastest speed glows.
const IDLE_TIME := 15.0
## And it glows for this long, once.
const SPEED_GLOW_TIME := 10.0
const FASTEST := 4
## Words that only warn stop for good once they were in sight this long, while the game went on.
const READ_TIME := 15.0
## The words for Lessons.TO_REPEAT come in so many calms of a run at most.
const MOST_CALMS := 3
## How far something must be from a button to be tapped, in layout units.
const CLEAR := 24.0
## The player may move the map while the run stands still, so look again this often, in seconds.
const LOOK_EVERY := 0.5

var _sim: SimLink
var _orders: Orders
var _hud: Hud
var _snapshot := {}
## What the map or the words point out now, from HintRules.
var _hint := {}
## Seconds that the player has had to find this out alone.
var _waited := 0.0
## Seconds that the words of a warning were in sight, and which one it was.
var _read := 0.0
var _reading := ""
## For each lesson of Lessons.TO_REPEAT, the falls of this run in whose calm its words showed, and the
## last one in which they were read.
var _shown_in: Dictionary[String, Array] = {}
var _read_in: Dictionary[String, int] = {}
## How many sentences of the hint fit on the screen, and what that was worked out for.
var _fitting := 1
var _screen: Array = []
var _idle := 0.0
var _last_step := 0
var _changed := false
var _since_look := 0.0
## A new run has begun, and nobody is chosen yet.
var _opening := false
var _mark := HintMark.new()
var _glows: Dictionary[String, HintGlow] = {}


static func wanted() -> bool:
	return enabled and Settings.read(SECTION, SHOW, true)


func _ready() -> void:
	add_child(_mark)
	set_process(false)


## Starts listening to the runs on a region screen.
func watch(sim: SimLink, orders: Orders, hud: Hud) -> void:
	if not enabled:
		return
	_sim = sim
	_orders = orders
	_hud = hud
	sim.started.connect(_on_started)
	sim.advanced.connect(_on_advanced)
	sim.event_received.connect(_on_event)
	sim.pace_changed.connect(_on_pace_changed)
	orders.choice_changed.connect(func() -> void: _changed = true)
	set_process(true)


func _on_started(_run_seed: int) -> void:
	_hint = {}
	_shown_in.clear()
	_read_in.clear()
	_waited = 0.0
	_idle = 0.0
	_last_step = _sim.step()
	_opening = not _sim.was_continued


func _on_advanced(step: int) -> void:
	var seconds := float(step - _last_step) / _sim.steps_per_second()
	_last_step = step
	_waited += seconds
	_idle += seconds
	_changed = true
	if _opening:
		_opening = false
		_choose_first_crew()


## One tap on the metal is then enough for a first order.
func _choose_first_crew() -> void:
	if wanted() and not Lessons.knows(Lessons.GATHER) and _orders.choice == Orders.Choice.NOTHING:
		_orders.toggle_crew(_sim.snapshot().crews[0].id)
		# What to tap is about to be said, and small screens have no room for both.
		_hud.notice.hide()


func _process(delta: float) -> void:
	if not _hud.visible:
		return
	# The clock of a new run stands still until the first order, and that is when a new player
	# may be stuck. In any other pause the player is thinking, and words wait.
	if _sim.waits_for_order:
		_waited += delta
	_since_look += delta
	if _changed or _since_look >= LOOK_EVERY:
		_changed = false
		_since_look = 0.0
		_look()
	_show_words()
	_count_reading(delta)


## Works out what to point out from what has changed. While the player chooses a place, a panel
## says how, so words about something else would only be in the way. Guard rigs have no panel.
func _look() -> void:
	_snapshot = _sim.snapshot() if wanted() else {}
	var hint := {}
	var leads_rigs := _orders.placing is RigsFeature
	if _orders.choice != Orders.Choice.PLACE or leads_rigs:
		hint = HintRules.lesson(_snapshot, _orders.chosen_crew(), _is_in_sight, _sim.steps_per_second(), _over_for_now())
	if leads_rigs and hint.get("lesson") != Lessons.SEND_RIGS:
		hint = {}
	if hint.get("lesson") != _hint.get("lesson"):
		_waited = 0.0
	if hint.get("words") == HintRules.CHARGE_WORDS and not _get_charge().is_visible_in_tree():
		hint.words += ".open"
	if hint.get("lesson") == Lessons.SEND_RIGS and (leads_rigs or _hud.orders.rigs.is_open):
		hint.words += ".tap" if leads_rigs else ".choose"
	if hint.get("lesson") == Lessons.LEVEL and not _hud.orders.menu.visible:
		hint.words += ".open"
	_hint = hint
	_mark.point_at(hint.get("mark", {}))
	_light_buttons()


## Whether something is on the screen, with no button or panel over it.
func _is_in_sight(thing: Dictionary) -> bool:
	var camera := get_viewport().get_camera_3d()
	var place := Ground.to_world(thing.x, thing.y)
	if camera == null or camera.is_position_behind(place):
		return false
	var at := camera.unproject_position(place)
	if not get_viewport().get_visible_rect().grow(-CLEAR).has_point(at):
		return false
	for part: Control in [_hud.status, _hud.report, _hud.targets] + _hud.find_children("*", "Button", true, false):
		if part.is_visible_in_tree() and part.get_global_rect().grow(CLEAR).has_point(at):
			return false
	return true


func _show_words() -> void:
	if _hint.is_empty() or not wanted() or _waited < HintRules.PATIENCE[_hint.lesson] or _hud.setup.visible:
		_hud.hint.clear()
	else:
		_say([_hint.words] + _hint.get("why", []))


## What to do always comes first. The reasons after it are left out from the end on a screen
## that has no room for them, until something there changes.
func _say(keys: Array) -> void:
	var sentences := keys.map(func(key: String) -> String: return tr(key).format(_hint.blanks))
	var now := [sentences, get_viewport().get_visible_rect().size, TextSize.factor, _hud.notice.visible, _hud.report.visible]
	if now != _screen:
		_screen = now
		_fitting = sentences.size()
	_hud.hint.show_hint(" ".join(sentences.slice(0, _fitting)))
	while _fitting > 1 and not _hud.hint.visible:
		_fitting -= 1
		_hud.hint.show_hint(" ".join(sentences.slice(0, _fitting)))


## Nothing that the player does shows that a warning was understood, so reading it is enough.
## Without room for the words they are not in sight.
func _count_reading(delta: float) -> void:
	var lesson: String = _hint.get("lesson", "")
	if lesson not in Lessons.TO_READ + Lessons.TO_REPEAT or not _hud.hint.is_visible_in_tree() or _sim.paused:
		return
	if lesson in Lessons.TO_REPEAT and _snapshot.fall not in _shown_in.get_or_add(lesson, []):
		_shown_in[lesson].append(_snapshot.fall)
		_read = 0.0
	if lesson != _reading:
		_reading = lesson
		_read = 0.0
	_read += delta
	if _read >= READ_TIME:
		if lesson in Lessons.TO_REPEAT:
			_read_in[lesson] = _snapshot.fall
		else:
			Lessons.learn(lesson)
		_changed = true


func _over_for_now() -> Array[String]:
	return Lessons.TO_REPEAT.filter(func(lesson: String) -> bool:
		var falls: Array = _shown_in.get(lesson, [])
		return (_read_in.get(lesson) == _snapshot.get("fall")
				or falls.size() >= MOST_CALMS and _snapshot.fall not in falls))


## Buttons that a player can now pay for glow without words, because they show their price.
## Both may glow at once: choosing between them is the lesson.
func _light_buttons() -> void:
	var buy := not _snapshot.is_empty() and not Lessons.knows(Lessons.NEW_SHIELD) and HintRules.can_buy_shield(_snapshot)
	_light(Lessons.NEW_SHIELD, _offer("BuildShield") if buy else null)

	var crew := 0
	if not _snapshot.is_empty() and not Lessons.knows(Lessons.TREAT):
		crew = HintRules.treatable_crew(_snapshot)
	var treat: Button = null
	if crew != 0:
		# Treat is out of sight until a crew that needs it is chosen.
		treat = _hud.orders.get_node("%Treat")
		if treat.disabled or not treat.is_visible_in_tree():
			treat = _hud.orders.unfold if _orders.chosen_crew() == crew else _hud.orders.crews.get_node("Crew%d" % crew)
	_light(Lessons.TREAT, treat)
	var repair: bool = _hint.get("words", "") == HintRules.REPAIR_WORDS
	_light(Lessons.REPAIR, _hud.orders.get_node("%RepairShield") if repair else null)
	var beacon: Button = null
	if _hint.get("lesson") == Lessons.BEACON:
		beacon = _offer("Beacon")
	_light(Lessons.BEACON, beacon)
	var gun: Button = null
	if _hint.get("lesson") == Lessons.BUILD_GUN and HintRules.affordable_gun(_snapshot) != "":
		gun = _offer("Kind_" + HintRules.affordable_gun(_snapshot))
	_light(Lessons.BUILD_GUN, gun)
	_light(Lessons.DRILL, _offer("Kind_" + HintRules.drill_kind(_snapshot)) if _hint.get("lesson") == Lessons.DRILL else null)
	_light(Lessons.BELTS, _offer("Belt") if _hint.get("lesson") == Lessons.BELTS else null)
	_light(Lessons.CHARGE, _way_to_charge() if _hint.get("lesson") == Lessons.CHARGE else null)
	_light(Lessons.SEND_RIGS, _way_to_rigs() if _hint.get("lesson") == Lessons.SEND_RIGS else null)
	_light(Lessons.LEVEL, _offer("LevelUp") if _hint.get("lesson") == Lessons.LEVEL else null)
	var let_go: bool = _hint.get("words", "") == HintRules.LET_GO_WORDS
	_light(Lessons.MOVE_SHIELD, _hud.orders.crews.get_node("Crew%d" % _orders.chosen_crew()) if let_go else null)
	_light(Lessons.SPEED, _hud.pace.get_node("%Speed4") if _speed_would_help() else null)


## The button for something to put on the map, or the one to press first while that is out of sight.
func _offer(button_name: String) -> Button:
	var button: Button = _hud.orders.menu.find_child(button_name, true, false)
	return _hud.orders.menu.way_to(button) if button != null else null


func _get_charge() -> Button:
	# Not below the orders: the bar moves it to a list of its own where there is no room.
	return _hud.find_child("GetCharge", true, false)


## With a crew chosen that can go, the button that sends it for a charge, or the one that this is behind.
func _way_to_charge() -> Button:
	if not _hint.words.begins_with(HintRules.CHARGE_WORDS) or _hint.words.ends_with(".choose"):
		return null
	return _get_charge() if _get_charge().is_visible_in_tree() else _hud.orders.unfold


## None once a rig is chosen, because then only a place is missing.
func _way_to_rigs() -> Button:
	if _orders.placing is RigsFeature:
		return null
	return _hud.orders.rigs.all if _hud.orders.rigs.is_open else _hud.orders.rigs.opener


## Glows once, in a calm with nothing left to do. An open hint, or something to pay for,
## comes first, so that a calm never brings too much that is new.
func _speed_would_help() -> bool:
	if _snapshot.is_empty() or Lessons.knows(Lessons.SPEED):
		return false
	var can_pay := Lessons.NEW_SHIELD in _glows or Lessons.TREAT in _glows
	if can_pay or not HintRules.is_idle(_snapshot) or not _hint.is_empty():
		_idle = 0.0
		return false
	if _idle >= IDLE_TIME + SPEED_GLOW_TIME:
		Lessons.learn(Lessons.SPEED)
		return false
	return _idle >= IDLE_TIME


## Moves the glow for a lesson to a button, or takes it away.
func _light(lesson: String, button: Button) -> void:
	# Without a type, because a glow goes with its button, and Godot stops at a freed one.
	var glow: Variant = _glows.get(lesson)
	if is_instance_valid(glow):
		if glow.get_parent() == button:
			return
		glow.leave()
	_glows.erase(lesson)
	if button != null:
		_glows[lesson] = HintGlow.new()
		_glows[lesson].tells_price = lesson in [Lessons.NEW_SHIELD, Lessons.TREAT, Lessons.BEACON, Lessons.BUILD_GUN,
				Lessons.DRILL, Lessons.LEVEL]
		button.add_child(_glows[lesson])


func _on_pace_changed(_paused: bool, speed: int) -> void:
	if speed == FASTEST:
		Lessons.learn(Lessons.SPEED)
	_changed = true


## Doing it once is enough, also before any hint came.
func _on_event(event: Dictionary) -> void:
	_changed = true
	match event.type:
		"crew_ordered":
			match event.task:
				"gather":
					Lessons.learn(Lessons.GATHER)
					if _is_hot(event.x, event.y):
						Lessons.learn(Lessons.HOT_SLAG)
				"shelter":
					Lessons.learn(Lessons.SHELTER)
				"repair_shield":
					Lessons.learn(Lessons.REPAIR)
				"fetch_charge":
					Lessons.learn(Lessons.CHARGE)
		"beacon_placed":
			Lessons.learn(Lessons.BEACON)
		"building_placed":
			if HintRules.is_gun_kind(_snapshot, event.kind):
				Lessons.learn(Lessons.BUILD_GUN)
			elif event.kind == HintRules.drill_kind(_snapshot):
				Lessons.learn(Lessons.DRILL)
		"level_bought":
			Lessons.learn(Lessons.LEVEL)
		"belt_laid":
			if event.goods == HintRules.MADE and event.to == null:
				Lessons.learn(Lessons.BELTS)
		"charge_taken":
			# Someone who fetches charges at the workshop needs no belt from there.
			if event.building != null:
				Lessons.learn(Lessons.BELTS)
		"fighter_ordered":
			Lessons.learn(Lessons.SEND_RIGS)
		"enemy_hurt":
			if event.crew != null:
				Lessons.learn(Lessons.MEET_MACHINES)
		"shield_placed":
			_learn_from_shield(event)
		"crew_recovered":
			if event.rare_metal_paid > 0:
				Lessons.learn(Lessons.TREAT)


## The last look came before the order. A shield that it does not know is new, and one that
## stood elsewhere was moved.
func _learn_from_shield(event: Dictionary) -> void:
	if _snapshot.is_empty():
		return
	for shield: Dictionary in _snapshot.shields:
		if shield.id == event.shield:
			if shield.x != event.x or shield.y != event.y:
				Lessons.learn(Lessons.MOVE_SHIELD)
			return
	Lessons.learn(Lessons.NEW_SHIELD)


func _is_hot(x: int, y: int) -> bool:
	return _sim.snapshot().piles.any(func(pile: Dictionary) -> bool:
		return pile.x == x and pile.y == y and pile.heat > 0 and pile.rare_metal > 0)
