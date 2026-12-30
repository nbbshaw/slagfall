class_name FlashLimit
## Counts bright flashes for the whole screen. More than three in a second can cause
## seizures, so ask here before showing anything large that brightens and then darkens.
##
## Counts real time, not game time, so the limit is the same at every speed. One flash
## is one pulse: an effect that pulses twice must ask twice.

const MOST := 3
## A little over a second, because a flash is seen up to a tenth of a second after it starts.
const WINDOW_MS := 1100

## When each recent flash was allowed, in milliseconds.
static var _times: Array[int] = []


## Says whether a flash may start now, and counts it if so.
static func allow(now := Time.get_ticks_msec()) -> bool:
	_times = _times.filter(func(time: int) -> bool: return now - time <= WINDOW_MS)
	if _times.size() >= MOST:
		return false
	_times.append(now)
	return true


## Forgets every flash. Only for tests.
static func reset() -> void:
	_times.clear()
