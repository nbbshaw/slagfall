class_name Hud
extends CanvasLayer
## Lays out the region screen's panels and decides which of them share the screen.
## Each panel has its own scene and script, and says when something on it is pressed.

signal cancel_pressed
signal pause_pressed
signal speed_pressed(speed: int)
## Setting up a run has taken the place of the order buttons.
signal setup_opened

## The panels at the top always keep room for a finger.
const LEAST_TOP := 48.0
## A message needs at least this width beside another panel, at the normal text size.
const LEAST_NOTICE := 200.0
## Talk leaves at least this much of the map in sight above it.
const LEAST_MAP := 64.0

@onready var status: StatusPanel = %StatusPanel
@onready var notice: NoticePanel = %NoticePanel
@onready var hint: HintPanel = %HintPanel
@onready var report: ReportPanel = %ReportPanel
@onready var question: QuestionCard = %QuestionCard
@onready var orders: OrderBar = %OrderBar
@onready var pace: PaceBar = orders.pace
@onready var setup: SetupPanel = %SetupPanel
@onready var targets: TargetList = %TargetList
## Where the story reader puts what a crew says. It lies over the map, beneath the panels.
@onready var story_reply: Label = %StoryReply
## They lie there too.
@onready var pointers: ZonePointers = %ZonePointers
## Short remarks over crews, which lie there too.
@onready var bubbles: CrewBubbles = %CrewBubbles
@onready var _open_list: Button = %OpenList

var _running := false
## The last panel at the top that the player opened.
var _opened_at_top: Control

@onready var _rows: Container = $SafeArea/Rows
@onready var _top: FitScroll = %TopScroll
@onready var _top_row: Container = $SafeArea/Rows/TopScroll/Top
@onready var _order_scroll: FitScroll = %OrderScroll
@onready var _gap: Control = $SafeArea/Rows/Gap
@onready var _setup_scroll: FitScroll = %SetupScroll
@onready var _over_rows: Control = %OverRows

## Buttons about the whole run, away from the orders. They stay in view whatever is chosen, and
## never show at the same time.
var _run_orders: Array[Button] = []
## The one that shows, or any of them.
var _run_order: Button:
	get:
		for button in _run_orders:
			if button.visible:
				return button
		return null if _run_orders.is_empty() else _run_orders[0]
## Hides it without changing whether it is offered.
var _run_order_place := Control.new()


func _ready() -> void:
	pace.pause_pressed.connect(pause_pressed.emit)
	pace.speed_pressed.connect(speed_pressed.emit)
	pace.more_toggled.connect(_show_setup)
	orders.cancel_pressed.connect(cancel_pressed.emit)
	orders.crew_pressed.connect(func(_crew: int) -> void: pace.open_more(false))
	orders.menu.opened.connect(pace.open_more.bind(false))
	orders.hold_panels(%OrderPanels, [setup])
	# The message would lie over the orders that the player opened.
	orders.crew_menu.visibility_changed.connect(func() -> void:
		if orders.crew_menu.visible:
			notice.hide())
	_open_list.pressed.connect(targets.open)
	# The settings hide this while they are open, and may have changed what it offers.
	visibility_changed.connect(_offer_list)
	targets.visibility_changed.connect(_share_screen)
	targets.visibility_changed.connect(_choose_reader)
	targets.resized.connect(_share_screen)
	targets.closed.connect(_leave_list)
	pace.open_more(true)
	for part: Control in [_order_scroll, _setup_scroll, orders, notice]:
		part.minimum_size_changed.connect(_share_height)
		part.visibility_changed.connect(_share_height)
	hint.changed.connect(_share_height)
	status.minimum_size_changed.connect(_share_height)
	get_viewport().size_changed.connect(_share_height)
	for part: Control in [status, _rows]:
		part.resized.connect(_place_notice)
	report.visibility_changed.connect(_place_notice)
	for change: Signal in [question.resized, question.visibility_changed]:
		change.connect(_place_notice)
	for change: Signal in [report.visibility_changed, report.opened]:
		change.connect(func() -> void: _top.reveal(report))
	report.item_rect_changed.connect(_share_height)
	question.changed.connect(func() -> void: _top.reveal(question))
	_top.headings.assign([status.phase])
	_top.short_heading = status.short_phase
	_share_height()


## Puts a feature's panel at the top, before the report.
func add_top_panel(panel: Control) -> void:
	_top_row.add_child(panel)
	_top_row.move_child(panel, report.get_index())
	if panel is WavesPanel:
		# Danger stays in view, before what can wait.
		_top.headings.append((panel as WavesPanel).words)
	for change: Signal in [panel.resized, panel.visibility_changed]:
		change.connect(_place_notice)


## Scrolls to a panel at the top that the player opened.
func reveal_at_top(panel: Control) -> void:
	_opened_at_top = panel
	if panel.visible:
		_top.reveal(panel)


## For the keys: moves that panel by a share of what shows while it is open, or else the report.
func scroll_words(pages: float) -> void:
	if _opened_at_top != null and _opened_at_top.is_visible_in_tree():
		_top.scroll_by(pages)
	else:
		report.scroll(pages)


## Takes a button about the whole run.
func add_run_order(button: Button) -> void:
	_run_orders.append(button)
	button.custom_minimum_size.y = OrderBar.FINGER
	_run_order_place.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if _run_order_place.get_parent() == null:
		_over_rows.add_child(_run_order_place)
		for change: Signal in [_gap.item_rect_changed, orders.menu.visibility_changed, orders.crew_menu.visibility_changed]:
			change.connect(_place_run_order)
	_run_order_place.add_child(button)
	LineIcons.fit(button)
	for change: Signal in [button.visibility_changed, button.minimum_size_changed]:
		change.connect(_place_notice, CONNECT_DEFERRED)


## Does what a press on that button does.
func press_run_order() -> void:
	if _run_order != null and _run_order.is_visible_in_tree():
		_run_order.pressed.emit()
	else:
		notice.show_notice(tr("keys.no_run_order"))


## In the corner at the top right if the panels leave it free, or right below them. There it makes
## way for a list that the player opened, which needs the same room.
func _place_run_order() -> void:
	if _run_order == null:
		return
	LineIcons.fit(_run_order)
	_run_order.reset_size()
	var area := _over_rows.get_global_rect()
	var top := _gap.global_position.y - area.position.y if _is_run_order_under() else 0.0
	_run_order.position = Vector2(area.size.x - _run_order.size.x, top)
	_run_order_place.visible = not _is_run_order_under() or not orders.menu.visible and not orders.crew_menu.visible


func _is_run_order_under() -> bool:
	var used := status.get_global_rect().end.x
	for panel: Control in _top_row.get_children():
		if panel.visible:
			used = maxf(used, panel.get_global_rect().end.x)
	return used + OrderBar.GAP > _over_rows.get_global_rect().end.x - _run_order.size.x


## Clears away the last run and the choices for starting one.
func show_new_run() -> void:
	_running = true
	notice.hide()
	report.hide()
	question.start_run()
	orders.menu.start_run()
	targets.start_run()
	pace.open_more(false)
	_show_setup(false)


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	status.show_snapshot(snapshot, steps_per_second)
	_top.heading_first = snapshot.phase in ["warning", "fall"]
	_top.show_heading()
	orders.show_snapshot(snapshot)
	question.show_snapshot(snapshot)
	targets.show_snapshot(snapshot, steps_per_second)
	targets.show_phase(status.phase_text())
	_offer_list()


## Each panel, message and button that hides a part of the map. More exact than `covered_parts`,
## which takes whole rows.
func covers() -> Array[Rect2]:
	var parts: Array[Control] = [notice, hint, story_reply, targets]
	parts.append_array(orders.parts())
	if _run_order != null:
		parts.append(_run_order)
	for row: Node in [_top_row, %OrderPanels, orders.crew_menu, setup] + orders.menu.get_children():
		parts.append_array(row.get_children().filter(func(part: Node) -> bool: return part is Control))
	var found: Array[Rect2] = []
	for part in parts:
		# These only hold the buttons, with map between them.
		if part.is_visible_in_tree() and part.name not in [&"BuildMenu", &"CrewMenu"]:
			var rect := part.get_global_rect()
			for scroll: Control in [_top, _order_scroll]:
				if scroll.is_ancestor_of(part):
					# The rest is scrolled away, with map to see there.
					rect = rect.intersection(scroll.get_global_rect())
			if rect.has_area():
				found.append(rect)
	if _top.pinned_part().has_area():
		found.append(_top.pinned_part())
	return found


## The part of the screen without cameras and rounded corners.
func safe_part() -> Rect2:
	return _rows.get_global_rect()


func show_pace(running: bool, paused: bool, speed: int, waiting := false) -> void:
	notice.hold(running and paused)
	setup.show_running(running)
	pace.show_pace(running and paused, speed, waiting)


## The panels at the top get the height that the buttons leave, and scroll if they need more.
func _share_height() -> void:
	if not is_inside_tree():
		return
	var left := SafeArea.room(_rows).y - orders.get_combined_minimum_size().y
	var gaps := 2
	# The bar stays whole, and so does the clock.
	var least_gaps := 3 * _rows.get_theme_constant(&"separation")
	for scroll: FitScroll in [_order_scroll, _setup_scroll]:
		scroll.limit = floorf(clampf(left - LEAST_TOP - least_gaps, LEAST_TOP, SafeArea.room(_rows).y * scroll.share))
	for part: Control in [_order_scroll, _setup_scroll]:
		if part.visible:
			left -= part.get_combined_minimum_size().y
			gaps += 1
	# A message lies over the map. Panels that would reach under it end above it instead.
	# Talk never moves one: it shows only where there is room.
	if notice.visible and not notice.top_level and not notice.is_comms():
		left -= notice.get_combined_minimum_size().y
	left -= gaps * _rows.get_theme_constant(&"separation")
	if _run_order != null and _run_order.is_visible_in_tree() and _is_run_order_under():
		# The message often asks for a second press on it, so both show if the clock still fits.
		var without := left - _run_order.size.y - _rows.get_theme_constant(&"separation")
		if without >= LEAST_TOP or not notice.visible or notice.top_level:
			left = without
	# A long message in large text can be too high even for the clock alone. Then it reaches over
	# the orders, and not under the clock.
	notice.lower(maxf(LEAST_TOP - left, 0.0))
	left -= _place_hint(left - maxf(LEAST_TOP, notice.size.y if notice.visible and notice.top_level and not notice.is_comms() else 0.0))
	# The outpost is in the middle of a low screen, so large words stop above it. A panel that came
	# beside the clock has something new to say, and may take more.
	status.put_stores_first(orders.is_flat())
	if orders.is_flat() and not status.for_testers and _top_row.get_children().all(
			func(panel: Control) -> bool: return panel == status or not panel.visible):
		# While a place is being chosen, the map needs even the room of the stores.
		left = minf(left, _top.heading_height() if orders.makes_room else status.least_height())
	_top.limit = maxf(left, LEAST_TOP)
	# Under the other panels if it fits there. Otherwise the row scrolls to it, and it gets
	# all that shows then.
	var under := _top.limit - report.position.y
	report.room = under if under >= report.least_room() else _top.limit - _top.heading_height()


## A hint stands above the buttons, and above a message that is there too. A message that has
## `top_level` on is at the top instead. Without room for both, the hint waits. Returns the height that the hint takes.
func _place_hint(room: float) -> float:
	var gap := _rows.get_theme_constant(&"separation")
	var height := hint.get_combined_minimum_size().y + gap
	hint.visible = hint.has_hint() and height <= room
	if not hint.visible:
		return 0.0
	hint.reset_size()
	var above_message := notice.visible and not notice.top_level
	hint.offset_bottom = -(notice.get_combined_minimum_size().y + gap) if above_message else 0.0
	hint.offset_top = hint.offset_bottom - hint.get_combined_minimum_size().y
	return height


## Where talk of this size would stand in the place of messages, or nothing if it would cover a
## panel, a hint or an order there.
func place_for_comms(needed: Vector2) -> Rect2:
	var gap := _rows.get_theme_constant(&"separation")
	var place := Rect2(notice.corner() - Vector2(needed.x, 0.0), needed)
	if not notice.top_level:
		var room := _gap.get_global_rect()
		place.position = Vector2(room.get_center().x - needed.x / 2.0, room.end.y - needed.y)
		# A hint stands above it.
		var above := hint.get_combined_minimum_size().y + gap if hint.has_hint() else 0.0
		if needed.y + above + LEAST_MAP > room.size.y:
			return Rect2()
	elif place.end.y + gap > orders.get_global_rect().position.y:
		return Rect2()
	if not safe_part().grow(0.5).encloses(place):
		return Rect2()
	var others := covers()
	others.erase(notice.get_global_rect())
	if hint.visible and not notice.top_level:
		others.erase(hint.get_global_rect())
	return Rect2() if others.any(func(part: Rect2) -> bool: return part.grow(-0.5).intersects(place)) else place


## Whether a panel besides the clock is open at the top.
func has_open_top_panel() -> bool:
	return _top_row.get_children().any(func(panel: Control) -> bool: return panel != status and panel.visible)


## The parts of the screen where panels hide the map. Messages do not count, because they go.
func covered_parts() -> Array[Rect2]:
	var parts: Array[Rect2] = []
	for panel: Control in _top_row.get_children():
		if panel.is_visible_in_tree():
			parts.append(panel.get_global_rect().intersection(_top.get_global_rect()))
	if _top.pinned_part().has_area():
		parts.append(_top.pinned_part())
	for panel: Control in [_order_scroll, _setup_scroll, orders, targets]:
		if panel.is_visible_in_tree():
			parts.append(panel.get_global_rect())
	return parts


## The part of the screen between the clock and the buttons, with nothing lasting over it.
func map_part() -> Rect2:
	var part := safe_part()
	var bottom := orders.get_global_rect().position.y
	var top := minf(_top.get_global_rect().end.y, bottom - 1.0)
	return Rect2(part.position.x, top, part.size.x, bottom - top)


## On a phone on its side, messages go beside the panel at the top, unless a report is there.
func _place_notice() -> void:
	var rows := _rows.get_global_rect()
	var used := status.get_global_rect().end.x
	for panel: Control in _top_row.get_children():
		if panel.visible:
			used = maxf(used, panel.get_global_rect().end.x)
	var room := rows.end.x - used - _rows.get_theme_constant(&"separation")
	if rows.size.y < StatusPanel.LOW_SCREEN and not report.visible and room >= LEAST_NOTICE * TextSize.factor:
		_place_run_order()
		var below := 0.0
		if _run_order != null and _run_order.visible and _run_order.position.y == 0.0:
			below = _run_order.size.y + OrderBar.GAP
		notice.go_to_top(Vector2(rows.end.x, rows.position.y + below), room)
	else:
		_place_run_order()
		notice.go_to_bottom()
	_share_height()


## Setting up a run takes the place of giving orders, so that both fit on a phone.
func _show_setup(on: bool) -> void:
	if on:
		# Its groups stand in the bar, and would stay there without the list.
		orders.menu.close()
	setup.visible = on
	status.for_testers = on
	_setup_scroll.visible = on
	# Not the row around it, which follows. Hiding both at once leaves Godot with a wrong idea of
	# what shows.
	%OrderPanels.visible = not on
	# Upright, a phone has no room for both.
	var screen := get_viewport().get_visible_rect().size
	orders.shows_orders = _running and not (on and screen.x < OrderBar.WIDE)
	_place_run_order()
	if on:
		setup_opened.emit()


func _offer_list() -> void:
	_open_list.visible = _running and AccessOptions.map_list


## On a small screen, the list takes the place of everything else.
func _share_screen() -> void:
	_rows.visible = not (targets.visible and targets.covers_screen())


## Screen readers say messages and reports as they come. The open list says them itself, so
## these stay quiet meanwhile.
func _choose_reader() -> void:
	notice.read_out(not targets.visible)
	hint.read_out(not targets.visible)
	report.read_out(not targets.visible)
	question.read_out(not targets.visible)


## Gives someone with a screen reader a place on the screen again. For others, a button with
## focus would take Space away from pause.
func _leave_list() -> void:
	var place := _place_after_list()
	if AccessOptions.has_screen_reader() and place.is_visible_in_tree():
		place.grab_focus()


func _place_after_list() -> Button:
	return report.button if report.visible and report.is_run_over() else _open_list
