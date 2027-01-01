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

@onready var status: StatusPanel = %StatusPanel
@onready var notice: NoticePanel = %NoticePanel
@onready var hint: HintPanel = %HintPanel
@onready var report: ReportPanel = %ReportPanel
@onready var question: QuestionCard = %QuestionCard
@onready var orders: OrderBar = %OrderBar
@onready var pace: PaceBar = %PaceBar
@onready var setup: SetupPanel = %SetupPanel
@onready var targets: TargetList = %TargetList
## Where the story reader puts what a crew says. It lies over the map, beneath the panels.
@onready var story_reply: Label = %StoryReply
## They lie there too.
@onready var pointers: ZonePointers = %ZonePointers
@onready var _open_list: Button = %OpenList

var _running := false

@onready var _rows: Container = $SafeArea/Rows
@onready var _top: FitScroll = %TopScroll
@onready var _top_row: Container = $SafeArea/Rows/TopScroll/Top
@onready var _order_scroll: FitScroll = %OrderScroll
@onready var _controls: Control = %Controls


func _ready() -> void:
	pace.pause_pressed.connect(pause_pressed.emit)
	pace.speed_pressed.connect(speed_pressed.emit)
	pace.more_toggled.connect(_show_setup)
	orders.cancel_pressed.connect(cancel_pressed.emit)
	_open_list.pressed.connect(targets.open)
	# The settings hide this while they are open, and may have changed what it offers.
	visibility_changed.connect(_offer_list)
	targets.visibility_changed.connect(_share_screen)
	targets.visibility_changed.connect(_choose_reader)
	targets.resized.connect(_share_screen)
	targets.closed.connect(_leave_list)
	pace.open_more(true)
	for part: Control in [_order_scroll, _controls, notice]:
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
	orders.pace = pace
	orders.fit_text()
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


## Clears away the last run and the choices for starting one.
func show_new_run() -> void:
	_running = true
	notice.hide()
	report.hide()
	question.start_run()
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
	for row: Node in [_top_row, orders, orders.crews, orders.get_node(^"Actions"), orders.menu, pace, setup]:
		parts.append_array(row.get_children().filter(func(part: Node) -> bool: return part is Control))
	var found: Array[Rect2] = []
	for part in parts:
		# These only hold the buttons, with map between them.
		if part.is_visible_in_tree() and part.name not in [&"Crews", &"Actions", &"BuildMenu"]:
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
	var left := SafeArea.room(_rows).y - _controls.get_combined_minimum_size().y
	var gaps := 2
	if _order_scroll.visible:
		left -= _order_scroll.get_combined_minimum_size().y
		gaps += 1
	# A message lies over the map. Panels that would reach under it end above it instead.
	if notice.visible and not notice.top_level:
		left -= notice.get_combined_minimum_size().y
	left -= gaps * _rows.get_theme_constant(&"separation")
	# A long message in large text can be too high even for the clock alone. Then it reaches over
	# the orders, and not under the clock.
	notice.lower(maxf(LEAST_TOP - left, 0.0))
	left -= _place_hint(left - maxf(LEAST_TOP, notice.size.y if notice.visible and notice.top_level else 0.0))
	# The outpost is in the middle of a low screen, so large words stop above it. A panel that came
	# beside the clock has something new to say, and may take more.
	status.put_stores_first(orders.is_flat())
	if orders.is_flat() and not status.for_testers and _top_row.get_children().all(
			func(panel: Control) -> bool: return panel == status or not panel.visible):
		left = minf(left, status.least_height())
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


## The parts of the screen where panels hide the map. Messages do not count, because they go.
func covered_parts() -> Array[Rect2]:
	var parts: Array[Rect2] = []
	for panel: Control in _top_row.get_children():
		if panel.is_visible_in_tree():
			parts.append(panel.get_global_rect().intersection(_top.get_global_rect()))
	if _top.pinned_part().has_area():
		parts.append(_top.pinned_part())
	for panel: Control in [_order_scroll, _controls, targets]:
		if panel.is_visible_in_tree():
			parts.append(panel.get_global_rect())
	return parts


## On a phone on its side, messages go beside the panel at the top, unless a report is there.
func _place_notice() -> void:
	var rows := _rows.get_global_rect()
	var used := status.get_global_rect().end.x
	for panel: Control in _top_row.get_children():
		if panel.visible:
			used = maxf(used, panel.get_global_rect().end.x)
	var room := rows.end.x - used - _rows.get_theme_constant(&"separation")
	if rows.size.y < StatusPanel.LOW_SCREEN and not report.visible and room >= LEAST_NOTICE * TextSize.factor:
		notice.go_to_top(Vector2(rows.end.x, rows.position.y), room)
	else:
		notice.go_to_bottom()
	_share_height()


## Setting up a run takes the place of giving orders, so that both fit on a phone.
func _show_setup(on: bool) -> void:
	setup.visible = on
	status.for_testers = on
	orders.visible = _running and not on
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
