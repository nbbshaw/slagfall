#!/usr/bin/env python3
"""Turn picked recordings into the sound effects in game/audio/effects/.

Run: python3 art-source/audio/prepare_effects.py <folder with the picked recordings> [name ...]
Needs numpy and ffmpeg. The recordings are not in the repository, because they are large. Each
has a record in art-source/audio/records/ with the description and seed that made it.
"""

import shutil
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

from synth import RATE, band, fade, loudness

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "game" / "audio" / "effects"
RECORDS = Path(__file__).resolve().parent / "records"

## For each effect: how loud it is in dB, then the takes that were picked. The game chooses
## between them at random. A take called "mix" is layered from several recordings, listed in its
## record. This table sets the whole mix, so change levels here and nowhere else.
EFFECTS: dict[str, tuple[float, list[int | str]]] = {
    "slag_landed_large": (-11, [1, 7]),
    "slag_landed_medium": (-14, ["large1"]),
    "slag_landed_small": (-17, ["large1"]),
    "slag_cooled": (-32, [5, 7, 8]),
    "slag_cold": (-29, [2, 4]),
    "crew_ordered": (-23, [1, 2, 3, 4]),
    "crew_arrived": (-24, ["mix2", "mix3", "mix4"]),
    "crew_finished": (-23, [1, 4]),
    "crew_recovered": (-21, [3, 4]),
    "crew_sheltered": (-20, [1, 2]),
    "crew_hurt": (-17, [1, 4]),
    "crew_down": (-19, ["mix2"]),
    "crew_awaits_treatment": (-22, [1]),
    "crew_saved_shelter": (-19, [2, 3]),
    "shield_placed": (-20, [6]),
    "shield_ready": (-20, [7]),
    "shield_saved": (-21, [4]),
    "shield_held_small": (-18, [1, 4]),
    "shield_held_medium": (-16, [2, 3]),
    "shield_held_large": (-14, [5, 6]),
    "shield_failed": (-13, ["mix1"]),
    "shield_repaired": (-31, [1, 9, 10, 11]),
    "metal_gathered": (-28, [1, 12]),
    "rare_metal_gathered": (-27, [11]),
    "pad_repaired": (-31, [2, 3, 4, 5]),
    "pad_damaged": (-12, [5, 7]),
    "warning_started": (-14, ["10up18"]),
    "fall_started": (-15, [7]),
    "salvage_started": (-18, [7]),
    "calm_started": (-23, [11]),
    "run_survived": (-16, [12]),
    "pad_lost": (-13, ["mix1"]),
    "order_refused": (-22, [2, 4]),
    "building_placed": (-20, [1, 2]),
    "building_ready": (-19, ["c"]),
    "building_damaged": (-15, [1, 2]),
    "building_broken": (-13, [1]),
    "building_removed": (-21, [1]),
    "belt_laid": (-22, [1, 2]),
    "belt_ready": (-22, [1]),
    "belt_cut": (-16, [1, 2]),
    "belt_mended": (-29, [1, 2]),
    "belt_removed": (-22, [1]),
    "pile_found": (-25, [1, 2]),
    "weather_forecast": (-21, [1]),
    "weather_started": (-20, [1]),
    "weather_ended": (-24, [1]),
    "fog_endangers_crew": (-18, [1, 2]),
    "question_asked": (-20, [1]),
    "question_answered": (-22, [1]),
    "audit_passed": (-20, [1]),
    "audit_failed": (-20, [1]),
    "upgrade_fitted": (-20, [1, 2]),
    "power_short": (-17, [1, 2]),
    "power_back": (-20, [1]),
    "deposit_empty": (-23, [2]),
    "site_half_turned": (-22, [1]),
    "site_turned": (-20, ["a"]),
    "road_laid": (-23, [1, 2]),
    "road_repaired": (-22, [1]),
    "wall_raised": (-32, [6, 7, 8, 9, 10]),
    "wall_held": (-16, [1, 2, 3]),
    "wall_fell": (-14, [1, 2]),
    "wall_crumbled": (-30, [1, 2, 3, 4]),
    "wall_struck": (-25, [1, 2, 3, 4]),
    "wave_forecast": (-20, [1]),
    "wave_started": (-14, [1]),
    "wave_beaten": (-20, [1]),
    "waves_weakened": (-18, [1]),
    "enemy_reached_pad": (-18, [1, 2]),
    "enemy_hit_pad": (-24, [1, 2, 3, 4, 5]),
    "enemy_hit_crew": (-25, ["b"]),
    "enemy_wrecked": (-18, [1, 2, 3]),
    "gun_fired": (-20, [1, 2, 3, 4]),
    "gun_fired_loaded": (-16, [1, 2, 3]),
    "gun_loaded": (-20, [1]),
    "gun_not_loaded": (-21, [1]),
    "building_set_up": (-22, [1]),
    "building_packed": (-22, [1]),
    "charge_taken": (-23, [1]),
    "charge_used": (-15, [1, 2]),
    "truck_built": (-20, [1]),
    "truck_taken": (-22, [1, 2]),
    "truck_left": (-24, [1, 2]),
    "truck_damaged": (-16, [1, 2]),
    "truck_broken": (-14, [1]),
    "carrying_started": (-20, [1]),
    "load_dropped": (-19, [1, 2]),
    "load_too_late": (-20, [1]),
    "nest_found": (-20, [1]),
    "nest_shot": (-26, [1, 2, 3, 4]),
    "nest_hit_by_slag": (-16, [1, 2]),
    "nest_broken": (-16, [1]),
    "nest_ate": (-22, [1]),
    "nest_healed": (-25, [1]),
    "hive_growing": (-21, [1]),
    "hive_learned": (-18, [1]),
    "hive_hatched": (-19, [1]),
    "hive_pods_broken": (-20, [1]),
    "hive_watcher_stopped": (-20, [1]),
    "crew_hired": (-21, [1]),
    "rations_delivered": (-22, [1]),
    "food_runs_out": (-18, [1]),
    "person_died": (-20, [1]),
    "memorial_built": (-22, [1]),
    "fighter_ordered": (-24, [1, 2]),
    "fighter_arrived": (-24, [1]),
    "fighter_fired": (-22, [1, 2, 3, 4]),
    "enemy_hit_fighter": (-23, [1, 2, 3]),
    "fighter_lost": (-15, [1]),
    "rallied": (-17, [1]),
    "rally_over": (-20, [1]),
    "lost_property_found": (-22, [1]),
    "supply_order_filled": (-21, [1]),
    "relief_leaves_soon": (-21, [1]),
    "mortar_fired": (-17, [1, 2, 3]),
    "shell_landed": (-17, [1, 2, 3]),
    "lobber_stopped": (-21, [1]),
    "lobber_threw": (-18, [3]),
    "lobber_shell_landed": (-20, [2]),
    "mine_laid": (-23, [1]),
    "mine_set_off_enemy": (-15, [1, 2]),
    "mine_set_off_slag": (-16, [1]),
    "enemy_climbs": (-21, [1, 2]),
    "shot_bounced": (-27, [1, 2, 3]),
    "roof_dropped": (-16, [1]),
    "enemy_shoved": (-20, [2]),
    "store_exploded": (-13, [1]),
}
## Sounds that repeat often but have few takes. Each take is also played a little slower or
## faster, so that the same sound does not come twice in a row.
SPEEDS = {
    "slag_landed_medium": [1, 0.93, 1.07],
    "slag_landed_small": [1, 0.93, 1.07],
    "metal_gathered": [1, 1.05],
    "rare_metal_gathered": [1, 0.96, 1.04],
    "enemy_hit_crew": [1, 0.94, 1.05, 0.9],
    "lobber_threw": [1, 0.94, 1.06],
    "lobber_shell_landed": [1, 0.93],
    "enemy_shoved": [1, 0.94],
}
## Sounds that come once a second end within it, or they would pile up.
LONGEST = {"shield_repaired": 0.9, "pad_repaired": 0.9, "belt_ready": 2.0, "power_short": 2.0, "power_back": 2.0}
## Seconds left out at the start of recordings that take too long to begin.
LATE = {"building_broken": 0.6, "building_removed": 1.1, "weather_forecast": 0.3, "upgrade_fitted_1": 0.4}
## Recordings with nearly everything below what a phone speaker plays. The lows are turned down by
## this many dB, or the rest would have to be so loud that it distorts.
LOWS = {"wall_held": 12, "wall_fell": 10, "wall_crumbled": 8, "question_answered": 8, "truck_built": 6, "load_too_late": 6, "gun_fired_loaded": 5, "nest_shot": 6}
## Recordings that grow louder, though players must notice them at once. The start is turned up by
## this many dB, and less and less until the end.
EARLY = {"wave_started": 9, "hive_learned": 9}
## Seconds of silence before a sound, because slag lands in the same moment and must be heard first.
AFTER = {"mine_set_off_slag": 0.2}
## A recording starts where it first comes this close to its peak, less a few milliseconds.
START = 0.03
LEAD = 0.004
## It ends where nothing louder than this follows.
END = 0.002


def source_rate(path: Path) -> int:
    return int(subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "stream=sample_rate", "-of", "csv=p=0", str(path)],
        check=True, capture_output=True).stdout)


def read(path: Path, speed: float, late: float, lows: float) -> np.ndarray:
    filters = [f"asetrate={round(source_rate(path) * speed)}"]
    if late:
        filters.insert(0, f"atrim={late}")
    if lows:
        filters.append(f"bass=g={-lows}:f=250")
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-af", ",".join(filters), "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"],
        check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<f4").astype(float)


def prepare(signal: np.ndarray, level: float, longest: float, early: float) -> np.ndarray:
    """Cuts the silence around a sound, so that it starts with its event, and sets how loud it is."""
    # Nothing plays the lowest rumble, but it would push the music down in the limiter.
    signal = band(signal, 35)
    size = np.abs(signal) / np.max(np.abs(signal))
    start = max(0, int(np.argmax(size > START)) - int(LEAD * RATE))
    end = len(size) - int(np.argmax(size[::-1] > END))
    signal = fade(signal[start:min(end, start + int(longest * RATE))], end=0.08)
    signal = signal * 10 ** (np.linspace(early, 0, len(signal)) / 20)
    signal = signal * 10 ** ((level - loudness(signal)) / 20)
    # Round off peaks above -1 dB instead of cutting them.
    return signal if np.max(np.abs(signal)) < 0.89 else 0.89 * np.tanh(signal / 0.89)


def main(folder: Path, names: list[str]) -> None:
    RECORDS.mkdir(exist_ok=True)
    for name in names or EFFECTS:
        level, takes = EFFECTS[name]
        versions = [(take, speed) for take in takes for speed in SPEEDS.get(name, [1])]
        # Godot's .import files stay beside the versions that stay, because they hold their ids.
        for old in OUT.glob(f"{name}_[0-9]*.wav*"):
            if int(old.name.split(".")[0].rsplit("_", 1)[1]) > len(versions):
                old.unlink()
        for version, (take, speed) in enumerate(versions, 1):
            recording = read(folder / f"{name}_{take}.wav", speed, LATE.get(f"{name}_{take}", LATE.get(name, 0)), LOWS.get(name, 0))
            samples = np.round(prepare(recording, level, LONGEST.get(name, 99), EARLY.get(name, 0)) * 32767).astype("<i2")
            samples = np.concatenate([np.zeros(int(AFTER.get(name, 0) * RATE), "<i2"), samples])
            with wave.open(str(OUT / f"{name}_{version}.wav"), "wb") as file:
                file.setnchannels(1)
                file.setsampwidth(2)
                file.setframerate(RATE)
                file.writeframes(samples.tobytes())
            shutil.copyfile(folder / f"{name}_{take}.json", RECORDS / f"{name}_{take}.json")
            print(f"{name}_{version}: take {take} at speed {speed}, {len(samples) / RATE:.2f} s")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), sys.argv[2:])
