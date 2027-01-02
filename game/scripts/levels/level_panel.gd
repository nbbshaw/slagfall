class_name LevelPanel
extends PlacingPanel
## Says what the next level of the outpost brings, with a button for each kind of crew and the one
## that pays.

signal job_pressed(job: String)
signal buy_pressed
## Why the button that pays is greyed out, after a press on it.
signal refused(text: String)

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

@onready var _buy: Button = %BuyLevel
@onready var _jobs: Dictionary[String, Button] = {"gatherer": %PickGatherer, "builder": %PickBuilder}


func _ready() -> void:
	super()
	_buy.pressed.connect(buy_pressed.emit)
	OrderBar.explain(_buy, refused)
	for job in _jobs:
		_jobs[job].icon = JobMark.picture(job)
		_jobs[job].pressed.connect(job_pressed.emit.bind(job))


## `picked` is the kind of crew the player chose, or empty.
func show_level(snapshot: Dictionary, picked: String) -> void:
	var words := LevelWords.about(snapshot)
	for one: Dictionary in snapshot.levels.specialists:
		_jobs[one.specialist].set_pressed_no_signal(one.specialist == picked)
		if one.specialist == picked:
			words = LevelWords.of_job(one)
	_say(words, WIDE if get_viewport_rect().size.y < StatusPanel.LOW_SCREEN else WIDTH)
	var next: Dictionary = snapshot.levels.next
	_buy.text = LevelWords.price(next)
	var why := RegionFeature.why_not_paid(snapshot, next.metal_cost, next.rare_metal_cost)
	RegionFeature.grey_out(_buy, why if not why.is_empty() else tr("levels.pick_first") if picked.is_empty() else "")
	_appear()


func buy_button() -> Button:
	return _buy
