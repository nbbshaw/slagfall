# Roadmap

Prove the risky technology first, then the fun, then the scale. Each milestone must pass before the next begins. Progress is tracked in the [milestones](https://github.com/nbbshaw/slagfall/milestones).

1. **It runs everywhere.** A Godot project with a small Rust simulation runs on Windows, Linux and a real Android phone, and gives identical results on each. Tests on a Mac and an iPhone come later. Rust support for Godot on phones is experimental, so this comes first. C++ is the fallback.
2. **One region is fun.** It starts as the fall loop alone, in plain grey shapes: prepare, shelter, then race for the metal. It then grows into scouting, clearing, securing and settling one generated region. Leftover machines are the only opponent.
   It passes when new players choose to face another fall without being asked, and can explain why they lost.
3. **The planet feels real.** A generated globe zooms into matching local maps. Hundreds of colonists run smoothly on a phone.
4. **A full run.** Several regions, trade, research, all three endings and the returning governor. The wilds join the machines as an opponent.
5. **First public release.** The remaining opponents, politics, game modes, accessibility checks and app stores.
6. **After release.** Co-op on a shared planet.

## Exceptions to the order

**The planet.** Work on it may start once the first playable build exists, before milestone 2 passes. A changed fall loop would not waste it. This covers only:

- the planet itself: its size, spin and heat, and how regions sit on a globe
- these region types: glass deserts, slag seas, polar ice, fungus forests and ruined megastructures
- the globe screen and the zoom into a region

**Features for one region.** The project's owner played the first build, called the fall loop fine for now and asked for features. So these may start too, before milestone 2 passes:

- deposits of metal, ice and other materials on the land, and machine sites
- more kinds of material, and chains that turn one into another: belts, pipes, workshops, and parts that lead to new buildings
- roads, and vehicles that crews drive
- new ways to defend against falls, besides shields
- waves of enemies that march on the outpost, and several kinds of them
- machines the player builds to fight, called guard rigs, so that crews can gather, build and repair
- levels for the command outpost, each of which adds a crew of specialists and room for more rigs
- weapons besides the gun, each with a job of its own and a blind spot, starting with a mortar
- weather that changes how a fall is played
- trainings for the governor, bought during a run and lasting until it ends, so that each run grows its own strengths
- upgrades for buildings and units, which show in their models
- the people: homes, jobs, health and morale
- special events, and the audit, a bet the player can take
- how opponents respond to the player's faction and way of playing, with a first test of the hive in one region; both stay switched off, because players meet the machines first
- blueprints and administrators that take work off the player, and an order in which things unlock
- working out in the background what a region makes, without simulating every belt
- progress from one run to the next: upgrades for the ship's computer that the player picks after a run and keeps, and a danger they can choose
- a few hidden nods to science fiction, which never help a player win

The owner also asked for the rest of politics, such as factions, laws and pacts, and for something to spend money on late in a game. Those may be designed now, and are built in the milestones above.

Everything else keeps to the order above. That includes caves, trade between regions, and the rest of milestone 3. Milestone 3 still passes only after milestone 2.
