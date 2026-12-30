"""Small building blocks for making sound with numpy. All signals are mono unless said."""

import numpy as np

RATE = 44100


def seconds(length: float) -> int:
    return int(length * RATE)


def times(length: float) -> np.ndarray:
    return np.arange(seconds(length)) / RATE


def fade(signal: np.ndarray, start: float = 0.002, end: float = 0.02) -> np.ndarray:
    """Ramp both ends to zero, so that nothing clicks."""
    out = signal.copy()
    first, last = max(seconds(start), 1), max(seconds(end), 1)
    out[:first] *= np.linspace(0, 1, first)
    out[-last:] *= np.linspace(1, 0, last)
    return out


def band(signal: np.ndarray, low: float = 0, high: float = 0, order: int = 2) -> np.ndarray:
    """Keep what lies between low and high, in hertz. 0 leaves that side open."""
    size = 2 ** int(np.ceil(np.log2(len(signal) * 2)))
    freqs = np.maximum(np.fft.rfftfreq(size, 1 / RATE), 1e-3)
    gain = np.ones_like(freqs)
    if low:
        gain /= np.sqrt(1 + (low / freqs) ** (2 * order))
    if high:
        gain /= np.sqrt(1 + (freqs / high) ** (2 * order))
    return np.fft.irfft(np.fft.rfft(signal, size) * gain, size)[: len(signal)]


def tone(freq, length: float, harmonics=(1.0,)) -> np.ndarray:
    """A tone of a fixed pitch, or of one pitch for each sample."""
    freqs = np.broadcast_to(freq, seconds(length))
    phase = 2 * np.pi * np.cumsum(freqs) / RATE
    out = np.zeros(len(phase))
    for number, level in enumerate(harmonics, start=1):
        out += level * np.sin(number * phase) * (freqs * number < RATE * 0.45)
    return out


def saw(freq, length: float, count: int = 24) -> np.ndarray:
    return tone(freq, length, [1 / number for number in range(1, count + 1)])


def glide(start: float, end: float, length: float, speed: float) -> np.ndarray:
    """A pitch that falls or rises towards end. A higher speed gets there sooner."""
    return end + (start - end) * np.exp(-speed * times(length))


def decay(length: float, speed: float) -> np.ndarray:
    return np.exp(-speed * times(length))


def struck(length: float, partials) -> np.ndarray:
    """Struck metal: (pitch, level, speed of decay) for each partial."""
    t = times(length)
    return sum(level * np.sin(2 * np.pi * pitch * t) * np.exp(-speed * t) for pitch, level, speed in partials)


def drive(signal: np.ndarray, amount: float) -> np.ndarray:
    """Overdrive. It adds overtones, which small phone speakers need to play low sounds."""
    return np.tanh(signal * amount) / np.tanh(amount)


def place(parts, length: float) -> np.ndarray:
    """Add (start in seconds, level, signal) parts together, cut to the length."""
    out = np.zeros(seconds(length))
    for start, level, signal in parts:
        at = seconds(start)
        size = min(len(signal), len(out) - at)
        if size > 0:
            out[at : at + size] += level * signal[:size]
    return out


def room(signal: np.ndarray, rng, wet: float, tail: float, high: float = 3000, wrap: bool = False) -> np.ndarray:
    """Add an echoing space. With wrap, the tail runs into the start, for loops."""
    length = seconds(tail)
    echo = band(rng.standard_normal(length) * np.exp(-6.9 * np.arange(length) / length), 150, high)
    echo /= np.sqrt(np.sum(echo**2))
    if wrap:
        padded = np.concatenate([echo, np.zeros(len(signal) - length)])
        return signal + wet * np.fft.irfft(np.fft.rfft(signal) * np.fft.rfft(padded), len(signal))
    size = len(signal) + length
    wide = np.fft.irfft(np.fft.rfft(signal, size) * np.fft.rfft(echo, size), size)[: len(signal)]
    return signal + wet * wide


def loudness(signal: np.ndarray) -> float:
    """The loudest 50 ms, in dB below full scale, counting only what a phone speaker can play."""
    heard = band(signal, 250)
    size = seconds(0.05)
    power = np.convolve(heard**2, np.ones(size) / size, "same")
    return 10 * np.log10(np.max(power) + 1e-12)
