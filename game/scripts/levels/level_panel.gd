class_name LevelPanel
extends PlacingPanel
## What the outpost can get: its next level, with a button for each kind of crew and one for each
## way to pay, and what it can send goods away for.

signal job_pressed(job: String)
## `with_goods` is for the price that is partly in goods.
signal buy_pressed(with_goods: bool)
## The reward of an order for supplies, or `shield`.
signal order_pressed(reward: String)
## Shows the other half now, where a small screen has no room for both.
signal turned
## Why a button is greyed out, after a press on it.
signal refused(text: String)

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0
## The words and all buttons in one row, at the normal text size.
const ALL_IN_A_ROW := 1000.0

@onready var _buy: Button = %BuyLevel
@onready var _buy_with_goods: Button = %BuyLevelWithGoods
@onready var _jobs: Dictionary[String, Button] = {"gatherer": %PickGatherer, "builder": %PickBuilder}
@onready var _turn: Button = %TurnPanel
@onready var _orders: Dictionary[String, Button] = {"metal": %OrderMetal, "relief_crew": %OrderRelief, "shield": %OrderShield}

## Which half shows on a small screen.
var _shows_orders := false


func _ready() -> void:
	super()
	_buy.pressed.connect(buy_pressed.emit.bind(false))
	_buy_with_goods.pressed.connect(buy_pressed.emit.bind(true))
	_turn.pressed.connect(turn)
	visibility_changed.connect(func() -> void: _shows_orders = _shows_orders and visible)
	for job in _jobs:
		_jobs[job].icon = JobMark.picture(job)
		_jobs[job].pressed.connect(job_pressed.emit.bind(job))
	for reward in _orders:
		_orders[reward].pressed.connect(order_pressed.emit.bind(reward))
	for button: Button in [_buy, _buy_with_goods] + _orders.values():
		OrderBar.explain(button, refused)


## `picked` is the kind of crew the player chose, or empty.
func show_offers(snapshot: Dictionary, picked: String) -> void:
	var next: Variant = snapshot.get("levels", {}).get("next")
	var has_orders := snapshot.has("supply_orders")
	var is_low := get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
	var is_split := next != null and has_orders and (is_low or SafeArea.room(self).x < ALL_IN_A_ROW * TextSize.factor)
	var with_level := next != null and not (is_split and _shows_orders)
	var with_orders := has_orders and not (is_split and with_level)
	for button: Button in _jobs.values() + [_buy]:
		button.visible = with_level
	_buy_with_goods.visible = with_level and next.has("with_goods")
	for button: Button in _orders.values():
		button.visible = with_orders
	_turn.visible = is_split
	_turn.text = "supply.offer" if with_level else "supply.back"
	# Also what is out of sight, because a key may ask for it.
	var level_words := _show_level(snapshot, next, picked) if next != null else ""
	if has_orders:
		_show_orders(snapshot)
	var words: Array[String] = []
	if with_level:
		words.append(level_words)
	var when_to_shield := SupplyWords.when_to_shield(snapshot) if with_orders else ""
	var warning := _warning(snapshot, next) if with_orders or not picked.is_empty() else ""
	# A low screen has no height for all three, and the buttons say what an order brings too.
	var is_full := is_low and not when_to_shield.is_empty() and not warning.is_empty()
	if has_orders and (picked.is_empty() or not with_level) and not is_full:
		words.append(SupplyWords.about(snapshot, with_level))
	words.append_array([when_to_shield, warning])
	# Large words would leave no button in view, and nobody would know that there are any.
	move_child(_words_panel, -1 if is_split and TextSize.factor >= OrderBar.LARGE_TEXT else 0)
	# In one half, the buttons fill a row of their own.
	_say(" ".join(words.filter(func(part: String) -> bool: return not part.is_empty())),
			INF if is_split else WIDE if is_low else WIDTH)
	_appear()


func turn() -> void:
	_shows_orders = not _shows_orders
	turned.emit()
	# The button for this can be far down, and the other half starts at the top.
	_scroll_into_view()


func buy_button(with_goods := false) -> Button:
	return _buy_with_goods if with_goods else _buy


func order_button(reward: String) -> Button:
	return _orders[reward]


## Returns what it brings.
func _show_level(snapshot: Dictionary, next: Dictionary, picked: String) -> String:
	var words := LevelWords.about(snapshot)
	for one: Dictionary in snapshot.levels.specialists:
		_jobs[one.specialist].set_pressed_no_signal(one.specialist == picked)
		if one.specialist == picked:
			words = LevelWords.of_job(one)
	_buy.text = LevelWords.price(next)
	_let_buy(_buy, RegionFeature.why_not_paid(snapshot, next.metal_cost, next.rare_metal_cost), picked)
	if next.has("with_goods"):
		var price: Dictionary = next.with_goods
		_buy_with_goods.text = LevelWords.price_with_goods(next, snapshot)
		var why := RegionFeature.why_not_paid(snapshot, price.metal_cost, next.rare_metal_cost)
		if SupplyWords.held(price.goods, snapshot) < price.goods_cost:
			why = SupplyWords.too_little(price.goods, price.goods_cost, snapshot)
		_let_buy(_buy_with_goods, why, picked)
	return words


func _let_buy(button: Button, why_not: String, picked: String) -> void:
	RegionFeature.grey_out(button, why_not if not why_not.is_empty() else tr("levels.pick_first") if picked.is_empty() else "")


func _show_orders(snapshot: Dictionary) -> void:
	var order: Dictionary = snapshot.supply_orders
	var price := SupplyWords.price(order.goods, order.count, snapshot)
	_orders.metal.text = tr("supply.metal").format({"metal": order.metal, "price": price})
	_orders.relief_crew.text = tr("supply.relief").format({"price": price})
	_orders.shield.text = tr("supply.shield").format(
			{"rare": order.shield.rare_metal_saved, "metal": order.shield.metal_cost, "price": price})
	for reward in _orders:
		RegionFeature.grey_out(_orders[reward],
				SupplyWords.why_no_shield(snapshot) if reward == "shield" else SupplyWords.why_not(snapshot))


## What goes short once the goods are gone, if anything here can take them now.
func _warning(snapshot: Dictionary, next: Variant) -> String:
	if snapshot.has("supply_orders") and snapshot.supply_orders.refused == null:
		return SupplyWords.warning(snapshot.supply_orders.goods, snapshot.supply_orders.count, snapshot)
	if next != null and next.has("with_goods"):
		return SupplyWords.warning(next.with_goods.goods, next.with_goods.goods_cost, snapshot)
	return ""
