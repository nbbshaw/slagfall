# Roadmap

Prove the risky technology first, then the fun, then the scale. Each milestone must pass before the next begins. Progress is tracked in the [milestones](https://github.com/nbbshaw/slagfall/milestones).

1. **It runs everywhere.** A Godot project with a small Rust simulation runs on Windows, Linux and a real Android phone, and gives identical results on each. Tests on a Mac and an iPhone come later. Rust support for Godot on phones is experimental, so this comes first. C++ is the fallback.
2. **One region is fun.** It starts as the fall loop alone, in plain grey shapes: prepare, shelter, then race for the metal. It then grows into scouting, clearing, securing and settling one generated region. Leftover machines are the only opponent.
   It passes when new players choose to face another fall without being asked, and can explain why they lost.
3. **The planet feels real.** A generated globe zooms into matching local maps. Hundreds of colonists run smoothly on a phone.
4. **A full run.** Several regions, trade, research, all three endings and the returning governor.
5. **First public release.** The remaining opponents, politics, game modes, accessibility checks and app stores.
6. **After release.** Co-op on a shared planet.

## One exception to the order

Work on the planet may start once the first playable build exists, before milestone 2 passes. A changed fall loop would not waste it. The exception covers only:

- the planet itself: its size, spin and heat, and how regions sit on a globe
- these region types: glass deserts, slag seas, polar ice, fungus forests and ruined megastructures
- the globe screen and the zoom into a region

Everything else keeps to the order above. That includes caves, placing metal, ice or machine sites on the land, and the rest of milestone 3. Milestone 3 still passes only after milestone 2.
