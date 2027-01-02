class_name CommsView
extends Node
## Shows what Tally and the crews say besides the game's own messages: a line in the place of those,
## with the speaker's tag, and bubbles over crews. Somebody else decides what is said and when.
##
## A line is a dictionary: `id`, `speaker` (tally or crew), `crew` (its id, or 0), `text`, `priority`
## (0 is the most urgent), `bubble` and `banner`, which say where it goes. None of it is ever the only
## place that tells something, so all of it makes way for the rest of the screen.

const TALLY := "tally"
const URGENT := 0
## A crew that answers Tally within this many seconds stands below Tally's line.
const ANSWER_TIME := 4.0

## Set these before `watch`. `sound` may stay null.
var hud: Hud
var region: RegionView
var camera: MapCamera
var sim: SimLink
var sound: GameSound

var _shown := {}
## How long the line in the message area has been there, in seconds in which the run went on.
var _age := 0.0


func _ready() -> void:
	process_priority = 2


func set_up(new_hud: Hud, new_region: RegionView, new_camera: MapCamera, new_sim: SimLink, new_sound: GameSound) -> void:
	hud = new_hud
	region = new_region
	camera = new_camera
	sim = new_sim
	sound = new_sound
	hud.bubbles.badge_of = region.crew_badge
	hud.bubbles.covered = hud.covers
	hud.bubbles.distance = camera.distance
	hud.bubbles.is_paused = func() -> bool: return sim.paused
	hud.bubbles.is_allowed = func() -> bool: return hud.visible and not hud.orders.makes_room and not hud.story_reply.visible


## Starts listening to whoever decides, by its signals `line_said` and `silenced`.
func watch(director: Object) -> void:
	director.connect(&"line_said", show_line)
	director.connect(&"silenced", silence)


## Whether all of this line could be shown now. Asked often, so it changes nothing.
func can_show(line: Dictionary) -> bool:
	if line.get("bubble", false):
		if line.crew == 0 or not hud.bubbles.has_room(line.crew, line.text):
			return false
	return not line.get("banner", false) or _has_room(line)


func show_line(line: Dictionary) -> void:
	if line.get("bubble", false):
		hud.bubbles.say(line.id, line.crew, line.text)
	if not line.get("banner", false) or not _has_room(line):
		return
	var answers := _is_answer(line)
	hud.notice.show_comms(_tag(line), line.speaker == TALLY, line.text, answers)
	if not answers:
		_shown = line
		_age = 0.0
	if sound != null:
		# What happened comes first, and is told to the sound after this.
		sound.play_cue.call_deferred(line.speaker, line.crew)


func silence() -> void:
	hud.bubbles.clear()
	hud.notice.drop_comms()


func _process(delta: float) -> void:
	if FrameSaver.saving or not hud.notice.is_comms():
		return
	if not sim.paused:
		_age += delta
	# A panel, a list or a hint may have come since.
	if not _may_stay(_shown.priority) or hud.place_for_comms(hud.notice.get_combined_minimum_size()) == Rect2():
		hud.notice.drop_comms()


func _has_room(line: Dictionary) -> bool:
	if hud.notice.visible and not hud.notice.is_comms() or not _may_stay(line.priority):
		return false
	var place := hud.place_for_comms(hud.notice.size_with(_tag(line), line.text, _is_answer(line)))
	return place != Rect2() and not hud.bubbles.is_over_zone(place)


func _is_answer(line: Dictionary) -> bool:
	return line.speaker != TALLY and hud.notice.is_comms() and _shown.speaker == TALLY and _age <= ANSWER_TIME


## Whether the moment leaves the message area to talk.
func _may_stay(priority: int) -> bool:
	if not hud.visible or not sim.is_running():
		return false
	if hud.report.visible and not hud.report.is_run_over() and priority != URGENT:
		return false
	var screen := hud.safe_part().size
	var is_large := TextSize.factor >= 2.0
	# There, a line would lie over the sizes of landing areas.
	if is_large and minf(screen.x, screen.y) < OrderBar.SMALL_SCREEN and sim.snapshot().phase in ["warning", "fall"]:
		return false
	# And there, over what the player reads.
	return not (is_large or screen.y < OrderBar.SMALL_SCREEN) or not hud.has_open_top_panel()


func _tag(line: Dictionary) -> String:
	if line.speaker == TALLY:
		return tr("screen.comms.tally")
	for crew: Dictionary in sim.snapshot().crews:
		if crew.id == line.crew:
			return tr("screen.comms.crew").format({"crew": str(crew.name).to_upper()})
	return tr("screen.comms.nobody")
