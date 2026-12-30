# Accessibility

Seven features must work at the first public release. Building for them now is much cheaper than adding them later, so every change follows the rules below. Settings screens and other large pieces come later, as the roadmap allows.

| Feature | Rules |
| --- | --- |
| Scalable text | Take font sizes from the shared theme, not from each control. Nothing is smaller than 16 units. Let buttons grow with their text, and never cut text off. Every control must still be reachable with text at 200% on a phone. |
| Never colour alone | Give each meaning its own shape, pattern or words. Check new screens in greyscale. Anything that matters on the map needs 3:1 contrast with the ground, or an edge that has it. The [art guide](../art-source/README.md) lists the colour pairs to watch. |
| Remappable controls | Read keys through named actions in the input map, never as fixed keys. Anything done with a pointer also needs a way to do it with the keyboard. Anything done with two fingers also needs a button. |
| Reduced motion and flashing | Never show more than three bright flashes in any second, over the whole screen and at every game speed. Give every effect a still version that says the same thing, without shaking, flickering, spreading or sliding. |
| Full play while paused | Every order, menu and minigame works while paused. Messages do not time out while paused. Count game time in simulation steps, not seconds on the clock. |
| Screen reader support | Every button can take focus when a screen reader is on (`FOCUS_ACCESSIBILITY` or `FOCUS_ALL`, never `FOCUS_NONE`), and has a name that makes sense when heard alone. Anything chosen on the map can also be chosen from a list. Read out events that matter, and sum up those that repeat every second. |
| Community translations | Keep player text in translation files. Write whole sentences with named placeholders, and use plural forms. Never join a sentence from parts, because other languages order words differently. |

## Before asking for review

For a change that players can see or hear, check that:

- it makes sense in greyscale
- it makes sense with the sound off, and important sounds have something to see
- it can be done while paused
- it adds no fixed keys, no font sizes outside the theme and no joined sentences
- a new thing to pick on the map says how it will appear in a list

Some existing screens do not follow every rule yet. Do not copy them. Fix what you touch, or open an issue.
