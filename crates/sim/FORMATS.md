# Commands, events and snapshot

The simulation takes commands in and gives events and a snapshot out. Nothing else crosses this boundary. A test checks that the examples here match what the simulation really says.

The examples are JSON. In Godot, the bridge (`crates/bridge/`) turns each message into a `Dictionary` with the same keys, and whole numbers stay whole.

## Units

| What | Unit |
| --- | --- |
| Time | Steps. 10 steps are one second at normal speed (`STEPS_PER_SECOND`). |
| Position, radius | 256 units are one map tile (`UNITS_PER_TILE`), the same unit Planet uses for height. `x` and `y` run from 0 up to, but not including, `map_size`. The tile is `x / 256`, rounded down. |
| Slag size | 1 small, 2 medium, 3 large, and 4 huge when falls come in kinds. Slag that a beacon called can be larger. |
| Health | Whole numbers, from 0 to `max_health` |
| Ids | Whole numbers from 1. Crews, shields and piles keep theirs for the whole run. Zone ids start again with each fall. |

**Pause and speed belong to the interface.** It decides how many steps to run for each frame, and draws movement smoothly between two steps. Pause means running none. Neither is a command, and neither can change a result.

## How the loop works

The numbers are in `game/data/`, in one file for each feature: `phases`, `falls`, `pad`, `shields`, `crews`, `salvage`, `scouting`, `stages`, `buildings`, `machines`, `people`, `fetching`, `upgrades`, `beacon`, `hive`, `walls`, `weather`, `chains`, `questions`, `power`, `roads`, `trucks`, `carry`, `settled`, `loss`, `shapes`, `charges`, `blueprints`, `waves`, `guns`, `lengths`, `hiring`, `stores`, `levels`, `splits`, `fighters`, `rams`, `mortars`, `trainings`, `enemies`, `lobbers`, `lasting`, `masts`, `menders` and `supply_orders`.

- **Shields** protect whatever is inside their radius. Slag that comes down on a working shield damages it and burns up, leaving no metal. If the hit is as much as the shield has left, it breaks and the slag lands at full size. Where several cover the place, the one that would have the most health left after the hit takes it, or the oldest of those that are equal. A broken shield protects nothing until a crew repairs it. A shield that was built or moved protects nothing until it is set up.
- **Slag that lands** hurts every exposed crew within its blast, and the pad if the blast reaches it, unless a working shield covers them. A shield that keeps a blast from something loses `blast_damage_per_size` from `shields.json` for each size, once for each piece of slag. The loss is always that of the whole piece, also when a wall took part of the blast, so it never depends on what stands where. Leave that number out and it loses nothing. It then saves everything else it covers from that piece before another shield has to pay. If that is all it has left, it breaks and lets the blast through, unless another shield covers the same place.
- **Crews** are safe only while sheltering at the pad. Being near the pad is not enough. A crew with no health left is down and refuses orders. During any calm, rare metal pays to bring it back to the pad at once, healed. Until then it stays down. If every crew is down during calm and there is not enough to treat one, the first comes back free at once. That also happens when paying for a shield or an upgrade leaves too little, or when enemies put the last crew down. A sheltering crew heals slowly.
- **Walking** is in straight lines over everything, unless `walk_around` is true in `crews.json`. That is off for now. With it, crews go round cliffs and molten slag: they cross between two tiles that share a side only if the heights differ by at most 192 and both are firm ground. They cut a corner only if all four tiles around it can be crossed like that. A crew that could not walk to the pad from its starting place starts on the pad instead. Metal that is there from the start is always within reach, but slag can land where nobody can go. On flat land the rule changes nothing.
- **Fallen slag** holds ordinary and rare metal. As it cools it drops through steps of heat, 3, 2, 1 and then 0 for cold. At each drop, rare metal above what that step allows is lost, and cold slag has none. Crews gather rare metal first. With `metal_beside_rare_percent` above 0 they take some ordinary metal from the same pile along with it, on top: with 100, one metal beside each rare metal. With `scrap_percent` above 0, slag that a shield stops leaves that much of its ordinary metal as **scrap**: a cold heap just outside the shield on the side of the pad, or on another side if no crew can get there or a building stands there. It stays where it is when the shield moves or breaks, and crews gather it like any cold metal. In the snapshot such a pile has `"scrap":true`, and its `size` is 0. With `uncovered` on, a map starts with `first_piles` piles of metal instead of `old_piles`, and slag **uncovers** more as the salvage of a fall begins: as many as `piles_after_fall` says for that fall, each with `old_pile_metal`. The seed picks the places, near slag that landed in this fall, where a crew can get to and not on the outpost, a building or another pile. Such a pile has `"uncovered":true` in the snapshot.
- **People** are off for now. Each crew then has named people. When a crew is hurt, one of them is named, and remembers it. They change no other rule.
- **Fetching** is off for now. With it, a crew can walk to one that is down and carry it home to the pad, more slowly. A crew that is home before calm begins costs `fetched_treatment_cost` from `fetching.json` to treat, instead of the one from `crews.json`. A crew that was brought home never costs more than one that was not. One brought home during calm is not cheaper until the next calm.
- **Metal** pays for repairs, and for memorials while loss is on. Metal and rare metal pay for shields, and each new shield costs more than the last.
- **Scouting** is off for now. With it, only the ground around the pad is seen at the start. Crews see more as they walk, how far depends on the type of region, and ground stays seen. It is in view only while the pad, a crew or a building is near. Metal on unseen ground is not in the snapshot, and nor are landing zones that lie wholly on it. In a gale a zone counts with the whole strip that its slag could land on. The player always knows how much slag is coming and how many zones are hidden. A zone that could harm the pad, a crew, a shield, a building, a belt, a road, a truck, a fighter, a mender, or a machine site or nest that has been found is never hidden. With `stops_for_slag`, a crew on its way stops just outside the danger of a zone that came to light after the player sent it, and waits there. The same order again sends it on, past every zone that is known by then. An order that takes several trips, such as bringing in metal, still stops for a zone that came to light on an earlier one. A crew does not stop for what the warning began with, for slag that a beacon calls, on its way to the shelter or while it carries a crew home. If the place where it stops is in the danger of another zone, it goes to the shelter, as crews do that finish their work. Shields, buildings, memorials and roads go only on ground that has been seen, and a road finds its way over seen ground only.
- **Region stages** are off for now. With them, a region starts in `scout`. The factory among the machine sites holds the region: `clear` begins once the player has found it, and `secure` once it is broken or turned, by whatever means. The other sites may stay. Where there is no factory, as on every slag sea or while machine sites are off, `secure` follows `scout` once enough ground has been seen. Against the hive, `clear` begins once the player has found the First Nest, and `secure` once every nest is gone. In the secure stage the player may call the proving fall, during any calm. Where neither a factory nor the hive held the region, `waves_to_call` waves have to be over first, or all that come before the last fall, if those are fewer. A wave is over once it is beaten or its time has run out. Without `player_calls`, meant for a player's first region, nobody can call it. Falls keep growing, so an early one is smaller. A player who has not called it by the last fall of the region gets it then: `prove_by` says which fall. A region that has no proving fall by the last fall the rules allow is not taken, and the run ends as `not_secured`. That also happens to a region that becomes secure after the calm of that fall, although `prove_by` then names it. If the pad survives the proving fall, `settle` begins with the salvage.
- **Buildings** stand on whole tiles, are paid for at once, and are finished after a while without a crew. They never block a crew's way, and shields may stand over them. Slag hurts a building if its blast reaches any part of it, unless a working shield covers the middle. One with no health left is broken, and stays there until a crew repairs it or the player removes it. Menders repair broken guns too. Slag may land on one, and leaves its metal there.
- **Upgrades:** metal and rare metal pay for parts for a crew, a shield, a drill, a workshop, a gun or a fighter, during any calm. The first part is a plain improvement. After it comes a choice between others, and the one chosen takes the place of the first. Choosing the other later costs its full price again. A crew must be at the pad, and a shield is set up again. A building must be finished and not broken. It is then out of use for as long as it took to build, and keeps its health and its goods. Taking it down gives nothing back for its upgrades. A gun works differently: a crew has to set it up again from the start. A part for the fighters is bought once, at the outpost, and is then for all of them, wherever they are, and for every one that comes later. Of two such parts without a first step, a run can have only one. Where a part changes the full health, what it adds is whole at once, and nothing keeps more than its new full health. The magnet is bought once, at the outpost, and from then on every beacon reaches further. With `bought_at` in its changes, a building of that kind sells it instead, and it is kept even if that building is lost. Where a nest already lets a beacon reach further, only the longer of the two counts. Parts for drills and workshops are offered only while `chains` is on, for guns while `guns` is, and for fighters while `fighters` is. The parts for guns and fighters are off for now. A suit helps against slag, and not against weather.
- **Machine sites** are off for now. Every type of region has a depot, a guard post, a repair bay and a factory left from before, except slag seas. No machines come out of them yet. A crew can break a site in one visit, and gets its metal, or turn it to the player's side in two shorter visits, one for each of two falls. A crew that leaves early has done nothing. As long as the guard post works, sites cannot be turned during calm, and a crew that is still at it stops when calm begins. Slag hits a site only if it comes down within 2 tiles of the middle. A hit ends any site but the factory, whoever holds it, and gives no metal. A blast from further off does nothing to a site, or to a crew inside one that is at least half turned. A shield over a site keeps slag from it, by holding the slag.
- **The beacon** costs ordinary metal, and there is one at a time. As the fall begins it calls the landing zones whose middle is within its reach, nearest first, up to a total forecast size of `hold`. One that no longer fits is left out, and a smaller one further away may still be taken. They come down exactly on the beacon as one piece, or downwind of it in a gale, and that uses it up. No slag is lost: the piece weighs what the others really would have, which can be more or less than forecast, and more than `hold`. Within `beacon_within` of a nest of the hive it calls from further, because the nest pulls too. It can stand anywhere, also over a building or under a shield. If it calls nothing, it stays for the next fall. With scouting on, it stands only on ground that has been seen, and calls only zones the player has been shown.
- **The hive** is off for now. It holds a region instead of machines, never both, with a nest wherever a machine site would be. The nest at the factory's place is the First Nest. A crew breaks a nest second by second, and what it has done stays done when it leaves. Working there hurts the crew. It stops by itself when it is weak, and can be sent back. A nest that nothing has hurt since the last calm heals a little as calm begins. Slag that comes down within `hit_radius` of a nest hurts it, and the nest eats that slag. For slag that a beacon called, `beacon_within` is enough, counted from where the slag comes down, which in a gale is downwind of the beacon. Whoever breaks a nest, its metal stays on the ground as a pile of cold metal, until a crew gathers it. In the salvage, nests also eat hot slag that no crew is cutting, `eats_after_seconds` in.
- **The hive learns** from the last fall alone: what did the most harm to its nests since the last lesson. So far there are three tactics: `breaking`, by crews, `guns`, and `lures`, which is slag that a beacon called onto a nest. A gun shoots by itself at a nest in its reach that the player has found, while no enemy is in reach that it can hit, and does a small part of its usual damage. Slag nobody called teaches it nothing. In calm, a watcher sits where the player can see it. It flies home to the First Nest late in the warning, always straight, and is always home before the fall unless it is stopped. If a crew comes near it on the way, everything it saw is lost. Otherwise the hive learns as the fall begins, and pods with the answer grow beside the First Nest during the next calm. They hatch when that fall is over, unless a crew breaks them first. From then on that tactic does less harm, but never none, and the other one does more. The answer to guns is burrowers, and they hollow out the nests, so `breaking` does more. The answer to `breaking` is thick shells, and they are brittle, so `guns` do more. So a player can teach the hive the wrong lesson. There is one answer at a time, and a new one takes the place of the last. If crews and guns did as much harm, it answers crews. If nothing hurt a nest, if lures did the most, or if the hive has that answer already, no pods grow and the answer stays. If the First Nest is gone, another nest takes its place in all this.
- **Slag walls:** up to eight stand around the pad, one on each side, always at the same distance. Crews raise them during calm and salvage, faster from cold slag lying on that side than from the store. A wall stands between everything inside the ring and a blast from its side: it takes off as much as it has health, and the rest goes on. Shields then keep off that rest. One that loses health for keeping off a blast pays for the whole piece all the same. Walls do nothing about slag that comes down inside the ring. Nor do they save roads or machine sites, which slag harms only where it comes down. Worse, two that face each other across the pad trap its blast if both have more than `most_without_trap` health: it then hits as if it were `trapped_sizes` larger, for each such pair. So a crew stops there by itself, and goes on only if it is ordered again in the same calm or salvage. A crew that goes on and is not done when the next one begins stops there again. Every wall crumbles as calm begins. If a wave of enemies is here as calm begins, also one from an earlier fall, walls crumble once it is beaten, or as the calm ends. Only what was left from the fall crumbles then, and what crews raised in that calm stays. Work on a wall that is at full health already makes more of it last. What is about to crumble traps nothing, so the crews and the snapshot leave it out when they judge a trap. A wall also holds enemies up on its side, as told under waves.
- **Weather** changes how one fall is played. It can be switched off, with `"on": false` in `weather.json`. The player hears of it a whole fall ahead, as the calm of the previous fall begins. It arrives with the warning and lasts to the end of the salvage. Weather never changes how much slag lands, and only a gale and a solar flare change where. With region stages, weather that was forecast for a later fall leaves the snapshot once that fall can no longer come: when the proving fall is called, or when `prove_by` becomes known. `regions` in `weather.json` says which kinds each type of region has, two at most. There are five kinds:
  - `acid_fog`: once a second it hurts every crew that is outside, unless a working shield covers it. The shelter is safe, and heals.
  - `cold_snap`: slag that lands in it cracks. It cools `cools_times_faster` and is gathered `gathered_times_faster`, and stays so for as long as it lies there, also after the weather has passed. Older slag does not change.
  - `dust_storm`: nobody can tell how large the slag is, so every zone is told with the largest size there is. Only slag that a beacon called, from the moment of the call, and slag that a watch mast sees show what they weigh before they land. The real sizes are the same as without dust. Slag that lands in it is covered in dust, and takes `cooling_percent` of the usual time to cool for as long as it lies there.
  - `gale`: slag lands downwind of its zone. All slag of the fall is carried the same way and as far, except that near the edge a whole zone stays on the map. The direction is told with the forecast. How far it is this time is not told, only the `most_drift` it can be, so the first piece to land, or a spot that a watch mast tells, gives the player an idea of the rest. What a beacon called is carried from the beacon in the same way.
  - `solar_flare`: the outpost gives only `outpost_power_percent` of its power, rounded down, from the warning until the next warning, so also through the calm after its fall. Generators give as much as ever. If that is too little for the shields, they lose more, as always when power is short. Slag also lands closer to the middle of its zone: `radius` of each zone is `zone_radius_percent` of the usual one, rounded up. It also stops machines: while the slag of its fall comes down, those of a wave that are not at the pad stand still and hit nothing, and none sets off. Slag, crews and guns hurt them as ever, and they go on as the salvage begins. While power is off there are no flares, and a region that lists them has only its other kind.
- **Goods and belts** need buildings to be on. Deposits lie where the land has its sites, for the goods named in `in_land`, and a rich site holds more. Land without such a site has none. A drill digs goods out of the deposit it stands on, a workshop turns goods into others, and the pad keeps some. Belts carry goods from one building to the next, or to the pad. Only a mortar takes goods without making any. They run from tile to tile along the sides, over the same steps in height as a crew, and round buildings. They may cross, and never block a crew, but nothing can be built on them. A building shares what it makes evenly between the belts that leave it. Slag cuts a belt only with a direct hit, in one place, unless a working shield covers that place. Nothing moves on a cut belt until crews or menders have mended every cut. A building that is broken or not finished stands still and keeps its goods. With scouting on, belts cross only ground that has been seen, and a deposit shows once its place has been seen.
- **Splits** need goods and belts to be on, and are off for now. A new belt can leave a running one on any of its tiles and take the same goods to a second end. A building shares what it makes evenly between all the ends that its belts reach, wherever they split. Each belt carries at most `goods_a_minute`. A building or the pad counts as one end, however many belts reach it, and those belts divide its share. What one end cannot take goes to the others. With `set_belt_first`, one belt from a building comes first instead: it takes all it can carry and its end can take, and the others share the rest evenly. Where several belts reach its end and that is nearly full, they still divide the room there, so it can get less. Slag that cuts the belt at the split or before it stops both ways, and behind it only that one. Taking up a belt leaves the stretch that others still need. It then belongs to the one that is ready first, or to the last of those that are, and a belt that leaves further on takes the rest up to there and leaves that one. So no belt that runs ever stops because another is taken up.
- **Power** needs buildings to be on. The outpost has enough for `outpost_powers` shields, and each generator for `powers` more once it is finished and until it breaks. A shield uses power until it breaks, also while it is being set up. Nothing is refused for lack of power. While more shields use power than there is, every shield loses `short_damage_percent` of what it would lose otherwise.
- **Watch masts** are off for now, and need buildings and rough landing zones. A mast is a building, so its place, price, health, repairs and removal are those of any building. A rough area whose middle is within `reach` of one that is finished and not broken shows its exact zone `exact_seconds` of the mast before the slag lands, so sooner than elsewhere, and also where in it the slag comes down and how large it is. Two masts over one area do no more than one. What a mast has shown stays exact, also if the mast breaks.
- **Questions** wait for an answer during some calms. They are off for now. The only one so far is the audit, a bet: the player stakes metal that some falls in a row pass with no crew down, no shield broken, the pad unhurt, and at least one crew out of the shelter from the start of each fall to its end. A crew on its way to the shelter is still out. If they do, the next shield built needs no rare metal. Turning a question down, or not answering, changes nothing. With region stages, the audit is not offered if the run could end before a later fall in which to use the prize, even without a call. So only the player's own call can cut a running audit short, and that loses the stake.
- **Trucks** are off for now, and need roads. A truck is paid for at once and stands on the pad. A player can own several, and each costs more than the one before. A crew that walks to it drives it from then on, and does all its work as before. A driver is faster than on foot, by `open_speed_percent`, and faster still on roads, by `road_speed_percent`. Neither carrying a crew that is down nor an upgrade of the crew changes how fast it drives. The truck is always where its driver is, and stays where the driver leaves it. Sheltering helps the crew and not the truck. Acid fog does a truck no harm, and its driver is as exposed as on foot. Slag hurts a truck in its blast unless a working shield covers it. One with no health left is broken: its driver gets out and goes on on foot, and nobody can drive it until a crew has repaired it at least a little. A wall weakens a blast for a truck as it does for everything else inside, and a blast that walls trap hits a truck harder too. A driver that goes down leaves the truck too. Enemies leave trucks alone, and hit the driver as they would on foot.
- **Carrying** is off for now. With it, metal counts only once it is at the pad, from the calm before `from_fall` on and until the run ends. Until then it counts at once, and `load` is not in the snapshot. Gathering fills the crew's load, up to `load` of both kinds together, or `truck_load` for a crew that drives. A full load slows a crew on foot to `loaded_speed_percent`, and part of a load by the same part. A driver is not slowed. One order is enough: when its load is full or its pile is empty, a crew goes home with the task `deliver`, unloads, and goes back until the pile is empty. It does not set out again during a fall, or without time to be back before a fall or the end of the run. Then it takes shelter. Any crew that stops on the pad unloads, so `shelter_crew` delivers too, and a full crew that is told to gather unloads first. Any other order takes the load along. Rare metal stops cooling once it is cut, but only what was cut: the rest of the piece goes on cooling. A crew that goes down and a truck that breaks leave the load on the ground as a pile of `size` 0, which does not cool either. A driver that gets out keeps what it can carry on foot, and rare metal before the rest. What is still on the way when the run ends is lost. Metal from a machine site still counts at once.
- **Trucks that fill up** are off for now, as `trucks_fill_up` in `carry.json`. With it, a driver that has emptied its pile and has room left goes on by itself to the closest pile, then to the next, until its truck is full. It goes only to a pile it reaches sooner than the pad, that no other crew works on, and from which it is home before the next fall or the end of the run. It counts calm as the shortest it can be, and if the player ends calm early, it turns back at once if it must. If the pile the player chose held no rare metal when it was sent, it goes to none that has some. At a pile it chose by itself, it heads home in time without an order, and it does not go back there. Any order ends it, also one to take another truck, after which it goes home, and a crew that gets out takes home what it can carry.
- **Vents** are off for now, as `vents` in `salvage.json`, and need `walk_around` and carrying. They are cracks in the ground far from the pad. The seed picks `count` places, from `least_distance` up to `most_distance` by the way crews walk and more than `apart` from each other, and they are the same for the whole run. No building, memorial or belt can lie on them, but a road or a mine can. A map without room for all of them has none, and nor does a slag sea. From `from_fall` on, one of them opens as the salvage of each fall begins. The seed picks which, and the player learns it only then. It holds `rare_metal`, with no ordinary metal beside it. Crews gather there as anywhere else, but neither a hot cutter nor a charge makes that faster, and a crew keeps its charge. As the salvage ends it closes, the last one too, and what nobody took is lost. A crew that worked there takes home what it has, or fills up its truck elsewhere where trucks do that. Crews set out for a vent by themselves, such as after unloading, only if they get there before it closes. An order is always followed. In the snapshot what it holds is a pile with `"vent":true`. With scouting, their tiles are seen from the start.
- **Roads** are off for now, and need `walk_around`. A road is a row of tiles, laid at once and paid for by the tile. A crew that goes from one tile of road to the next is faster there, by `speed_percent`, and takes the quickest way by itself, whether that is a road or not. Slag that reaches the ground cuts the road on tiles whose middle is within `cut_radius_per_size` for each size. A crew crosses a cut at its usual speed, so a road never blocks anyone. Buildings, shields and slag can all be on a road, and take no notice of it.
- **Loss** is off for now, and needs people and buildings. Nobody dies from a first hit. But a crew that went down in an earlier fall and still lies out in the open loses one person when slag hurts it again, at most one in each fall, and never its last. A working shield over it prevents that, and so does a wall that takes the whole blast, or bringing it home. The crew then says goodbye through the next warning and fall, or until the memorial for that fall stands: it heads for shelter by itself as the warning starts, but obeys every order. It stays where it is if it is fetching another crew, if it is in a machine site that is at least half turned, or if the audit would fail because nobody else is outside. `set_shelter_alone` does not change that. A memorial is a choice: it costs metal, takes ground on the grid for good, where nothing else can be built, and needs one crew at work for about a calm. Slag does not hurt it. Going without one costs nothing. Somebody new joins as calm begins after that next fall, or later, once the crew is up or home.
- **Hiring** is off for now. With it, the player can hire more crews during calm, each for more metal and rare metal than the one before. There is no limit but the price and the food. Each hired crew eats `rations_per_crew` as every calm begins, the one hired first before the others. The crews of the start eat nothing and never go hungry. The outpost buys what is missing by itself, as far as the metal goes, unless the player turned that off with `keep_crews_fed`. A crew that gets nothing works at `hungry_work_percent` of its speed, but walks and fights as well as ever. After `hungry_calms` such calms it goes to the shelter and rests there until it eats. Then it is ready at once. Nobody leaves or dies of hunger. A hired crew keeps its id and its name for the run.
- **Levels** of the command center need the switch in `levels.json`. A run starts at level 1. During calm, the player can buy the next level, at the price it has in `prices`. Each one brings a crew at once, and the player picks what it is: a `gatherer` or a `builder`. The crews of the start are neither, except one that went to foreman school. `gather_percent` says how much a specialist gathers in a second, against a crew of the start, and `build_percent` how fast it builds and repairs. Building is repairing the pad, shields, buildings, trucks, menders, belts and roads, raising walls, building memorials, setting up, packing and moving guns, and burying and digging up mines. Faster repairs use metal faster too, so health costs the same. A specialist walks, fights, and works at machine sites and nests like any other crew. A hot cutter and a charge multiply what it gathers, as they do for every crew. These crews eat nothing, and do not change the price of hiring. Levels last for the run. With `goods_discount` in `levels.json`, which has its own switch and is off for now, the player can pay a level partly with goods: `count` of them from the outpost take the place of `metal` of its price. The rare metal stays the same. It never happens by itself, and the order says which price the player pays.
- **The first price** in `chains.json` has its own switch and is off for now. The first building of each of its `kinds` that a run orders costs only `metal`, and every later one the usual price, also if the first was removed or destroyed. Rare metal stays the same. Removing a building gives back a share of what was paid for it.
- **Orders** for supplies are off for now, and need goods and belts. From the calm before `first_fall` on, the player can fill one order in each calm. It takes `count` of the goods from the outpost at once, and brings either `metal` or a relief crew. The relief crew stands at the pad, ready to go, and works like a crew of the start. It eats nothing, has no named people, and counts neither as hired nor as one of a level. It stays for the fall ahead and leaves as the salvage ends. If it is out then, it goes home first, takes no more orders, and brings in what it carries. If it is down, it is gone at once. Nobody pays for it, and the audit does not count what happens to it. `relief_leaves_soon` comes `warn_seconds` before the end of that salvage.
- **Charges** need goods and belts to be on. A crew carries one at a time. During a fall and the salvage, a crew that shelters at the pad picks one up by itself as soon as the pad holds enough of the goods, leaving what guns need for the next wave. Before that the goods stay there, in case the player has other plans for them. With `only_ordered` in `charges.json`, as in the game today, no crew ever takes one by itself. At any time, an order sends a crew for one, to the pad, to a storehouse or to a workshop that makes them. It uses the charge by itself, on the first pile it gathers from that holds enough rare metal, and empties that pile several times as fast, also when it comes back to it, until it blows open another one. Other crews at the same pile do not. Slag that cracked in a cold snap is gathered faster anyway, and so is hot slag by a crew with a hot cutter. A charge multiplies both. Dust changes nothing about charges. A pile that was blown open can still go into a wall. An unused charge stays with the crew, also while it is down.
- **Waves** of enemies march on the pad. The first comes with fall 3, then one with every second fall, and one more with the last stand, which is the last fall. With region stages the last stand is the proving fall, and calling it changes what comes: `wave_forecast` says so again, and `if_called` in the snapshot shows it beforehand. A wave that is here at the call stays until the warning. Each has more enemies than the one before. The player hears of a wave a whole fall ahead: how many come, when, and the way they walk. Some waves come in the calm before their fall. That calm then lasts until the wave is beaten, but no longer than `longest_wait_seconds` past its usual end. Others march through the fall itself, so that slag comes down among them. An enemy walks from the edge of the map to the pad, round cliffs and molten slag. With machine sites, waves come from the factory instead once the player knows of it. Once the factory is broken or turned, by whatever means, waves have half as many enemies, rounded up, and come from the edge again. A wave that was announced before keeps its way, and one that has started keeps its size. On its way it hits the nearest crew in reach that is not in the shelter, or if there is none, the nearest building that is not broken. A machine site keeps no enemy from the crew inside. If the side it comes from has a slag wall, it stops there and hits only the wall until that is down. It never looks for another side. At the pad it stops and hits only that, once a second. If the pad has no health left, the run is lost. A crew with nothing else to do hits the nearest enemy in reach, so to fight, the player sends it there. But in calm and salvage, while an enemy is at the pad, each crew on the pad or close to it that has nothing to do walks to the nearest enemy there and fights it, if `idle_crews_defend` is on and it has at least `defends_from_health`. It never goes further than the edge of the pad. That includes crews in the shelter, which go back to it once the wave is gone or the next warning begins, whatever `set_shelter_alone` says. From the moment an enemy of the wave is at the pad, a crew that the player sends somewhere or to the shelter stays there, until the wave is gone or the next warning begins. In a warning or a fall, none goes by itself. Slag hurts every enemy in its blast, and neither shields nor walls keep it off them. What is left of a wave stays through the next phases, until another wave starts or the run ends. Land that nothing can walk into from the edge, such as the islands of a slag sea, has no waves unless they come from a factory. With scouting on, the player sees an enemy only on ground that is in view, at the pad, at a wall that holds it up or on top of one, while it is close enough to hit a crew or a building that is not broken, or while it is in reach of a gun that is set up, even if a roof covers it. The player also sees a roofback whose roof covers an enemy that is in view. So fog never shortens the reach of a gun, and a gun never shoots at something the player cannot see. An enemy that was in view as a step began to do harm stays so until the next step. The others are not in the snapshot, and nothing is said of what happens to them.
- **Guns** shoot at enemies on the ground, and never at slag. They need buildings and waves. A gun is a building, so its place, price, health, repairs and removal are those of any building. It does not shoot until a crew has worked on it for `setup_seconds`. A crew that stops keeps what is done, and any crew can go on. Then the gun shoots the nearest enemy in reach once a second, unless it is broken. One that the player marked comes first, see Focus fire under trainings. A crew can also move it, which is free: it packs the gun up in as much time as was spent on setting it up, but at least a second, carries it to the new place and sets it up there. The new place is taken once the gun is packed, and not before. From then on the gun counts as standing there, so if the crew is stopped on its way, the gun waits there for any crew to set it up. Of two orders that say different things about one gun, the later counts. But a gun that is set up in full needs no setting up, so until a crew begins to pack it, `set_up_building` is refused and the move goes on. All of this can be done in any phase.
- **Powder for guns** needs goods and belts to be on. As a wave sets off, each gun that is set up and works takes `goods_each` of `goods` from the pad. It then hits with `damage_percent` of its usual damage until that wave is over, also against nests. If there is not enough for all, the guns nearest to the wave's path come first, and the others shoot as usual. In the step in which they ask they come before every charge. Before that, crews that shelter leave it for them, but a crew that is sent for a charge may take it. A gun that is set up, repaired or told to load while the wave is on its way asks then. Each gun asks once in a wave, and one that got nothing asks again only after it was moved. A gun that is moved keeps its powder. `set_gun_powder` says whether a gun may take any, and all may at first. It does not take back what a gun has loaded.
- **Kinds of enemies** besides the marcher are off for now, and need waves. Each has its own switch in `enemies.json`, its own health, speed, reach and damage, and a list of what it `ignores`: `wall`, `fighter`, `crew` or `building`. It neither stops for those nor hits them. A climber also has `climb_seconds`. It gets onto a wall in its way, stands on top that long, and walks on without harming the wall. If the wall falls under it, it walks on at once. A wall does not protect a fighter from it, and a fighter in its reach holds it also on top of a wall. A roofback has a `roof`. Ground guns never shoot at other enemies within its `reach`, and shoot at a roofback only if nothing else is left that they can hit, or if the player marked it. Such a shot does `gun_damage_percent` of its harm. Everything else, such as slag, crews, fighters, rams, mortars and mines, harms everyone under a roof as usual. Faster enemies that come from behind stay under it if they find a place: one behind the other, `keeps_apart` from the roofback and from each other, and at its speed. There are as many places as that leaves within `reach`, the last one at least 8 inside its edge, so four with 125 and 512. Nobody walks slower than the roofback, so two that are closer when they get their places stay closer, and the places of two roofs near each other can overlap. The enemies that set off first choose first, and a place that becomes free goes to the next one. An enemy that finds none walks past at its own speed, and may find one at the next roof. It is covered like the others on its way through. Those ahead never wait for a roof. While something holds the roofback up, those behind it go past at its speed. At the pad its roof drops. From then on it covers nobody, and guns hit it like any other enemy, also if a ram shoves it off the pad. Two roofs cover no better than one. What sets a lobber apart is below. While any is on, the numbers of a wave in `waves.json` say what it is worth in marchers, and so does halving it once the factory is gone. A marcher costs 2 `points`, and a kind with an odd price comes in pairs that walk together. Each kind has its own `gap_seconds` behind the one before it. Other kinds take the place of marchers: as many as `points_percent` of what the wave is worth pays for, but always at least one or one pair. They are spread among the marchers, one of which leads. A wave through the fall is timed by that one, so a faster kind can get to the pad before it, even before the fall begins. A wave has never more than `most_enemies`, so it can be worth less than planned. What is in it follows from the seed and the fall alone. The first wave is all marchers. Each one after it brings one kind that is new in this run, with marchers only, until `most_in_a_run` kinds have come. A kind whose `comes_through_a_fall` is false comes only in waves of the calm, so a wave through the fall brings the next kind that may come in it. When none is left that is new, a wave mixes those that came before, and is all marchers if none of them may come in it. The last stand marches through the fall too, and brings nothing new.
- **Lobbers** throw shells once `lobbers.json` is on too. It is off for now, and then they walk to the pad like marchers. A lobber stops as soon as a working gun, or the middle of the pad, is within `stops_within` in a straight line, which is further than a plain gun reaches. It also stops for a fighter, like any enemy. After `throws_every_seconds` it throws its first shell, and then one each time as long has passed. It aims at the nearest fighter that can shoot or shove it, or else at the nearest crew without work that is close enough to fight it, or else at the nearest wall, then the nearest working gun, then the pad. The last three must be within `stops_within` too. It hits nothing in any other way, and leaves crews at work alone. While a working gun or the pad is that near, the player always sees it. A shell lands `flight_seconds` later on the spot that was shown, and hits only what it was aimed at. It misses if that is gone, in the shelter or more than `hits_within` from the spot. Shells in the air land whatever becomes of the lobber. In a warning and a fall it throws nothing and keeps its shells. If everything it stopped for is gone, it walks on with the shells it has left. Once it has none, it walks back the way it came, and nothing holds it up. Off the map it leaves no wreck. A wave that lost one that way ends with `wave_left` and not with `wave_beaten`, and calm then goes on for `rest_seconds` just the same.
- **Rams** are off for now, and need fighters. Players know them as ram rigs. A ram is a fighter with a plow instead of a gun: it has an id among them, takes the same orders, counts towards the same limit and the price of the next one of either kind, and shelters, mends and leaves a wreck as they do, with a `health` of its own. Every `shove_every_seconds` it shoves the nearest enemy in reach by up to `shove` and takes `damage` off it. It hits harder than a guard rig but reaches less far. At the pad it reaches every enemy that is there. If the middle of a landing zone that the player can see is within `zone_within` of the enemy, that is where it shoves it, but never beyond the middle. It goes by what the player knows: in a gale by the middle of the strip, and by the middle of a rough area only if no exact zone is near enough. It leaves out a zone whose middle is under a working shield, because that holds the slag, and leaves an enemy alone that is there already. Otherwise it shoves the enemy back along its way. If it is still beside its way from an earlier shove, it gets more to walk than it had left, but at most the length of the shove on top. A shove stops before a cliff, molten slag, a wall or the edge of the pad, and the enemy can always walk straight back to where it left its way. It then goes on from there. A climber that is shoved off a wall has to climb it from the start. A lobber that is shoved too far away to throw walks on until it can, and then waits `throws_every_seconds` again before it does. One without shells first walks back to its way, and then off the map. The upgrades for fighters are for guard rigs, and none fits a ram. No ram can shove the same enemy again for `again_after_seconds`. Rams never shove anything else.
- **Storehouses** are off for now, and need goods and belts. A belt can end at one, as at the pad, and none starts there. When it is full, the belt stops. Guns still load only from the pad. Mortars in its `reach` take powder from it, in each step after the crews that pick up a charge. A crew can be sent there for a charge. A crew that shelters at the pad takes one from the nearest storehouse that has enough, if the pad has none to spare and lies within `reach` of the storehouse. A storehouse is a building, so its place, price, health and repairs are those of any building. When it breaks, everything in it is lost, and the powder explodes. The more powder, the more harm: `damage_each` for each piece, within `radius`. That hurts crews and fighters outside a shelter, enemies, shields and other buildings, and cuts belts. It never hurts the pad, a truck or another storehouse, and no shield or wall keeps it off. An empty one does not explode, and nor does one that the player removes, but what was in it is gone.
- **Fighters** need waves. Players know them as guard rigs. They are machines that fight for the player, so that crews can gather, build and repair. Some stand at the pad as a run starts. More are bought with metal, in any phase, up to a limit that counts those on order, and come `ready_seconds` later. With more than one there or on order, the free ones included, the next costs `metal_cost_rise` more for each of the others, and a lost one brings the price down again. An order sends one or several to a place, where they stand a tile apart. They go round cliffs as crews do with `walk_around`, and get nothing from roads. Once a second each shoots the nearest enemy in reach, also on its way. The pad is wider than that, so one that stands at the pad guards all of it: it can hit whatever is at the pad too. An enemy stops for the nearest fighter it can reach and hits it, before it thinks of the pad, a crew or a building. Only a wall comes first. Once the fighter is gone, the enemy walks on. As a warning begins, every fighter goes to the shelter by itself, and once the fall is over it goes back to where the player sent it last. An order in a warning or a fall keeps it out there, or brings it into the shelter if the place is at the pad. Slag hurts a fighter outside, and shields and walls cover it as they do a crew. Anywhere at the pad it mends by itself, for free. With less health than `goes_home_under` it goes home once by itself, and goes back when it has all its health. If the player sends it out again before that, it stays out. With no health left it is gone for good. Its wreck is a pile of metal, and so is that of every enemy. While fighters are on, crews hit enemies for `crew_hits_for_per_second` from `fighters.json` instead of the number in `waves.json`.
- **Mortars** are off for now. They need buildings, waves, goods and belts, but no guns. A mortar is a building that a crew sets up, packs and moves like a gun, with the same orders. Once it is set up, it throws a shell every `shot_every_seconds`, over walls and hills, and each shell takes `goods_each` of `goods`. That comes from the mortar's own store, which only a belt that ends at the mortar fills, up to `holds`. If there is too little in it, all of it comes from the nearest storehouse that has enough and lies within its `reach` of the mortar. A mortar gets nothing from the pad. The belt goes when a crew carries the mortar away, as if the player took it up, and what is in the store stays there. The shell lands `flight_seconds` later and takes `damage` off every enemy within `blast_radius`, seen or not. It harms nothing else. The mortar aims where a shell will hit the most enemies: where one of them will be, or halfway between two if that hits more. It knows that a lobber stands still to throw and walks back without shells, and does not shoot at one that will have left by then. Of equally good places it takes the one nearest to the pad. It counts on walking enemies to go on along their way, on climbers to stop on top of a wall for as long as they do, and on those at the pad, or held up by a wall or a fighter, to stay. It aims at no place nearer than `nearest` or further than `reach`, and only at enemies that the player sees. Unlike a gun, it shows no enemy by itself. It does not shoot at nests. Without enough powder, or while `set_gun_powder` says it may take none, it is silent. In the second case and while it is broken, its belt stands still too. A shell in the air lands even if its mortar is moved, broken or removed.
- **Trainings** are off for now. They are what the governor learns, and last until the run ends. From the calm before `first_card_fall` on, each calm brings a card with up to `choices` of those the governor lacks, drawn from the seed. The lasting upgrade Longer form adds some. The player buys one or none, and the card is gone once the warning begins. A calm that asks a question has no card, so that there is only one new thing to decide. Each costs `metal` and a share of rare metal that grows with each one, and there are no more in a run than `rare_metal` has prices. Some goods at the pad can take the place of the metal, but never of the rare metal. **Rally:** once a fall, from the warning to the end of the salvage, the player can make every crew on foot walk faster for a while. After that they stand still for a moment. It moves nobody by itself, work goes on at its usual speed in both parts, and drivers are left out. **Evacuation drill:** once a fall for each crew, one that slag of the likely size could hurt in a zone that shows exactly leaves by the shortest way, to a place outside every such zone. It goes as late as it can and still be there `spare_seconds` before the slag lands, or at once if there is less time than that. It knows only what the player knows, so the real size can still reach a crew. In a shower it takes every zone for the one with the huge piece, as long as `hidden_size` says that this is still to come. It does not go back by itself. Crews stay that a shield covers, that are in a machine site which is at least half turned, on their way to the shelter or carrying somebody, or that will be out of reach in time anyway. Because it needs landing times, it is on no card unless landing zones start out rough. **Foreman school:** once in the run, one crew of the start becomes a gatherer or a builder, with the numbers of the crews that come with a level. It is on a card only while levels are on. Schooled in the middle of burying or digging up a mine, or of mending a belt, a crew does the whole job at its new pace, counted from when it got there. So what it has done may count for more or less than before. **First aid course:** the first crew that goes down in each fall gets up as the next calm begins, where it lies, with `health_percent` of its full health. A fall counts from one calm to the next. Relief crews don't count, because one that is down leaves as the calm begins. All others need treatment as usual. If every crew is down and there is too little rare metal to treat one, crew 1 still comes back free, and the one with first aid gets up as well. **Focus fire:** the player can mark one enemy they see, at any time and as often as they like. Every ground gun that can hit it shoots at it before any other, and for that its reach is `reach_percent` of its usual one, parts included. Hits do what they always do. A gun that can't hit it shoots at others as usual. Guard rigs, crews and mortars take no notice, and a roof keeps guns off a marked enemy too. One with a roof of its own can be marked, and shots still bounce off it. The training is on a card only while guns and lobbers are on, because lobbers are what guns can't reach otherwise.
- **Lasting upgrades** are off for now. They are the upgrades for Tally, the ship's computer, that a player picks after a run and keeps for every later one. What is kept stands apart from any run: see "Between runs". A run is started with what the player has, and nothing that is picked later changes it. With `grace_period`, the first hit that would take the last of the pad's health leaves it with `health_percent` of its full health instead, and nothing harms it for `spared_seconds`. Hits in that time are still told, with `damage` 0. With `lost_property`, a pile of metal lies far from the pad as the run starts, on ground that a crew can reach. It holds no rare metal. Slag whose blast reaches it destroys it, unless a shield covers it, and what is left of it goes away as the salvage of fall `gone_after_fall` ends. With `longer_form`, training cards have more choices. With `handover_notes`, a run begins with trainings that the last run had, at no cost. They count towards the most it can have, so the first one bought costs as much as a later one. Neither does anything while trainings are off. The player may also have chosen a `danger`. Each step of it makes every wave `waves_percent` stronger, and slag holds `rare_metal_percent` more rare metal. Every `steps_for_slag` steps, each fall brings one slag more, as long as its zones can hold it. A stronger wave has more enemies, and with other kinds in `enemies.json` it is worth more. Its enemies are no tougher. Everything is rounded to the nearest whole number, so in a small wave the first step may not show.
- **Menders** are off for now. They are small drones that mend one kind of thing by themselves: cuts in belts, guns or slag walls. The player picks the kind when buying one, and can change it at any time. One is bought with metal, in any phase, up to a limit that counts those on order, and comes `ready_seconds` later. A mender is no crew: it takes no other order, fights nothing, and machines leave it alone. It flies in a straight line over any ground to the nearest damaged thing of its kind, leaving out what a crew or another mender mends already or is on its way to. It pays what a crew pays, and needs `seconds_per_crew_second` seconds for what a crew does in one. It never takes metal out of the store that would leave less than `metal_floor`. Then it waits where it is, and goes on once there is enough. It works after the crews in each step, so they get the last of the metal. It mends a wall only in calm and salvage, and only one that still stands. Like a crew, it takes cold slag for that first, and stops short of a trap. It never mends shields, the pad, or a building that is no gun, and it raises, builds and sets up nothing. With `shelters_from_slag` it goes to the shelter as a warning begins and comes out once the fall is over. Slag hurts one that is outside, and shields and walls cover it as they do a crew. At home it gets its health back at once. With no health left it comes down and lies there, or at the pad if no crew can walk to the place. Once a crew has given it all its health, at the speed and price of other repairs, it flies again, and other crews that were sent to repair it stop.
- **The run ends** when the pad has no health left, or after the salvage of the last fall, which is the proving fall if there are region stages. That salvage waits for a wave as calm does. Nothing changes after that, not even `step`.

## Commands in

```json
{"step":0,"type":"move_crew","crew":9,"x":1,"y":1}
{"step":250,"type":"gather","crew":2,"pile":8}
{"step":1600,"type":"shelter_crew","crew":3}
{"step":1600,"type":"move_shield","shield":1,"x":8620,"y":8120}
{"step":2100,"type":"repair_shield","crew":2,"shield":1}
{"step":5700,"type":"treat_crew","crew":1}
{"step":5750,"type":"repair_pad","crew":1}
{"step":0,"type":"call_proving_fall"}
{"step":7812,"type":"build_shield","x":7920,"y":8420}
{"step":120,"type":"place_building","kind":"shed","x":6900,"y":7900}
{"step":610,"type":"repair_building","crew":1,"building":1}
{"step":690,"type":"remove_building","building":1}
{"step":1300,"type":"place_memorial","memorial":1,"x":7400,"y":8320}
{"step":1300,"type":"build_memorial","crew":1,"memorial":1}
{"step":0,"type":"fit_upgrade","upgrade":"wide_dome","id":1}
{"step":200,"type":"hire_crew"}
{"step":2110,"type":"buy_rations","amount":1}
{"step":200,"type":"keep_crews_fed","on":false}
{"step":400,"type":"buy_level","specialist":"builder"}
{"step":20,"type":"fill_supply_order","reward":"metal"}
{"step":800,"type":"fetch_crew","crew":3,"other":1}
{"step":50,"type":"break_site","crew":3,"site":3}
{"step":60,"type":"turn_site","crew":1,"site":4}
{"step":91,"type":"place_beacon","x":200,"y":300}
{"step":130,"type":"lay_belt","from":1,"to":2,"bend_x":10000,"bend_y":9900}
{"step":1305,"type":"repair_belt","crew":1,"belt":2}
{"step":1390,"type":"remove_belt","belt":1}
{"step":180,"type":"split_belt","belt":1,"x":10100,"y":9700,"to":3}
{"step":300,"type":"set_belt_first","belt":2,"on":true}
{"step":411,"type":"set_up_building","crew":1,"building":1}
{"step":611,"type":"set_gun_powder","building":5,"on":false}
{"step":300,"type":"move_building","crew":3,"building":1,"x":4352,"y":9728}
{"step":130,"type":"raise_wall","crew":1,"side":3}
{"step":710,"type":"answer_question","question":"audit","answer":"stake"}
{"step":140,"type":"lay_road","x":8320,"y":8320,"to_x":5760,"to_y":8000}
{"step":405,"type":"repair_road","crew":3,"x":7300,"y":8300}
{"step":40,"type":"break_nest","crew":1,"nest":5}
{"step":410,"type":"break_pods","crew":2}
{"step":130,"type":"place_blueprint","x":9984,"y":7936,"blueprint":{"buildings":[{"kind":"sulphur_drill","x":512,"y":0},{"kind":"powder_workshop","x":-512,"y":0}],"belts":[{"from":0,"to":1},{"from":1,"to":null}]}}
{"step":900,"type":"set_shelter_alone","on":false}
{"step":1350,"type":"finish_run"}
{"step":130,"type":"build_truck"}
{"step":132,"type":"take_truck","crew":1,"truck":1}
{"step":230,"type":"leave_truck","crew":2}
{"step":400,"type":"repair_truck","crew":1,"truck":1}
{"step":200,"type":"fetch_charge","crew":3,"building":2}
{"step":250,"type":"buy_fighter"}
{"step":150,"type":"send_fighters","fighters":[1],"x":12036,"y":4224}
{"step":570,"type":"buy_ram"}
{"step":380,"type":"train","training":"evacuation_drill","pay":"metal"}
{"step":1040,"type":"rally"}
{"step":140,"type":"buy_mender","job":"belts"}
{"step":1785,"type":"set_mender_job","mender":1,"job":"walls"}
{"step":1496,"type":"repair_mender","crew":3,"mender":1}
{"step":400,"type":"lay_mine","crew":2,"x":7300,"y":7050}
{"step":760,"type":"dig_up_mine","crew":1,"mine":2}
{"step":390,"type":"school_crew","crew":1,"specialist":"gatherer"}
{"step":885,"type":"mark_enemy","enemy":5}
```

- `step` is the step the simulation is on now, from the snapshot.
- A command takes effect at once and returns its events straight away, even while paused.
- Every command returns at least one event. One that is not allowed, or cannot be read, returns `order_refused` and changes nothing.
- An order to a crew that is already in the right place returns `crew_ordered` and then `crew_arrived` at once.
- Giving a crew the order it already has is safe. It does not start again.
- A replay is the seed, the rules file and the commands in order.

| Type | Fields | What it does |
| --- | --- | --- |
| `move_crew` | `crew`, `x`, `y` | Sends a crew to a position. |
| `shelter_crew` | `crew` | Sends a crew to shelter at the pad. |
| `treat_crew` | `crew` | Pays to bring back a crew that is down. Allowed only during calm. |
| `fetch_crew` | `crew`, `other` | Only while fetching is on. Sends `crew` to `other`, which is down, and then home with it. If `crew` gets another order on the way back, it puts `other` down where they are. |
| `place_memorial` | `memorial`, `x`, `y` | Only while loss is on. Gives a memorial its place and pays for it. It goes on the whole tiles whose middle is nearest, by the same rules as a building, and stays there. |
| `build_memorial` | `crew`, `memorial` | Only while loss is on. Sends a crew to build a memorial that has a place. If the crew is called away, what is done stays done. |
| `hire_crew` | none | Only while hiring is on, like the next two, and only during calm. The new crew stands at the pad, ready to go. |
| `buy_rations` | `amount` | Only during calm. Crews that went without this calm eat at once. |
| `keep_crews_fed` | `on` | Whether the outpost buys missing rations as each calm begins. Allowed at any time, and on as a run starts. |
| `buy_level` | `specialist` | Only while levels are on, and only during calm. `specialist` is `gatherer` or `builder`. The new crew stands at the pad, ready to go. `pay` may say `goods`, as in `train`, while goods can pay for part of a level. Without it, or with `metal`, the whole price is in metal. |
| `gather` | `crew`, `pile` | Sends a crew to gather a pile until it is empty. |
| `repair_pad` | `crew` | Sends a crew to repair the pad. It is not sheltered while it works. |
| `repair_shield` | `crew`, `shield` | Sends a crew to repair a shield. It follows if the shield moves. |
| `build_shield` | `x`, `y` | Pays for a new shield and starts setting it up. No crew is needed. |
| `move_shield` | `shield`, `x`, `y` | Moves a shield and starts setting it up again. An order to where it already stands changes nothing and returns the same `shield_placed`. |
| `call_proving_fall` | none | Makes the coming fall the last one. Allowed only during calm, in the secure stage. Once there is a proving fall, the order changes nothing and returns `proving_fall_called` again, with `reason` `order`. |
| `fill_supply_order` | `reward` | Only while orders are on, and only during calm, once for each fall. `reward` is `metal` or `relief_crew`. It takes the goods from the outpost. |
| `place_building` | `kind`, `x`, `y` | Pays for a building and starts it. `x` and `y` are where its middle should be, and it goes on the nearest whole tiles. A drill moves onto the deposit under those tiles, the most level free way that covers it, and is never refused for `too_steep`. |
| `repair_building` | `crew`, `building` | Sends a crew to repair a building, at the same speed and price as other repairs. |
| `remove_building` | `building` | Takes a building down. It gives back `refund_percent` of its ordinary metal, and less if it is damaged. Rare metal never comes back, because what is left of it is the score. A crew that was repairing it stops. Its belts go with it, and so do the goods inside. |
| `fit_upgrade` | `upgrade`, `id` | Pays for a part and fits it to the crew, shield, building or fighter with that id. The part says which of them it is for. For the magnet, `id` is 0, or the building that sells it if it has a `kind`. For a part for the fighters, `id` is 0, and any other is refused with `no_such_fighter`. A crew that is walking keeps its order. |
| `break_site` | `crew`, `site` | Sends a crew to break a machine site, for good. The crew brings back its metal. |
| `turn_site` | `crew`, `site` | Sends a crew to turn a machine site to the player's side. It takes a visit in each of two falls. |
| `break_nest` | `crew`, `nest` | Sends a crew to break a nest of the hive. Its metal then lies there as a pile, which takes another order to gather. |
| `break_pods` | `crew` | Sends a crew to break the pods that grow. |
| `place_beacon` | `x`, `y` | Pays for a beacon, or moves the one that stands, which is free. Allowed during calm and warning. |
| `lay_belt` | `from`, `to`, and both or neither of `bend_x`, `bend_y` | Pays for a belt between two buildings. `to` is `null` for the landing pad. It takes a short route, through the bend if there is one. Allowed only in the calm and the warning, unless `wait_and_move` is on: see [Belts that wait and move](#belts-that-wait-and-move). |
| `split_belt` | `belt`, `x`, `y`, `to`, and both or neither of `bend_x`, `bend_y` | Only while splits are on. Pays for a belt that leaves this one at its tile nearest to `x`, `y` and goes to `to`, like `lay_belt`, and for the split. Taking that belt up pays both back, each at `refund_percent`. A belt that is cut or not finished can be split too. Refused with `no_route` if the belt joins buildings that touch, because it has no tiles. |
| `set_belt_first` | `belt`, `on` | Only while splits are on, at any time. Lets this belt come before all others from the same building, or puts it back among them. Only one can be first, so the one before it no longer is. |
| `repair_belt` | `crew`, `belt` | Sends a crew to mend every cut in a belt, the nearest first. |
| `remove_belt` | `belt` | Takes a belt up and gives back `refund_percent` of its metal, or nothing if it is cut, or all of it while the belt still waits for the calm. Where others leave it, the stretch that they need stays and is not paid back, and a cut there does not count. |
| `set_up_building` | `crew`, `building` | Sends a crew to set up a gun or a mortar, or to go on with it. Refused with `already_set_up` if there is nothing to do, also for any other building. |
| `set_gun_powder` | `building`, `on` | Whether a gun may load with powder, or a mortar may take it for its shells. Allowed at any time. Refused with `wrong_goods` for any other building. |
| `move_building` | `crew`, `building`, `x`, `y` | Sends a crew to pack up a gun or a mortar, take it there and set it up. Refused with `cannot_move` for any other building, and for the same reasons as `place_building`, apart from the price. |
| `raise_wall` | `crew`, `side` | Sends a crew to raise the wall on this side, from 0 to 7. Allowed during calm and salvage. The crew stops with `would_trap` if more would trap blasts with the wall across the pad. The same order again, in the same calm or salvage, goes on to full health. |
| `answer_question` | `question`, `answer` | Answers the question that is open. `question` is `audit`. `answer` is `stake` to take the bet, or `neither` to turn it down. |
| `lay_road` | `x`, `y`, `to_x`, `to_y`, and optionally `bend_x`, `bend_y` | Pays for a road from one place to the other, through the bend if there is one, and lays it. It takes the shortest way a crew could walk. Tiles that have a road already, cut or not, cost nothing and stay as they are, and nor does it cover the pad. |
| `repair_road` | `crew`, `x`, `y` | Sends a crew to mend the cut tile at this place. It then goes on by itself to other cut tiles close by, up to the width of the largest crater, so one order mends one gap. It mends a tile a second, for `repair_metal_per_tile` each. |
| `place_blueprint` | `x`, `y`, `blueprint` | Only while blueprints are on. Pays for a group of buildings and belts at once, or refuses it and places nothing. See [Blueprints](#blueprints). |
| `set_shelter_alone` | `on` | The player's setting for whether crews with no work go to the shelter by themselves, as a warning begins and as soon as they finish during a warning or a fall. It counts from then on, and changes nothing for a crew that is already on its way to the shelter. The choice is in the save, so send the player's setting after every load too, on or off. A run starts with `shelter_after_work` from `crews.json`. |
| `finish_run` | | Ends the run right away, with the same `run_ended` as when it runs out. Allowed only while `can_finish` is in the snapshot, and refused with `not_now` otherwise. |
| `build_truck` | | Pays for a truck, which stands on the pad at once. Each costs `metal_cost_rise` more than the one before, and all cost the same `rare_metal_cost`. There is no limit. |
| `take_truck` | `crew`, `truck` | Sends a crew to a truck that nobody drives. It is the driver when it gets there. A crew that was gathering then goes back to its pile, or takes home what it has if the pile is gone. Without time to go back it takes shelter, and a crew without such work stands idle. If it drove another truck, it leaves that one there. |
| `leave_truck` | `crew` | The driver gets out where it is, and goes on with its task on foot. |
| `repair_truck` | `crew`, `truck` | Sends a crew to repair a truck, at the same speed and price as other repairs. If somebody drives the truck, only the driver can. |
| `fetch_charge` | `crew`, `building` | Sends a crew for a charge to a workshop, to a storehouse that keeps them, or to the pad for `null`. It waits there, not sheltered, until there is enough for one, and gets it before crews that only shelter. A workshop hands out none while it is broken, or out of use for an upgrade. While it waits it does not hit enemies. A belt takes goods away from a workshop as fast as they are made, so while one runs from there to the pad, the pad is the better place to send a crew. |
| `buy_fighter` | none | Pays for a fighter. Allowed at any time. |
| `buy_ram` | none | Pays for a ram. Allowed at any time. It comes after `ready_seconds` from `fighters.json`, and `send_fighters` sends it too. |
| `send_fighters` | `fighters`, `x`, `y` | Sends all of these there, listed by id. The first stands right there, and each of the others a tile further on. One that cannot get to its own place goes to the first one's. During a warning or a fall, a place at the pad means the shelter. If one of them cannot go, the order is refused for all. |
| `train` | `training`, `pay` | Buys a training from the card. Only in calm, and only while that calm has a card. `pay` is `metal`, or `goods` for the goods that can take the place of the metal. The rare metal is paid either way. |
| `rally` | none | Calls a rally. It needs that training, and is allowed once a fall, from the warning to the end of the salvage. |
| `buy_mender` | `job` | Pays for a mender. `job` is `belts`, `guns` or `walls`. Allowed at any time. |
| `set_mender_job` | `mender`, `job` | Gives a mender another kind of thing to mend, or calls it home for `null`. It leaves what it does now. Also allowed while it is down, for when it flies again. |
| `repair_mender` | `crew`, `mender` | Sends a crew to repair a mender that lies on the ground. |
| `lay_mine` | `crew`, `x`, `y` | Sends a crew to bury a mine on the way of a wave that is here or has been announced. It goes to the nearest place on that way, which `crew_ordered` names, if `x` and `y` are at most `path_reach` from it. Allowed in every phase, also while the wave walks. The price is paid once the mine lies there. A crew on its way to bury one counts towards `most`, and needs its own share of the goods. |
| `dig_up_mine` | `crew`, `mine` | Sends a crew to dig up a mine, which gives back its price. |
| `school_crew` | `crew`, `specialist` | Sends a crew of the start to foreman school, for good. It needs that training, and works once a run, at any time. `specialist` is `gatherer` or `builder`. |
| `mark_enemy` | `enemy` | Marks an enemy in view for the guns, in place of the one before. `null` takes the mark away. It needs Focus fire, and is allowed in every phase. |

A new order to a crew replaces the old one.

## Events out

Events come oldest first. Each has the `step` it happened on and a `type`. Every event that happens somewhere has `x` and `y`, for placing an effect.

```json
{"step":0,"type":"order_refused","reason":"no_such_crew"}
{"step":0,"type":"crew_ordered","crew":1,"task":"move","x":16383,"y":0}
{"step":330,"type":"crew_arrived","crew":2,"task":"gather","x":8005,"y":10576}
{"step":340,"type":"metal_gathered","crew":2,"pile":8,"x":8005,"y":10576,"metal":1,"rare_metal":0}
{"step":730,"type":"crew_finished","crew":2,"reason":"pile_empty","x":8005,"y":10576}
{"step":100,"type":"crew_seeks_shelter","crew":1,"x":8320,"y":8320}
{"step":900,"type":"shelter_alone_set","on":false}
{"step":1500,"type":"phase_started","phase":"warning","fall":1,"ends_at_step":1950}
{"step":261,"type":"zone_exact","zone":3,"x":8292,"y":10122,"radius":768,"likely_size":2,"blast_radius":1024,"lands_at_step":361}
{"step":261,"type":"crew_in_zone","crew":2,"zone":3,"x":8100,"y":9800,"lands_at_step":361}
{"step":1750,"type":"fall_announced","fall":2,"kind":"hammer","total_size":10,"pieces":3,"then":"shower"}
{"step":356,"type":"scrap_left","shield":1,"pile":11,"x":9472,"y":8320,"metal":6}
{"step":600,"type":"metal_uncovered","pile":12,"x":7212,"y":6328,"metal":40}
{"step":500,"type":"vents_stir","rare_metal":30}
{"step":800,"type":"vent_opened","pile":20,"x":6919,"y":11869,"rare_metal":30,"closes_at_step":1000}
{"step":1000,"type":"vent_closed","pile":20,"x":6919,"y":11869,"rare_metal_lost":20}
{"step":1500,"type":"zone_forecast","zone":1,"x":8815,"y":9526,"radius":768,"likely_size":3,"blast_radius":1536}
{"step":1600,"type":"shield_placed","shield":1,"x":8620,"y":8120,"ready_at_step":1750}
{"step":1750,"type":"shield_ready","shield":1,"x":8620,"y":8120}
{"step":1970,"type":"slag_landed","zone":3,"pile":11,"x":9748,"y":8574,"size":2}
{"step":1970,"type":"pad_saved","shield":1,"zone":3,"x":8320,"y":8320,"size":2}
{"step":2015,"type":"shield_held","shield":1,"zone":2,"x":8586,"y":8090,"size":2,"damage":60,"health":30}
{"step":2170,"type":"slag_cooled","pile":11,"x":9748,"y":8574,"heat":2,"rare_metal":12,"rare_metal_lost":6}
{"step":448,"type":"shield_took_blast","shield":1,"zone":2,"x":8000,"y":8500,"size":2,"damage":30,"health":60}
{"step":2261,"type":"shield_repaired","shield":1,"crew":2,"x":8620,"y":8120,"health":32}
{"step":4867,"type":"crew_hurt","crew":1,"zone":3,"x":9072,"y":10384,"size":3,"damage":100,"health":0,"cover":"none","shield":null}
{"step":4867,"type":"crew_saved","crew":2,"reason":"shield","shield":1,"zone":3,"x":9143,"y":8331,"size":3}
{"step":4908,"type":"shield_failed","shield":1,"zone":2,"x":9565,"y":7914,"size":2,"damage":34}
{"step":4908,"type":"pad_damaged","zone":2,"x":8320,"y":8320,"size":2,"damage":30,"health":120,"cover":"failed","shield":1}
{"step":5700,"type":"crew_awaits_treatment","crew":1,"x":9072,"y":10384,"rare_metal_cost":5}
{"step":5700,"type":"crew_recovered","crew":1,"x":8320,"y":8320,"rare_metal_paid":5}
{"step":5760,"type":"pad_repaired","crew":1,"x":8320,"y":8320,"health":122}
{"step":0,"type":"upgrade_fitted","upgrade":"tuned_dome","on":"shield","id":1,"x":8320,"y":8320,"metal":0,"rare_metal":0,"ready_at_step":150}
{"step":30,"type":"pile_found","pile":1,"x":9457,"y":5899,"size":0,"metal":40,"rare_metal":0,"heat":0}
{"step":1295,"type":"slag_landed_unseen","zone":5}
{"step":1,"type":"stage_started","stage":"secure","fall":1}
{"step":50,"type":"proving_fall_called","fall":1,"reason":"order"}
{"step":200,"type":"weather_forecast","weather":"acid_fog","fall":3}
{"step":440,"type":"weather_started","weather":"acid_fog","fall":3}
{"step":450,"type":"fog_hurt_crew","crew":1,"x":8320,"y":8320,"damage":3,"health":97}
{"step":510,"type":"fog_endangers_crew","crew":1,"x":7370,"y":7370,"seconds_left":30}
{"step":600,"type":"weather_ended","weather":"acid_fog","fall":3}
{"step":543,"type":"outpost_spared","x":8320,"y":8320,"health":10,"until_step":573}
{"step":250,"type":"largest_zone_checked","zone":4,"x":7863,"y":7011,"radius":768,"likely_size":3,"blast_radius":3,"lands_at_step":415,"by_check":{"spot":{"x":7412,"y":7579},"slag":{"size":3,"blast_radius":3,"rare_metal":32}}}
{"step":61,"type":"lost_property_found","crew":1,"pile":11,"x":14981,"y":6638}
{"step":1400,"type":"lost_property_expired","pile":11,"x":14981,"y":6638,"metal":60}
{"step":382,"type":"lost_property_destroyed","zone":1,"pile":11,"x":14981,"y":6638,"metal":43}
{"step":8550,"type":"run_ended","outcome":"survived","fall":3,"rare_metal":7,"rare_metal_gathered":22}
{"step":120,"type":"building_placed","building":1,"kind":"shed","x":6784,"y":7808,"ready_at_step":170}
{"step":170,"type":"building_ready","building":1,"x":6784,"y":7808}
{"step":568,"type":"building_damaged","building":1,"zone":1,"x":6784,"y":7808,"size":3,"damage":60,"health":0,"cover":"none","shield":null}
{"step":568,"type":"building_saved","building":2,"shield":1,"zone":1,"x":7552,"y":8064,"size":3}
{"step":645,"type":"building_repaired","building":1,"crew":1,"x":6784,"y":7808,"health":6}
{"step":690,"type":"building_removed","building":1,"x":6784,"y":7808,"metal":2}
{"step":49,"type":"site_found","site":4,"kind":"guard_post","x":3456,"y":7040}
{"step":90,"type":"site_worked","site":4,"crew":1,"x":3456,"y":7040,"task":"break_site","seconds_left":5}
{"step":300,"type":"site_half_turned","site":5,"kind":"repair_bay","crew":2,"x":8064,"y":7808}
{"step":1040,"type":"site_turned","site":5,"kind":"repair_bay","crew":2,"x":8064,"y":7808}
{"step":457,"type":"site_damaged","site":5,"zone":1,"x":8064,"y":7808,"size":1,"damage":2,"health":98}
{"step":140,"type":"site_broken","site":4,"kind":"guard_post","crew":1,"zone":null,"x":3456,"y":7040,"metal":40,"rare_metal":0}
{"step":341,"type":"person_hurt","person":9,"crew":3,"zone":2,"x":9088,"y":8320,"down":false}
{"step":833,"type":"crew_lifted","crew":3,"other":1,"x":7552,"y":8320}
{"step":980,"type":"crew_put_down","crew":3,"other":2,"x":8320,"y":7782}
{"step":873,"type":"crew_brought_home","crew":3,"other":1,"x":8320,"y":8320,"treatment_cost":1}
{"step":91,"type":"beacon_placed","x":200,"y":300,"metal_paid":5}
{"step":300,"type":"beacon_unanswered","x":200,"y":300}
{"step":1000,"type":"beacon_answered","x":8033,"y":7750,"zone":3,"zones":[3,4],"size":5,"blast_radius":2560}
{"step":1278,"type":"beacon_destroyed","x":8033,"y":7750,"zone":3}
{"step":1376,"type":"belt_mended","belt":2,"crew":1,"x":9088,"y":8064,"cuts":0}
{"step":130,"type":"belt_laid","belt":1,"from":1,"to":2,"goods":"sulphur","x":10112,"y":9856,"metal":9,"ready_at_step":173}
{"step":620,"type":"belt_moved","belt":3,"x":9088,"y":8064,"metal":0,"refund":10,"ready_at_step":703}
{"step":133,"type":"belt_ready","belt":2,"x":9088,"y":8064}
{"step":780,"type":"deposit_empty","building":1,"x":10496,"y":7936,"goods":"sulphur"}
{"step":1146,"type":"belt_cut","belt":1,"zone":4,"x":10624,"y":8320,"size":3}
{"step":1390,"type":"belt_removed","belt":1,"x":10112,"y":9856,"metal":0}
{"step":300,"type":"belt_first_set","belt":2,"on":true}
{"step":185,"type":"belt_passed_by","belt":2,"x":9600,"y":9600,"why":"out_of_use"}
{"step":850,"type":"fall_leans","side":4}
{"step":256,"type":"wall_raised","side":7,"crew":2,"x":8863,"y":7777,"health":12,"metal":2,"pile":null}
{"step":1419,"type":"wall_held","side":4,"zone":4,"x":7552,"y":8320,"size":2,"damage":30,"health":30}
{"step":527,"type":"wall_fell","side":3,"zone":1,"x":7777,"y":8863,"size":2,"damage":20,"passed_percent":34}
{"step":520,"type":"wall_struck","side":5,"enemy":2,"x":4961,"y":9057,"damage":5,"health":55}
{"step":850,"type":"wall_crumbled","side":7,"x":8863,"y":7777,"damage":40,"health":20}
{"step":1545,"type":"blast_trapped","zone":1,"x":8045,"y":7800,"size":1,"hits_as_size":3,"sides":[3,7]}
{"step":1400,"type":"question_asked","question":"audit","ends_at_step":1500}
{"step":1410,"type":"question_answered","question":"audit","answer":"stake","metal_paid":20}
{"step":1500,"type":"question_lapsed","question":"audit"}
{"step":1700,"type":"audit_failed","reason":"nobody_outside","crew":null,"shield":null}
{"step":2000,"type":"audit_passed"}
{"step":360,"type":"power_short","supply":1,"needed":2}
{"step":620,"type":"power_back","supply":2,"needed":2}
{"step":140,"type":"road_laid","x":8320,"y":8320,"to_x":5760,"to_y":8000,"tiles":[2077,2076,2011,2010,2009,2008,2007,2006],"metal":16}
{"step":384,"type":"road_cut","zone":1,"x":7386,"y":8066,"size":3,"tiles":[2010,2011,2076,2077]}
{"step":462,"type":"road_repaired","crew":3,"x":7296,"y":8320,"tile":2076,"metal":1}
{"step":763,"type":"person_died","person":1,"crew":1,"given_name":31,"family_name":17,"zone":3,"x":7552,"y":8320,"size":1,"cover":"none","shield":null}
{"step":1650,"type":"person_joined","person":10,"crew":1,"x":7424,"y":8448}
{"step":1200,"type":"crew_grieves","crew":1,"person":1,"reason":"shelters","x":8320,"y":8320}
{"step":1300,"type":"memorial_placed","memorial":1,"x":7424,"y":8448,"metal":5}
{"step":1352,"type":"memorial_built","memorial":1,"crew":1,"x":7424,"y":8448}
{"step":130,"type":"truck_built","truck":1,"x":8320,"y":8320,"metal":5}
{"step":154,"type":"truck_taken","truck":2,"crew":2,"x":8320,"y":8320,"back_to_pile":null}
{"step":230,"type":"truck_left","truck":2,"crew":2,"x":8320,"y":8320}
{"step":384,"type":"truck_damaged","truck":1,"zone":1,"x":7300,"y":8200,"size":3,"damage":45,"health":15,"cover":"none","shield":null}
{"step":384,"type":"truck_saved","truck":2,"shield":1,"zone":1,"x":8320,"y":8320,"size":3}
{"step":410,"type":"truck_repaired","truck":1,"crew":1,"x":7300,"y":8200,"health":17}
{"step":27,"type":"nest_found","nest":5,"first":false,"x":8064,"y":7808}
{"step":50,"type":"nest_worked","nest":5,"crew":1,"x":8064,"y":7808,"health":270}
{"step":50,"type":"hive_hurt_crew","crew":1,"x":8064,"y":7808,"damage":2,"health":98}
{"step":1750,"type":"hive_crew_waits","crew":3,"x":8943,"y":4113,"back_in_time":false}
{"step":250,"type":"hive_learned","shares":[{"tactic":"breaking","percent":100}]}
{"step":340,"type":"nest_ate","nest":null,"pile":12,"x":4275,"y":9174,"size":2}
{"step":400,"type":"hive_growing","tactic":"breaking","hatches_after_fall":2}
{"step":1600,"type":"hive_grows_nothing","tactic":"lures","answered":false}
{"step":428,"type":"hive_pods_worked","crew":2,"x":9088,"y":4736,"health":15}
{"step":438,"type":"hive_pods_broken","crew":2,"x":9088,"y":4736}
{"step":800,"type":"nest_healed","nest":5,"x":8064,"y":7808,"health":140}
{"step":1050,"type":"hive_saw_nothing"}
{"step":1095,"type":"nest_hit_by_slag","nest":5,"zone":1,"x":8064,"y":7808,"size":9,"called":true,"health":0}
{"step":1100,"type":"hive_hatched","tactic":"breaking"}
{"step":1826,"type":"hive_watcher_stopped","crew":3,"x":8798,"y":4258}
{"step":1828,"type":"hive_watcher_stopped","crew":2,"x":8943,"y":4113}
{"step":480,"type":"nest_shot","nest":6,"building":1,"x":12288,"y":8704,"nest_x":13440,"nest_y":8576,"health":840}
{"step":1095,"type":"nest_broken","nest":5,"crew":null,"zone":1,"building":null,"x":8064,"y":7808,"pile":22,"metal":40,"rare_metal":0}
{"step":380,"type":"charge_taken","crew":2,"building":null,"x":8320,"y":8320}
{"step":767,"type":"charge_used","crew":2,"pile":11,"x":2489,"y":8300}
{"step":200,"type":"wave_started","fall":2,"timing":"in_calm","kind":"marcher","count":3,"x":128,"y":5248,"sets_off_at_step":210}
{"step":97,"type":"waves_weakened"}
{"step":200,"type":"wave_forecast","fall":3,"last_stand":true,"timing":"through_the_fall","kind":"marcher","count":6,"x":16256,"y":7040}
{"step":210,"type":"enemy_appeared","enemy":1,"kind":"marcher","x":128,"y":5248}
{"step":263,"type":"enemy_reached_pad","enemy":1,"x":5071,"y":9250}
{"step":1474,"type":"enemy_climbs","enemy":5,"side":5,"x":4905,"y":9076}
{"step":1529,"type":"roof_dropped","enemy":5,"x":5041,"y":9194}
{"step":1500,"type":"shot_bounced","enemy":5,"building":1,"x":3294,"y":7667}
{"step":263,"type":"crew_defends","crew":3,"enemy":1,"x":5071,"y":9250}
{"step":270,"type":"enemy_hit_pad","enemy":1,"x":5071,"y":9250,"damage":1,"health":999}
{"step":260,"type":"enemy_hit_crew","enemy":1,"crew":1,"x":4838,"y":9062,"damage":10,"health":90}
{"step":260,"type":"enemy_hurt","enemy":1,"crew":1,"zone":null,"building":null,"x":4791,"y":9023,"damage":10,"health":50}
{"step":290,"type":"enemy_wrecked","enemy":1,"kind":"marcher","crew":2,"zone":null,"building":null,"x":5071,"y":9250}
{"step":320,"type":"wave_beaten","fall":2,"count":3,"wrecked_by_slag":0}
{"step":830,"type":"wave_left","fall":3,"left":6}
{"step":850,"type":"carrying_started"}
{"step":934,"type":"load_set_off","crew":2,"x":10995,"y":9168,"metal":20,"rare_metal":0,"back_to_pile":2}
{"step":1081,"type":"load_delivered","crew":2,"x":8320,"y":8320,"metal":20,"rare_metal":0,"back_to_pile":2}
{"step":781,"type":"load_goes_on","crew":1,"x":9016,"y":760,"metal":20,"rare_metal":0,"to_pile":8}
{"step":1302,"type":"load_dropped","crew":1,"pile":20,"x":8108,"y":8262,"metal":10,"rare_metal":0}
{"step":1700,"type":"load_too_late","crew":3,"x":9972,"y":2791,"metal":20,"rare_metal":0}
{"step":200,"type":"crew_hired","crew":4,"name":"Slate","x":8320,"y":8320,"metal":5,"rare_metal":0}
{"step":400,"type":"level_bought","level":2,"crew":4,"name":"Slate","specialist":"builder","x":8320,"y":8320,"metal":5,"rare_metal":0}
{"step":900,"type":"supply_order_filled","reward":"relief_crew","x":8320,"y":8320,"goods":"powder","count":4,"metal":0}
{"step":900,"type":"relief_arrived","crew":5,"name":"Lantern","x":8320,"y":8320}
{"step":1410,"type":"relief_leaves_soon","crew":5,"x":11011,"y":14260,"leaves_at_step":1460}
{"step":1460,"type":"relief_goes_home","crew":5,"x":10524,"y":13667}
{"step":1594,"type":"relief_left","crew":5,"name":"Lantern","x":8564,"y":8910,"down":false}
{"step":200,"type":"crews_kept_fed","on":false}
{"step":2110,"type":"rations_bought","amount":1,"metal":2,"rations":1}
{"step":700,"type":"rations_delivered","amount":1,"rations":1}
{"step":700,"type":"rations_eaten","amount":1,"rations":0}
{"step":700,"type":"crew_food_changed","crew":5,"food":"hungry","x":8320,"y":8320}
{"step":230,"type":"food_runs_out","crew":5,"x":8320,"y":8320}
{"step":478,"type":"building_set_up","building":1,"crew":1,"x":12288,"y":8704}
{"step":320,"type":"building_packed","building":1,"crew":3,"x":4608,"y":10240,"to_x":4352,"to_y":9728}
{"step":480,"type":"enemy_hit_building","enemy":1,"building":2,"x":3328,"y":7936,"damage":10,"health":30}
{"step":490,"type":"gun_fired","building":1,"x":4352,"y":9728,"enemy":1,"enemy_x":3859,"enemy_y":8268,"damage":20}
{"step":611,"type":"gun_powder_set","building":5,"on":false}
{"step":1049,"type":"store_lost","building":3,"x":10496,"y":6656,"goods":[{"goods":"powder","count":15}]}
{"step":1049,"type":"store_exploded","building":3,"x":10496,"y":6656,"goods":"powder","count":15,"radius":2048,"damage":15}
{"step":1049,"type":"explosion_hurt_crew","building":3,"crew":2,"x":9000,"y":6000,"damage":15,"health":50}
{"step":1049,"type":"explosion_hurt_building","building":3,"other":1,"x":10496,"y":7936,"damage":15,"health":30}
{"step":1049,"type":"explosion_hurt_fighter","building":3,"fighter":1,"x":9400,"y":6700,"damage":15,"health":45}
{"step":1049,"type":"explosion_hurt_shield","building":3,"shield":1,"x":9856,"y":6272,"damage":15,"health":75}
{"step":1049,"type":"explosion_cut_belt","building":3,"belt":1,"x":10112,"y":8064}
{"step":922,"type":"gun_loaded","building":4,"x":7424,"y":5632,"count":5}
{"step":922,"type":"gun_not_loaded","building":3,"x":3328,"y":6912}
{"step":250,"type":"fighter_bought","metal":20,"x":11136,"y":4224,"ready_at_step":270}
{"step":270,"type":"fighter_ready","fighter":2,"x":11392,"y":4224}
{"step":150,"type":"fighter_ordered","fighter":1,"x":12036,"y":4224}
{"step":158,"type":"fighter_arrived","fighter":1,"x":12036,"y":4224,"sheltered":false}
{"step":130,"type":"fighter_goes_home","fighter":1,"reason":"slag","x":11136,"y":4224}
{"step":1040,"type":"fighter_returns","fighter":3,"x":11403,"y":2093}
{"step":480,"type":"fighter_fired","fighter":1,"x":14214,"y":11086,"enemy":1,"enemy_x":13999,"enemy_y":11305,"damage":15}
{"step":480,"type":"enemy_hit_fighter","enemy":1,"fighter":1,"x":14214,"y":11086,"damage":10,"health":50}
{"step":626,"type":"fighter_hurt","fighter":1,"zone":1,"x":12929,"y":4245,"size":3,"damage":40,"health":0,"cover":"none","shield":null}
{"step":586,"type":"fighter_in_zone","fighter":1,"zone":1,"x":12990,"y":5962,"lands_at_step":626}
{"step":993,"type":"fighter_saved","fighter":3,"reason":"shield","shield":1,"zone":3,"x":11209,"y":3641,"size":3}
{"step":1040,"type":"fighter_mended","fighter":3,"x":11136,"y":4224}
{"step":626,"type":"fighter_lost","fighter":1,"x":12929,"y":4245}
{"step":570,"type":"ram_bought","metal":30,"x":5504,"y":5504,"ready_at_step":590}
{"step":590,"type":"ram_ready","fighter":2,"x":5760,"y":5504}
{"step":600,"type":"enemy_shoved","fighter":2,"x":5760,"y":5504,"enemy":1,"from_x":5919,"from_y":5919,"to_x":6462,"to_y":6462,"zone":null}
{"step":688,"type":"shoved_enemy_wrecked","fighter":2,"enemy":1,"zone":1,"x":6248,"y":6103}
{"step":490,"type":"wreck_left","pile":13,"x":13999,"y":11305,"metal":5}
{"step":380,"type":"training_offered","card":["rally","evacuation_drill"]}
{"step":380,"type":"trained","training":"evacuation_drill","x":10112,"y":8576,"metal":10,"rare_metal":0,"goods":null}
{"step":1040,"type":"rallied","x":10112,"y":8576,"ends_at_step":1080,"rested_at_step":1100}
{"step":1080,"type":"rally_over","rested_at_step":1100}
{"step":1100,"type":"crews_rested"}
{"step":570,"type":"crew_evacuated","crew":2,"zone":3,"x":9166,"y":6623}
{"step":854,"type":"lobber_stopped","enemy":5,"x":3595,"y":7930,"throws_at_step":870}
{"step":890,"type":"lobber_threw","enemy":5,"x":3595,"y":7930,"target_x":5504,"target_y":9600,"lands_at_step":900,"shells":3}
{"step":900,"type":"lobber_shell_landed","enemy":5,"x":5504,"y":9600,"hit":true}
{"step":920,"type":"lobber_turned","enemy":5,"x":3595,"y":7930}
{"step":970,"type":"lobber_left","enemy":5,"x":128,"y":3200}
{"step":140,"type":"mender_bought","metal":10,"job":"belts","x":8320,"y":8320,"ready_at_step":160}
{"step":160,"type":"mender_ready","mender":1,"job":"belts","x":8320,"y":8320}
{"step":1785,"type":"mender_job_set","mender":1,"job":"walls","x":9088,"y":8064}
{"step":1446,"type":"mender_sets_off","mender":1,"mends":{"kind":"belt","id":1},"x":10624,"y":8320}
{"step":1863,"type":"mender_goes_home","mender":1,"reason":"nothing_to_mend","x":8320,"y":8320}
{"step":1691,"type":"mender_mended","mender":1,"mends":{"kind":"belt","id":1},"x":9856,"y":8064,"metal":2,"pile":null,"health":null}
{"step":1782,"type":"mender_lacks_metal","mender":1,"x":9088,"y":8064}
{"step":1495,"type":"mender_hurt","mender":1,"zone":3,"x":9545,"y":8320,"size":1,"damage":30,"health":0,"cover":"none","shield":null}
{"step":448,"type":"mender_saved","mender":1,"reason":"shelter","shield":null,"zone":2,"x":8320,"y":8320,"size":2}
{"step":1574,"type":"mender_repaired","mender":1,"crew":3,"x":9545,"y":8320,"health":6}
{"step":930,"type":"mortar_fired","building":3,"x":7424,"y":5632,"target_x":3040,"target_y":1280,"lands_at_step":940,"count":3,"storehouse":null}
{"step":940,"type":"shell_landed","building":3,"x":3040,"y":1280}
{"step":950,"type":"mortar_empty","building":3,"x":7424,"y":5632}
{"step":425,"type":"mine_laid","mine":1,"crew":2,"x":7343,"y":7017,"metal":0,"count":2,"ready":1}
{"step":770,"type":"mine_dug_up","mine":2,"crew":1,"x":6503,"y":5897,"metal":0,"count":2}
{"step":449,"type":"mine_set_off","mine":1,"enemy":null,"zone":2,"x":7343,"y":7017}
{"step":390,"type":"crew_schooled","crew":1,"name":"Anvil","specialist":"gatherer","x":6008,"y":10114}
{"step":760,"type":"crew_got_up","crew":1,"x":9000,"y":7000,"health":50}
{"step":885,"type":"enemy_marked","enemy":5,"x":3415,"y":7772,"guns":[1]}
{"step":910,"type":"mark_ended","enemy":5}
```

| Type | When |
| --- | --- |
| `phase_started` | `phase` is `calm`, `warning`, `fall` or `salvage`. `fall` counts from 1 and goes up when calm begins. The first calm has no event, because the game starts in it. When `phase` is `calm`, the event also has `calm`, which says how long it is and why. |
| `fall_announced` | Only when falls come in kinds. As calm begins, what is known about the coming fall. The first calm has no event, because the game starts in it, but the snapshot says the same. See "Kinds of fall". |
| `zone_forecast` | One for each landing zone, as the warning starts. With scouting, a hidden zone has none until it comes into view or could harm something of the player's, their lost property or a site they have found, which can be later in the warning or during the fall. `x` and `y` are the centre. The slag lands within `radius` of it, and hurts crews within `blast_radius` of where it lands if it is the likely size. So a crew is out of reach beyond the two added together, unless the slag turns out larger. In a gale it also has `drifts_to`, and slag lands within `radius` of some place on the straight line from the centre to there. Then measure both from the nearest place on that line. |
| `zone_exact` | Only when zones start out rough. A zone that the player knows as a rough area now shows exactly where it is. It has the fields of `zone_forecast`, and takes the place of the area. See "Rough landing zones". |
| `crew_in_zone` | Only when zones start out rough. Right after an exact zone shows, one for each crew that slag of the likely size could hurt where it is now. Crews in the shelter, in a machine site or under a working shield have none. `x` and `y` are the crew's place. |
| `slag_landed` | Slag reached the ground and became `pile`. It lands somewhere inside its zone, or downwind of it in a gale, and may be one size away from the forecast. The sizes always add up to the forecast total. In a dust storm neither holds: the forecast is then only the most it can be. |
| `slag_landed_unseen` | Only with scouting. Slag from a hidden zone came down on ground nobody has seen. There is no `slag_landed` for it, and nothing says where it lies or how large it is. Slag that hits an enemy the player sees counts as seen when it lands, so it sends `slag_landed` instead, though its zone stayed hidden until then. |
| `pile_found` | Only with scouting. Metal that was hidden came into view. |
| `stage_started` | Only with region stages. `stage` is `clear`, `secure` or `settle`. `scout` has no event, because the region starts in it. |
| `proving_fall_called` | Only with region stages. This `fall` is the proving fall. `reason` is `order`, or `waited` when the player had no falls left to choose from. |
| `slag_cooled` | A pile dropped to the next step of `heat` and now holds `rare_metal`, after losing `rare_metal_lost`. At `heat` 0 it is cold. |
| `shield_placed` | A shield was built or moved. |
| `shield_ready` | A shield finished setting up and now protects. A broken shield sends none, because it protects nothing until a crew repairs it. |
| `shield_held` | A shield stopped a piece of slag. There is no `slag_landed` for it. `x` and `y` are where it hit. |
| `scrap_left` | Only with `scrap_percent` above 0. Follows the `shield_held` of the same `shield`. Some of the slag's `metal` now lies in the heap `pile` at `x`, `y`, just outside the shield. A later piece that the shield stops in the same place adds to the same heap and sends this again with the same `pile`. It starts another heap, with a new `pile`, if a crew can no longer get to the first spot or a building stands on it. `metal` is always what this piece added. |
| `metal_uncovered` | Only with `uncovered` on. As the salvage of some falls begins, one for each new `pile` of cold `metal` that slag uncovered at `x`, `y`. With scouting, its tile comes into view first. |
| `vents_stir` | Only with `vents` on. The calm before the first fall that opens a vent has begun. Each time one opens it will hold `rare_metal`. Never said if that is fall 1. |
| `vent_opened` | As salvage begins. The vent at `x`, `y` holds `rare_metal`, as `pile`, until `closes_at_step`. A wave that holds the clock makes that later, so go by `vents` in the snapshot. |
| `vent_closed` | As salvage ends, before `run_ended` in the last one, unless the vent is empty by then. A run that is lost sooner leaves it out. `rare_metal_lost` is what nobody took. |
| `shield_failed` | A piece of slag broke a shield. `slag_landed` for the same `zone` follows. |
| `shield_took_blast` | Slag landed beside a shield, which kept its blast from the pad or a crew and lost `damage`. `slag_landed` for the same `zone` comes first, because the slag is on the ground and leaves metal. If `health` is 0, the shield broke and let the blast through. `x` and `y` are the middle of the shield, not the impact. |
| `shield_repaired` | Once a second while a crew repairs a shield. |
| `pad_damaged`, `crew_hurt` | `zone` and `size` say which slag did it. `cover` says why nothing stopped it, and `shield` is the id of the shield that should have, or `null`. `x` and `y` are the pad or the crew, not the impact. |
| `pad_saved` | Slag landed near enough to do harm, but `shield` covered the pad. What that cost the shield, if anything, is in `shield_took_blast`. `x` and `y` are the pad. |
| `person_hurt` | Only while people are on, straight after each `crew_hurt`, and after a `fog_hurt_crew` that brings the crew down. Then `zone` is `null`. `person` is the one in the crew who was hurt worst, and `down` says whether the crew went down. A second hit in the same fall names the same person. |
| `crew_saved` | Slag landed near enough to hurt a crew, but the crew was safe. `reason` is `shelter` when it was sheltering, `shield` when a shield covered it, or `wall` when a wall took the whole blast. `shield` is that shield, or `null`. `x` and `y` are the crew. |
| `crew_lifted` | Only while fetching is on, like the next two. `crew` reached `other`, at the same moment as its `crew_arrived` with `"task":"fetch"` or a step later, and carries it home from here. |
| `crew_put_down` | `crew` stopped carrying `other` before the pad, because it got another order or went down itself. `other` lies at `x` and `y` and can be fetched again. |
| `crew_brought_home` | `crew` carried `other` to the pad. `treatment_cost` is what treating `other` costs now, or in the next calm if it is not calm. |
| `person_died` | Only while loss is on, like the next four. Slag of `zone` and `size` hit a crew that was already down, and `person` died. `x` and `y` are the crew, and `cover` and `shield` are as in `crew_hurt`. The names are here because the person is no longer in the snapshot. |
| `person_joined` | `person` is new in `crew`, and is in the snapshot from now on. |
| `crew_grieves` | A crew says goodbye to `person`. `reason` is `shelters` when it heads for shelter by itself as the warning starts, without `crew_ordered`. It is `sent_out` straight after `crew_ordered` when the player sends it elsewhere in the warning or the fall, once for each death. |
| `memorial_placed`, `memorial_built` | The player gave a memorial its place, for this much `metal`. Later `crew` finished it. |
| `crew_hired` | Only while hiring is on, like the next five rows. `crew` joined for this much `metal` and `rare_metal`, and `name` is what it is called. |
| `crews_kept_fed` | The answer to `keep_crews_fed`. |
| `rations_bought`, `rations_delivered` | `amount` came in, for `metal` or for nothing. `rations` is what there is now. As calm begins, the outpost may buy by itself. |
| `rations_eaten` | The hired crews ate this `amount` together, and `rations` are left. |
| `crew_food_changed` | `food` is now `hungry`, `resting` or `fed`. |
| `food_runs_out` | As calm begins, or as a crew is hired: the next calm has nothing for `crew`, as things are now. It comes for each such crew that is fed today. |
| `level_bought` | Only while levels are on. The command center has this `level` now, for this much `metal` and `rare_metal`. `crew` came with it, `name` is what it is called, and `specialist` is what the player picked. `goods` is there only if goods paid for a part, like `{"goods":"powder","count":15}`. |
| `supply_order_filled` | The answer to `fill_supply_order`. `x` and `y` are the pad. `count` of `goods` left the outpost, and `metal` came in, which is 0 for a relief crew. |
| `relief_arrived` | Straight after that, for a relief crew: `crew` stands at `x` and `y`, ready to go. |
| `relief_leaves_soon` | The relief crew leaves at `leaves_at_step`, as the salvage ends. The salvage may still last longer, if it waits for a wave. |
| `relief_goes_home` | The salvage is over, and the relief crew was out. It walks to the pad now and takes no more orders. |
| `relief_left` | The relief crew is gone from the snapshot, last seen at `x` and `y`. `down` says that it was down. |
| `pad_repaired` | Once a second while a crew repairs the pad. |
| `crew_ordered` | A crew accepted an order. `x` and `y` are where it is going. |
| `crew_arrived` | A crew reached the place it was sent. With `"task":"shelter"` it is now safe. |
| `crew_finished` | A crew stopped work. `reason` is `pile_empty`, `repaired`, `no_metal`, `building_removed`, `belt_removed`, `truck_taken` (another crew drives it now), `truck_broken`, `built` when a memorial stands, `raised` (the wall is at full health), `would_trap` (more health would make it trap blasts, and the same order again goes on), `charge_taken`, `brought_home` right after `crew_brought_home`, `nobody_to_fetch` when the crew it went for was treated first, `no_way_there`, `work_done` (at a machine site, a nest or pods), `site_ended`, `turned_this_fall`, `site_guarded`, `too_hurt`, `set_up`, `building_moved` (another crew took the gun away), `place_taken` (something else stands where the gun should go, so it stays packed where it was), `other_order` (a later order to another crew says otherwise about this gun), `slag_ahead` (a landing zone ahead came to light after it set off, and the same order again goes on), `mine_laid`, `mine_dug_up`, `mine_gone` (the mine it was to dig up went off, or another crew has it), `no_goods` (they went elsewhere before it had buried its mine) or `enemy_near` (an enemy the player sees is so near that the blast would reach it, so nobody buries a mine there). `site_ended`, `turned_this_fall` and `site_guarded` mean that a site, nest or pods can no longer be broken or turned as ordered. `too_hurt` means that the crew is weak from working at the hive. `no_way_there` comes only with `walk_around`, when the shield a crew was sent to repair moves out of reach, or no crew can walk to the next cut in a belt. |
| `crew_seeks_shelter` | As a warning begins, for each crew outside that has no work, and right after `crew_finished` during a warning or a fall: the crew goes to the shelter without an order, unless there is no way to the pad or the player turned that off. A crew that waits for the watcher of the hive stays until it has come by. A crew that is still walking where the player sent it counts as having work, and waits there once it arrives. If that is where the watcher will come by, it also goes in after that. The last crew outside stays there while an audit runs, not counting one that waits for the watcher, and a crew in a machine site that is at least half turned stays in it, because it is a shelter. It also comes for a crew that left the shelter to fight by itself, once the wave is gone or as a warning begins. `x` and `y` are the pad. `crew_arrived` follows when it is there. |
| `shelter_alone_set` | The answer to `set_shelter_alone`, also when it changes nothing. |
| `crew_awaits_treatment` | As calm begins, for each crew that is still down, and during calm for a crew that enemies put down. |
| `crew_recovered` | A sheltering crew is fully healed, or a crew that was down is back at the pad. `rare_metal_paid` is 0 when a crew healed in the shelter or came back free. |
| `metal_gathered` | Once a second while a crew gathers, with what it gained. Both `metal` and `rare_metal` can be above 0 in the same one, so show both. |
| `building_placed` | The player placed a building. `x` and `y` are its middle, here and in the events below. |
| `building_ready` | A building is finished, or an upgrade of it. As with shields, one that is broken at that moment sends none, not even once it is repaired. |
| `building_damaged` | Slag hurt a building. It is broken if `health` is 0. `cover` and `shield` say why nothing stopped it, as for the pad. |
| `building_saved` | Slag landed near enough to do harm, but `shield` covered the building. |
| `building_repaired` | Once a second while a crew repairs a building. |
| `building_removed` | The player took a building down and got `metal` back. |
| `upgrade_fitted` | A part was fitted to the crew, shield, building or fighter `id`, for `metal` and `rare_metal`. `on` is `crew`, `shield`, `building` (a gun too), `fighter` or `beacon`, for a beacon `id` is 0, or the building where it was bought, and for the fighters `id` is 0, because the part is for all of them but the rams. `ready_at_step` is when it works: at once for a crew, a fighter and the beacon, and for a gun, which then needs a crew to set it up, after setting up for a shield, which then sends `shield_ready`, and after the work on a building, which then sends `building_ready`. |
| `site_found` | A crew saw a machine site. `kind` is `depot`, `guard_post`, `repair_bay` or `factory`. Sites that are known from the start have no event. |
| `site_worked` | Once a second while a crew breaks or turns a site. `task` says which. |
| `site_half_turned`, `site_turned` | A crew finished the first and the second visit. |
| `site_damaged` | Slag hit a site. `site_broken` follows if `health` is 0. |
| `site_broken` | A site is gone for good. `crew` broke it and brought back `metal` and `rare_metal`, or slag from `zone` did, and gave nothing. The other of the two is `null`. |
| `beacon_placed` | The player bought or moved the beacon. `metal_paid` is 0 for a move. |
| `beacon_answered` | The fall begins, and every zone in `zones` changes course. They are now the single zone `zone`, which is one of them. The others are gone from the snapshot, and no slag lands for them. `size` is what the piece really weighs, and it lands at exactly that size. |
| `beacon_unanswered` | The fall begins with nothing in the beacon's reach that the player has been shown. It stays for the next fall. |
| `beacon_destroyed` | The slag it called arrives. `slag_landed`, `shield_held` or `shield_failed` for the same `zone` follows. |
| `nest_found` | A crew saw a nest. `first` marks the First Nest. Nests that are known from the start have no event. |
| `nest_worked` | Once a second while a crew breaks a nest. |
| `nest_hit_by_slag` | Slag came down on a nest. `called` says whether a beacon brought it. |
| `nest_shot` | Once a second for each gun that shoots at a nest. `x` and `y` are the gun, and `nest_x` and `nest_y` the nest. Most shots take less than one point, so `health` can stay the same. |
| `nest_broken` | A nest is gone for good. `crew` broke it, or slag from `zone`, or the gun `building`. The other two are `null`. Its `metal` and `rare_metal` lie there as `pile`, which is `null` if it leaves nothing. |
| `nest_healed` | As calm begins, for each nest that got some health back. |
| `nest_ate` | A pile is gone, with all its metal. `nest` is `null` if nobody has found the one that ate it. |
| `hive_hurt_crew` | Once a second for each crew that works at a nest or at pods. With `"health":0` the crew is down, as after a blast. |
| `hive_crew_waits` | A crew that would go to the shelter by itself stays out, because the player sent it to where the watcher will come by in this warning, and it has done nothing else since. Tell the player with the crew's name. With `back_in_time` false, it can't reach the pad before the fall after that, so say that too. It goes to the shelter once the watcher is stopped or gone, with `crew_seeks_shelter`. |
| `hive_watcher_stopped` | A crew caught the watcher on its way home. The hive learns nothing from this fall. |
| `hive_learned` | The fall begins, and the watcher is home. `shares` tells how much of the harm since the last lesson each tactic did, in percent. |
| `hive_saw_nothing` | The watcher is home, but the player had not hurt the hive. It learns nothing, and its answer stays. |
| `hive_growing` | As calm begins, pods grow with the answer to `tactic`, which did the most harm. |
| `hive_grows_nothing` | As calm begins, no pods grow, though `tactic` did the most harm. With `answered` the hive has the answer to it already. Without it there is no answer to it, as with slag that a beacon called. |
| `hive_pods_worked` | Once a second while a crew breaks pods. |
| `hive_pods_broken` | Nothing hatches from them. The next lesson may grow new ones. |
| `hive_hatched` | The fall is over, and the answer to `tactic` counts from now on, in place of the one before. |
| `fall_leans` | As calm begins, `side` is where the most slag of the next fall is forecast, near enough to hurt the pad. The sides next to it count for half, and slag inside the ring does not count, so now and then another side gets more by itself. It is a hint and not a promise: slag can come down on other sides too. It goes by the zones, so in a gale the wind may carry slag to another side. In a dust storm every zone counts as the largest size, so the side tells nothing about sizes. The one for the first fall is only in the snapshot. |
| `wall_raised` | Once a second while a crew raises a wall. It took `metal` out of the cold slag `pile`, or out of the store if that is `null`. `x` and `y` are the crew. |
| `wall_held` | A wall kept a whole blast from everything behind it. Once for each piece of slag. `x` and `y` are the wall. |
| `wall_fell` | A wall took what it could and is gone. `passed_percent` of the blast went on, rounded up, and is 0 if it stopped all of it. What a wall saved by stopping a whole blast gets no `pad_saved` or `building_saved`. |
| `wall_struck` | Once a second for each enemy that a wall holds up. That is the wall on the side where the enemy stands. `x` and `y` are the wall. It is gone if `health` is 0, and the enemies go on. |
| `wall_crumbled` | Each wall loses some health as calm begins, or once the wave of that calm is beaten, or as that calm ends. It is gone if `health` is 0. |
| `blast_trapped` | Slag is coming down inside the ring, and walls make it hit as size `hits_as_size` instead of `size`. `sides` has both walls of each pair. What it hits follows, and still names its real `size`. |
| `weather_forecast` | As calm begins. The fall after this one, `fall`, will have this `weather`. If it is the second fall, nothing announces it, because the first calm has no events, so look in the first snapshot. |
| `weather_started`, `weather_ended` | As the warning of `fall` begins, and as the calm after it begins. Weather in the last fall of a run has no end event. |
| `fog_hurt_crew` | Once a second for each crew that acid fog hurts. With `"health":0` the crew is down, as after a blast. |
| `fog_endangers_crew` | Once, when a crew outside in acid fog has `seconds_left` or less before it is down. How soon that is comes from `crew_warned_at_seconds` in `weather.json`. A crew that takes cover and goes out again brings a new one. |
| `belt_laid` | The player laid a belt. `x` and `y` are its middle, and also in `belt_ready` and `belt_removed`. |
| `belt_moved` | Only with `wait_and_move`. A belt has another route between the same ends, for `metal` more. `refund` is what one that still waits gave back for a shorter route. `x` and `y` are its new middle. |
| `belt_ready` | A belt is finished, which is at once between buildings that touch. It carries unless it is cut already. |
| `belt_cut` | Slag cut a belt at `x`, `y`. |
| `belt_mended` | A crew mended the cut at `x`, `y`. The belt has `cuts` left. |
| `belt_removed` | The player took up a belt, or a building at its end, and got `metal` back. |
| `belt_passed_by` | One way of a split takes nothing any more, and its goods go the other way. `why` is `cut`, `full` for its end, or `out_of_use` for a building that is broken or not finished. `x` and `y` are the middle of the belt. It is told once, and again only after goods have moved there. A belt that gets nothing only because another one comes first is not told, and neither is one that is still being laid or that leaves one that is. |
| `belt_first_set` | The answer to `set_belt_first`, also if nothing changed. |
| `charge_taken` | A crew picked up a charge at `building`, which can be a storehouse, or at the pad for `null`. A crew that was sent for it has then finished. |
| `charge_used` | A crew blew open a pile, and now gathers from it faster. |
| `deposit_empty` | A drill has dug up the last of its deposit. |
| `road_laid` | The player laid a road. `tiles` are the new ones, from one end to the other, and `metal` is what they cost. |
| `road_cut` | Slag cut a road. `x` and `y` are where it landed, and `tiles` are the ones it cut. `slag_landed` for the same `zone` comes first. |
| `road_repaired` | A crew mended one tile, for `metal`. `x` and `y` are its middle. |
| `truck_built` | The player built a truck, for `metal` and `rare_metal`, which is left out if it cost none. |
| `truck_taken` | A crew reached a truck and drives it. `back_to_pile` is the pile it goes back to at once, or `null`. |
| `truck_left` | A crew does not drive any more: it got out, it is down, or the truck is broken. |
| `truck_damaged` | Slag hurt a truck. It is broken if `health` is 0. `cover` and `shield` say why nothing stopped it, as for the pad. |
| `truck_saved` | Slag landed near enough to do harm, but `shield` covered the truck. |
| `truck_repaired` | Once a second while a crew repairs a truck. |
| `carrying_started` | From now on, metal has to be carried. It comes as calm begins, and not at all if `from_fall` is 1. |
| `load_set_off` | A crew starts home by itself. `back_to_pile` is the pile it goes back to, or `null` if that is empty. |
| `load_delivered` | A load reached the pad and now counts. `back_to_pile` is where the crew goes next, or `null`. |
| `load_goes_on` | A truck that is not full goes on by itself to `to_pile`, with this load. |
| `load_dropped` | A load, or a part of it, now lies on the ground as `pile`. `crew_hurt`, `truck_left` or `truck_damaged` for the same crew says why. |
| `load_too_late` | The run ended before this load was home. It does not count, and the crew still has it in the last snapshot. |
| `order_refused` | `reason` is one of those below. |
| `outpost_spared` | Grace period kept the pad, right after the hit that would have taken the last of its health. `health` is what it has now, and nothing harms it until `until_step`. |
| `largest_zone_checked` | Checked twice: Tally has checked where the largest piece of this fall lands. Right after the last `zone_forecast`, once in each fall. It has the same fields as `zone_forecast`, as they are from now on, and `by_check`. No `zone_exact` follows for this zone, unless a mast tells more of it. |
| `lost_property_found` | A crew begins to gather the lost property, before the first `metal_gathered` from it. Only once. |
| `lost_property_destroyed` | Slag from `zone` destroyed the lost property. `metal` is what was still in it. |
| `lost_property_expired` | The lost property went away, because nobody fetched all of it in time. `metal` is what was still in it. It comes right after the `phase_started` of calm. |
| `run_ended` | `outcome` is `survived` or `pad_lost`, or `not_secured` with region stages. `rare_metal` is what is left, which is the score, and `rare_metal_gathered` is everything gathered since the start. Nothing happens after it. With lasting upgrades on, a lost pad also has `lost_to`, which says what cost the run: see "Between runs". |
| `question_asked` | As calm begins, after any `crew_awaits_treatment`. It can be answered until `ends_at_step`, when calm ends. |
| `question_answered` | The player answered, and paid `metal_paid`. |
| `question_lapsed` | Calm ended without an answer, which means the same as `neither`. With region stages, an open audit also lapses when the player calls a proving fall that comes too early for it. |
| `audit_failed` | The player lost the stake. `reason` is `crew_down`, `pad_hurt`, `shield_failed`, `nobody_outside` or `run_ends_first`, which comes only with region stages: the player called the proving fall, and no fall is left after the audit's last one. `crew` is the crew that is down, or `null`, and `shield` is the shield that broke, or `null`. If a broken shield let the pad or a crew be hurt, the reason is the shield. |
| `power_short` | There is power for `supply` shields, and `needed` use it. It comes when that becomes too little, and again as a warning begins if it still is. A run that starts with too little says so only in the snapshot until then. |
| `power_back` | There is enough power again. |
| `audit_passed` | The last fall of the audit ended, and the prize waits. |
| `wave_forecast` | The coming `fall` brings a wave of `count` enemies, and `last_stand` is true if it is the last. It comes as the calm of the fall before begins. With region stages it comes again if the last stand turns out to be another fall than was known, and then replaces what was said of the same `fall`. The same goes for a wave that shrinks because the factory ended. `x` and `y` are where they will come from. `timing` is `in_calm`, for the calm before that fall, or `through_the_fall`. A wave that comes with the second fall has no such event, so look in the first snapshot. |
| `waves_weakened` | Slag ended the factory before the player found it, so waves are half as large from now on. It follows the new `wave_forecast` of each wave that was announced, and says nothing of where the factory was. When the player knows the factory, `site_broken` or the turning of it tells them instead. |
| `wave_started` | As the calm of a wave begins, or the warning if it marches through the fall. Its first enemy appears on `sets_off_at_step`. |
| `enemy_appeared` | The player sees an enemy for the first time. Without scouting, that is where `route` begins, at the edge of the map or at the factory, as it sets off. With it, it can be anywhere on the way, and one that nobody ever saw has no such event. `kind` is `marcher`, an old machine, or if they are on, `climber`, `roofback` or `lobber`. |
| `enemy_reached_pad` | An enemy is at the edge of the pad and stops there. If a ram shoves it away, this comes again when it is back. Several can stand in the same place, so draw them side by side. |
| `enemy_climbs` | A climber gets onto the wall on `side` and stands there for a moment. `x` and `y` are the climber. |
| `crew_defends` | A crew with nothing to do goes to fight `enemy` at the pad without an order, so there is no `crew_ordered`. `x` and `y` are where it goes. Its `task` is `defend` until it is close enough, then `crew_arrived` comes and it is `idle` again, and fights. |
| `enemy_hit_pad` | Once a second for each enemy at the pad, and whenever a lobber's shell hits it. `x` and `y` are the enemy, or where the shell landed, and `health` is what the pad has left. |
| `enemy_hit_crew` | Once a second for each enemy on its way that has a crew in reach, and whenever a lobber's shell hits one. `x` and `y` are the crew, and `health` is what the crew has left. At 0 it is down. |
| `enemy_hit_building` | Once a second for each enemy on its way that has a building in reach but no crew, and whenever a lobber's shell hits a gun. `x` and `y` are the middle of the building. It is broken if `health` is 0. |
| `roof_dropped` | Comes right after `enemy_reached_pad` for a roofback, which has no use of its roof from then on. |
| `shot_bounced` | The `gun_fired` just before it hit the roof of `enemy` and did only `gun_damage_percent` of its harm. `building` is the gun, and `x` and `y` are the enemy. |
| `building_set_up` | A gun or a mortar is set up. It shoots from now on, unless it is broken: then once it is repaired. |
| `building_packed` | A gun or a mortar is packed up, and `crew` sets off with it from `x` and `y` to `to_x` and `to_y`. It counts as standing there from now on. |
| `gun_fired` | One shot, at most one a second for each gun. `x` and `y` are the gun. The `enemy_hurt` that follows has the health the enemy has left. A gun that is loaded with powder also has `"loaded":true`, which is left out otherwise. |
| `gun_powder_set` | The answer to `set_gun_powder`, also if nothing changed. |
| `gun_loaded` | A gun took `count` of the powder at the pad, and hits harder until the wave is over. |
| `gun_not_loaded` | A gun found too little powder at the pad, and shoots as usual. |
| `store_lost` | A storehouse broke, and `goods` is what was in it. An empty one has no such event. `building_damaged` or `enemy_hit_building` for it comes before, and other events can come between. |
| `store_exploded` | Right after `store_lost`, if powder was in it. Each crew and fighter outside a shelter, enemy, shield and building within `radius` loses up to `damage`, but not the pad or another storehouse. Belts there are cut. |
| `explosion_hurt_crew` | The explosion of `building` hurt a crew outside. `x` and `y` are the crew. With `"health":0` it is down, as after a blast. |
| `explosion_hurt_building` | It hurt the building `other`, whose middle is `x`, `y`. That is broken if `health` is 0. |
| `explosion_hurt_fighter` | It hurt a fighter outside. `fighter_lost` follows if `health` is 0. |
| `explosion_hurt_shield` | It hurt a shield, which is broken if `health` is 0. |
| `explosion_cut_belt` | It cut a belt at `x`, `y`. |
| `fighter_bought` | The answer to `buy_fighter`. `x` and `y` are the pad, where it will stand on `ready_at_step`. |
| `fighter_ready` | One that was bought is there. During a warning or a fall it is in the shelter. |
| `fighter_ordered` | One for each fighter of the order. `x` and `y` are where it will stand. |
| `fighter_arrived` | It is where it was going. `sheltered` is true if that is the shelter. |
| `fighter_goes_home` | It goes to the shelter without an order. `reason` is `slag` as a warning begins, or `damage`. `x` and `y` are where it goes. |
| `fighter_returns` | It goes back without an order to `x` and `y`, where the player sent it last: after the fall, or once it is mended. |
| `fighter_fired` | One shot, at most one a second for each fighter. `x` and `y` are the fighter. The `enemy_hurt` that follows has the health the enemy has left. |
| `enemy_hit_fighter` | Once a second for each enemy that a fighter holds up, and whenever a lobber's shell hits one. `x` and `y` are the fighter, and `health` is what it has left. |
| `fighter_in_zone` | Only when zones start out rough. The same as `crew_in_zone`, for a fighter. It follows those for crews. |
| `fighter_hurt`, `fighter_saved` | The same as `crew_hurt` and `crew_saved`, for a fighter. |
| `fighter_mended` | It has all its health again. |
| `fighter_lost` | It is gone for good, after the event that left it with no `health`. |
| `ram_bought`, `ram_ready` | The same as `fighter_bought` and `fighter_ready`, for a ram. All else that happens to a ram is told as for any fighter. |
| `enemy_shoved` | A ram, `fighter`, shoved `enemy`. `x` and `y` are the ram. The enemy is moved at once from `from_x` and `from_y` to `to_x` and `to_y`, so show it sliding there. `zone` is the landing zone it was shoved towards, or `null` if it was shoved back along its way. The `enemy_hurt` that follows says what it lost. |
| `shoved_enemy_wrecked` | Slag of `zone` wrecked an enemy that this ram had shoved not long before. Comes after its `enemy_wrecked`, and `x` and `y` are the enemy. |
| `wreck_left` | A fighter or an enemy left `pile`, with its `metal`. It also comes, without an `enemy_wrecked`, for an enemy that the player did not see, if they know the ground there. Not sent for ground that nobody has seen: then `pile_found` comes when somebody does. |
| `training_offered` | As a calm begins, if it has a card. `card` lists the trainings the player can choose from. |
| `trained` | The answer to `train`. `x` and `y` are the pad. `goods` is what was paid instead of metal, such as `{"goods":"powder","count":15}`, or `null`. |
| `rallied` | The answer to `rally`. Every crew on foot walks faster until `ends_at_step`, and then stands still until `rested_at_step`. `x` and `y` are the pad. Mark the crews for all of that time, and show the two parts differently. |
| `rally_over` | Crews on foot stand still from now until `rested_at_step`. Work goes on. |
| `crews_rested` | They walk as usual again. |
| `crew_evacuated` | The drill made a crew leave landing zone `zone`, and it is on its way to `x` and `y`. It has dropped what it was doing and will not go back to it, so tell the player why. There is no `crew_ordered` for it. |
| `mender_bought` | The answer to `buy_mender`. `x` and `y` are the pad, where it will be on `ready_at_step`. |
| `mender_ready` | One that was bought is there, and looks for work at once. |
| `mender_job_set` | The answer to `set_mender_job`, also if nothing changed. `x` and `y` are the mender. |
| `mender_sets_off` | It goes to mend something, by itself. The `kind` in `mends` is `belt`, `building` or `wall`, and the `id` of a wall is its side. `x` and `y` are where it goes. |
| `mender_goes_home` | It goes home by itself. `reason` is `no_job`, `slag` as a warning begins, or `nothing_to_mend`, which also comes when crews or other menders have taken all there is. `x` and `y` are the pad. |
| `mender_mended` | One turn of its work, or a whole cut in a belt. `metal` came out of the store, or out of `pile` for a wall. `health` is what the gun or the wall has now, and `null` for a belt. No `building_repaired`, `wall_raised` or `belt_mended` comes with it. |
| `mender_lacks_metal` | Going on would leave less than `metal_floor` in the store, so it waits where it is. Said once, until it has mended something again or goes elsewhere. |
| `mender_hurt`, `mender_saved` | The same as `crew_hurt` and `crew_saved`, for a mender. With a `health` of 0 it is down, at the `x` and `y` of the next snapshot. |
| `mender_repaired` | Once a second while a crew repairs one. With all its health it flies again. |
| `mortar_fired` | A mortar threw a shell, which will land at `target_x` and `target_y` on `lands_at_step`. `x` and `y` are the mortar, and `count` is the powder it took, from its own store, or from `storehouse` if that is not `null`. |
| `shell_landed` | A shell came down at `x` and `y`. An `enemy_hurt` follows for each enemy in its blast that the player sees, with the mortar as its `building`. `building` may be gone by now. |
| `mortar_empty` | A mortar has something to shoot at, but too little powder for a shell, inside or in a storehouse nearby. Said once, and again only after its next shot or in another wave. |
| `mine_laid` | A crew has buried a mine at `x` and `y`. `metal` and `count` of its goods are what it took, and `ready` is how many lie ready now. |
| `mine_dug_up` | A crew has dug up a mine. `metal` and `count` are what came back. Goods for which the pad has no room are lost, so `count` can be less than was paid. |
| `mine_set_off` | A mine went off, and is gone. `enemy` came to it, or the slag of `zone` landed near it. The other is `null`. An `enemy_hurt` follows for each enemy that it hurts, the nearest first, and the player sees all of those, also on hidden ground. |
| `crew_schooled` | The answer to `school_crew`. This crew works as a `specialist` for the rest of the run. |
| `crew_got_up` | First aid: the first crew that went down since the last calm began stands again at `x` and `y`, with `health`. It comes before any `crew_awaits_treatment`. |
| `enemy_marked` | The answer to `mark_enemy`. `x` and `y` are the enemy, and `guns` lists the guns that can hit it where it is now. If that is empty, tell the player that it is out of reach. |
| `mark_ended` | `enemy` is marked no more: the player took the mark away or marked another, it is wrecked or has left, or nothing shows it to the player any more. |
| `enemy_hurt` | A crew, slag, a gun, a mortar, a fighter, a mine or a storehouse that blew up hurt an enemy. One of `crew`, `zone` and `building` says which, and the others are `null`. For a fighter or a mine all three are `null`, and there is also `fighter` or `mine`, which is left out otherwise. Nothing is said of an enemy that the player does not see. |
| `enemy_wrecked` | Follows the `enemy_hurt` that left an enemy with no `health`. If it was marked, `mark_ended` comes between the two. It is gone. If the player did not see it, neither event comes, and only `left` goes down. |
| `wave_beaten` | The last enemy of a wave is wrecked and none is still to come. `wrecked_by_slag` of its `count` fell to slag, also those the player did not see. In calm, at least `rest_seconds` are left from now on, so `phase_ends_at_step` can move. |
| `wave_left` | A wave that was not beaten goes away, because the next one starts or the pad outlasted the last fall. Or the last of it is gone, and some were lobbers that walked off the map. `left` counts those, and those still to come as well. |
| `lobber_stopped` | A lobber stands still to throw. `throws_at_step` is for its first shell, unless a warning or a fall keeps it quiet then. In that case it throws once salvage has begun. It comes again if it walked on and stopped once more. |
| `lobber_threw` | `x` and `y` are the lobber, and `target_x` and `target_y` where the shell lands at `lands_at_step`. `shells` is how many it has left. |
| `lobber_shell_landed` | `x` and `y` are where. `hit` is false if it missed. If it hit, the next event says what: `enemy_hit_fighter`, `enemy_hit_crew`, `wall_struck`, `enemy_hit_building` or `enemy_hit_pad`, with `enemy` for the one that threw it, which may be gone by then. |
| `lobber_turned` | It has thrown its last shell and walks away. |
| `lobber_left` | It walked off the map, and is gone. Not sent if the player did not see it. |

`cover` is `none` when no shield reached that far, `broken` when one was broken earlier, `setting_up` when one was not ready in time, and `failed` when this slag broke it.

Reasons for `order_refused`: `wrong_step`, `run_over`, `outside_map`, `no_such_crew`, `no_such_pile`, `no_such_shield`, `crew_down`, `crew_not_down`, `crew_resting` (it has gone without food for too long), `crew_leaving` (a relief crew on its way home), `relief_crew` (it does not stay, so it gets no upgrade), `too_early` (for an order, before the calm of its first fall), `one_order_a_fall`, `not_calm`, `top_level` (there is no level after this one), `nothing_to_repair`, `belt_is_cut` (a crew has to mend it before it can move), `belt_splits` (others leave it, so it can't move), `same_belt` (one runs that way already), `not_enough_metal`, `not_enough_rare_metal`, `not_seen`, `no_such_kind`, `no_such_building`, `tile_taken` (by another building, a belt, a memorial or the pad, or for a mine, by another mine), `molten_slag` (under a building or a memorial, or where a road should start, bend or end), `too_steep` (for a building or a memorial), `no_deposit` (for a drill), `no_such_belt`, `wrong_goods` (the first building makes nothing that the second takes, a crew was sent for a charge where none are made or kept, or a building that is neither a gun nor a mortar was told to load with powder), `no_route`, `not_now` (no belts in a fall or the salvage, but see `wait_and_move`, and no end to a run that is not safe yet), `has_charge` (a crew carries only one), `no_way_there`, `no_such_memorial`, `already_placed`, `not_placed` (the memorial has no place yet), `already_built`, `no_such_upgrade`, `already_fitted`, `needs_first_step`, `out_of_use` (a building that is broken or not finished gets no upgrade), `not_at_pad`, `no_such_site` (also for one nobody has found, and for a nest or pods), `site_ended` (broken or turned already, also for a nest), `turned_this_fall` (the second visit must wait for the next fall), `site_guarded` (the machines are out), `no_such_question` (it is not open), `no_such_answer`, `no_such_road`, `already_set_up`, `cannot_move`, `nothing_to_lay` (every tile has a road already, or is on the pad), `no_such_truck`, `truck_taken` (somebody drives it), `truck_broken`, `not_driving`, `too_late` (for a beacon, slag is falling already or calm has not come yet, and for a wall, it is neither calm nor salvage), `no_such_side`, `no_such_fighter`, `too_many_fighters` (those on order count), `no_such_mender`, `too_many_menders` (the same), `switched_off` (the feature is off, or nobody can call the proving fall in this region), `not_secured_yet`, `waves_to_come`, `no_wave_announced`, `not_on_the_way` (of a wave that is here or announced), `too_close_to_pad` (enemies stop before they get there), `too_many_mines`, `enemy_near` (one the player sees would be in the blast already), `no_such_mine`, `not_on_card` (a training that this calm does not offer), `too_many_trainings`, `not_trained`, `already_rallied`, `no_rally_in_calm`, `all_crews_down` (nobody can rally), `no_such_enemy` (the player sees none with this number), `nothing_marked` (there is no mark to take away), `already_schooled` (one crew a run), `not_from_start` (only crews that the run began with go to school), `not_enough_goods` (for a mine or an order, or to pay for a training or a level with) and `not_understood`. `not_secured_yet` is for calling the proving fall before the secure stage, and `waves_to_come` for calling it before enough waves are over. `not_seen` is for a shield, a building, a memorial, a beacon or the bend of a belt on ground nobody has seen. A pile nobody has found gives `no_such_pile`. `no_way_there` comes only with `walk_around`, for a place no crew can walk to, also when a memorial would stand there. `not_understood` covers an unknown type, a missing field, a fraction or a number that is far too large, and means a bug in the interface. It is also the answer to orders about roads, trucks, fetching, memorials, hiring or food while that feature is off.

## State snapshot

A read-only picture for drawing. It never holds what the player should not know, such as where slag will really land. This example shows one crew, zone and pile of several.

```json
{"seed":"-2453","step":2100,"map_size":16384,"phase":"fall","fall":1,"last_fall":3,"phase_ends_at_step":2250,"calm":null,"outcome":null,"metal":315,"rare_metal":0,"rare_metal_gathered":0,"shield_metal_cost":20,"shield_rare_metal_cost":10,"treatment_cost":5,"repair_metal_per_second":1,"repair_health_per_second":2,"damage_per_size":{"pad":15,"shield":30,"crew":50,"shield_by_blast":0},"pad":{"x":8320,"y":8320,"radius":640,"health":150,"max_health":150},"shields":[{"id":1,"x":8620,"y":8120,"radius":1024,"health":30,"max_health":90,"ready_at_step":1750}],"crews":[{"id":1,"name":"Flint","x":13580,"y":11606,"target_x":13580,"target_y":11606,"task":"gather","can_be_treated":false,"health":100,"max_health":100}],"zones":[{"zone":1,"x":8815,"y":9526,"radius":768,"likely_size":3,"blast_radius":1536}],"piles":[{"id":12,"x":7649,"y":4118,"size":1,"metal":10,"rare_metal":9,"heat":3,"heat_percent":95,"cools_at_step":2267,"rare_metal_after_cooling":6}]}
```

- `seed` is a signed 64-bit number, the same one Godot passed in. It is text because some JSON readers round large numbers. The simulation and Planet use the same 64 bits as an unsigned number.
- `fall` out of `last_fall` is how far the run has come. With region stages, `last_fall` gets smaller once the proving fall is called or `prove_by` is known. `outcome` is `null` until the run ends.
- `can_finish` is `true` once nothing more can happen to the pad: it is the salvage after the last fall, no wave is here and no lobber's shell is in the air. The player may then end the run with `finish_run` and keep the score, or go on gathering until the salvage is over. It is left out at any other time.
- `length` is there only when maps have lengths of their own. See "The length of a run".
- `shield_metal_cost` and `shield_rare_metal_cost` are the price of the next shield.
- `calm` says how long this calm is and why, so that the screen can explain it. It is `null` in the other phases. `usual_seconds` is the length that `calm_seconds` in `phases.json` gives for this fall, and gets shorter as the run goes on. `land_percent` is how the kind of land changes it, where 100 is no change. `hard_fall_seconds` is added when the last fall hit the pad, broke a shield or put a crew down (a storehouse that explodes while slag falls counts, and fog, enemies and the hive do not), and is 0 otherwise. `seconds` is the length after all of that. It may be longer than they make it, because no calm but the first is shorter than `shortest_calm_seconds`.
- `treatment_cost` is the price of `treat_crew`, unless the crew has its own `treatment_cost`. A crew's `can_be_treated` says when that order is allowed, if there is enough rare metal.
- `repair_metal_per_second` is what a crew at work on a repair uses each second, and `repair_health_per_second` is what that second gives back. Both are for a crew that has eaten and is no specialist. Others need more or less time for the same.
- `damage_per_size` is the harm done by slag of size 1. Multiply it by the size, for example to show whether a shield would hold. `shield_by_blast` is what a shield loses for keeping a blast from what it covers, and 0 if `blast_damage_per_size` is left out of `shields.json`. Both already hold what shields lose more while power is short.
- A shield works when it has health and `step` has reached `ready_at_step`.
- While fetching is on, each crew also has `home`, which is true when it is down and was brought home to the pad, and its own `treatment_cost`. Without fetching, neither is there. Outside calm, `treatment_cost` is what the next calm will ask if nothing changes. A crew that is being carried moves along with the one that carries it.
- A crew's `task` is `idle`, `move`, `defend`, `shelter`, `gather`, `repair_pad`, `repair_shield`, `repair_building`, `repair_belt`, `repair_road`, `take_truck`, `repair_truck`, `repair_mender`, `fetch`, `carry`, `break_site`, `turn_site`, `break_nest`, `break_pods`, `raise_wall`, `build_memorial`, `fetch_charge`, `set_up_building`, `move_building`, `deliver`, `lay_mine` or `dig_up_mine`. It is there when its position equals its target.
- A crew also has a `route` while it walks with `walk_around` on, such as `"route":[{"x":7296,"y":9600},{"x":7296,"y":7808}]`. It is the straight lines still ahead, by where each one ends, so draw from the crew through each of them. The last is the target. The field is absent, not empty, when the crew is there and while the rule is off.
- `zones` holds slag that has not come down yet. Each has the same fields as `zone_forecast`. Once slag is falling, the zone that a beacon called has `radius` 0 and its real size as `likely_size`, because where and how large it lands is no longer in doubt. In a dust storm all other zones have `"size_unknown":true`, also in `zone_forecast`. `likely_size` and `blast_radius` are then the worst case, and only a watch mast, in `by_mast`, and Checked twice, in `by_check`, tell the real size before the slag lands. No other zone has those fields. In a gale each zone has `drifts_to`, also in `zone_forecast`, like `{"x":9039,"y":9526}`: where its middle would be if the slag were carried as far as it can. The slag lands within `radius` of some place on the straight line from `x` and `y` to there, so its danger is that whole strip. That includes the zone that a beacon called.
- `piles` holds metal on the ground. `size` is 0 for metal that was there before the first fall, or that a crew dropped. `heat` is the step of cooling, and `heat_percent` falls smoothly from 100 to 0. The next drop in `heat` comes at `cools_at_step`, or never if that is `null`, because the pile is cold or the run is over, and leaves `rare_metal_after_cooling` if nobody gathers before then. Slag that landed in a cold snap also has `"cracked":true`, and no other pile has that field. Slag that landed in a dust storm has `"dusted":true` in the same way. `cools_at_step` already counts the faster or slower cooling.
- `weather` is there only when there is some to tell of, so never while weather is off. `is_here` turns true as the warning of `fall` begins. The other fields depend on `kind`. Fog is like `{"fall":3,"is_here":false,"kind":"acid_fog","crew_damage_per_second":3}`, and a cold snap like `{"fall":3,"is_here":false,"kind":"cold_snap","cools_times_faster":2,"gathered_times_faster":2}`. A dust storm is like `{"fall":3,"is_here":false,"kind":"dust_storm","cooling_percent":115}`, and a gale like `{"fall":3,"is_here":false,"kind":"gale","blows_to":"west","most_drift":1536}`. `blows_to` is one of `north`, `north_east`, `east`, `south_east`, `south`, `south_west`, `west` and `north_west`, and north is towards smaller `y`. A solar flare is like `{"fall":3,"is_here":false,"kind":"solar_flare","outpost_power_percent":50,"zone_radius_percent":40}`. It is no longer in `weather` in the calm after its fall, but `power` still tells of it. In fog, a crew outside has its health divided by `crew_damage_per_second` left, in seconds, rounded up.

With scouting on, the snapshot also has `scouting`. While it is off, that field is left out.

| Field of `scouting` | What it holds |
| --- | --- |
| `seen_tiles` | How many tiles have been seen |
| `seen_percent` | The share that has been seen of the ground crews can walk to from the pad. Without `walk_around`, that is all of it |
| `goal_percent` | The share that counts as scouted. With region stages, it does not end the `scout` stage where a factory holds the region |
| `fall_slag` | The sizes of all the slag in this `fall`, added up, known from the start of calm. In a dust storm it is the most there could be |
| `hidden_zones` | How many zones have not come down yet and are not in `zones` |
| `view_number` | Another number whenever `in_view()` changes. It says nothing else |

The ground itself is in `seen()` on `SlagfallSim`, a `PackedByteArray` with 1 for each tile that has been seen, in the same order as the lists in `region()`. Read it again only when `seen_tiles` has changed.

`in_view()` is the same kind of list, with 1 for each tile the player sees at this moment: seen ground near the pad, a crew that is not down, or a building that stands, finished or not. Shields and turned machine sites do not count. Ground that is seen only because slag landed there is not in view either. The rest of the seen ground is known, but what moves there now is not. Read it again only when `view_number` has changed.

With region stages on, the snapshot also has `stages`. While they are off, that field is left out.

| Field of `stages` | What it holds |
| --- | --- |
| `stage` | `scout`, `clear`, `secure` or `settle` |
| `prove_by` | The `fall` that will be the proving fall if none is called before, or `null` until the secure stage |
| `proving_fall` | Which `fall` it is, or `null` until that is known |
| `can_call_proving_fall` | Whether `call_proving_fall` is allowed and still needed |
| `waves_before_call` | How many more waves have to be over before it is allowed |
| `player_calls` | `false` where the proving fall only ever comes by itself |

### Buildings

`buildings` is in the snapshot only while buildings are on. This is what it holds, here with two kinds that exist only for tests:

```json
{"kinds":[{"kind":"shed","width":1,"depth":1,"price":{"metal":10,"rare_metal":0},"build_seconds":5,"max_health":60,"damage_per_size":20},{"kind":"long_hall","width":3,"depth":2,"price":{"metal":20,"rare_metal":5},"build_seconds":10,"max_health":100,"damage_per_size":30}],"placed":[{"id":1,"kind":"shed","x":6784,"y":7808,"tile_x":26,"tile_y":30,"width":1,"depth":1,"health":60,"max_health":60,"ready_at_step":170,"refund":5}]}
```

- `kinds` is what the player can build, from `buildings.json`. `width` is in tiles along `x` and `depth` along `y`. `price` is what one costs now. `usual_metal` is there only while that is the lower price of the first one, and says what every later one costs.
- A kind that makes goods also has `makes`, and `on_deposit` if it is a drill. A generator has `powers`, the number of shields it is enough for. A watch mast has `mast`, such as `{"reach":2048,"exact_seconds":15,"shows_spot":true,"shows_size":true}`, with how far from its middle it sees, how long before the slag, and what it tells besides the zone.
- `placed` is what stands on the map. `x` and `y` are the middle, and `tile_x` and `tile_y` the first tile. `refund` is the metal that removing it would give back now, without that of its belts. A building is finished when it has health and `step` has reached `ready_at_step`.

A gun has more. Its kind also has `setup_seconds`, `reach` from its middle, and `damage_per_second`. One that stands also has `setup_steps_left`, which is 0 once it is set up and counts on a crew that has eaten and is no specialist, `carried_by`, the crew that is on its way with it or `null`, `reach`, which includes its part, and `target`, the enemy it shoots at now or `null`. While it shoots at a nest of the hive, it also has `nest`, the id of that nest. While guns can load with powder, the kind also has `powder`, like `{"goods":"powder","goods_each":5,"damage_per_second":20}`, where the damage is that of a loaded gun. One that stands has `powder` like `{"on":true,"loaded":false}`: whether it may load, and whether it is loaded now. `"missed":true` says that it found too little powder in the wave that is here, and asks again only in the next one or after it was moved. It is left out otherwise. The other kinds have none of these. `move_spot(building, x, y)` on `SlagfallSim` is `building_spot` for a gun that stands already, and empty for any other building. It also says `no_way_there`, as the order does.

A mortar has `mortar` instead, in its kind and where it stands. In the kind it holds the numbers from `mortars.json`: `setup_seconds`, `nearest`, `reach`, `shot_every_seconds`, `flight_seconds`, `damage`, `blast_radius`, `goods`, `goods_each` and `holds`. This is one that stands:

```json
{"id":3,"kind":"mortar","x":7424,"y":5632,"tile_x":28,"tile_y":21,"width":2,"depth":2,"health":40,"max_health":40,"ready_at_step":620,"refund":2,"mortar":{"setup_steps_left":0,"carried_by":null,"powder_on":true,"powder":3,"has_powder":true,"loaded_at_step":0}}
```

- `setup_steps_left` and `carried_by` are those of a gun, and `move_spot` works for it too.
- `powder_on` is what `set_gun_powder` says, `powder` is how much is in its store, and `has_powder` is whether it can get enough for its next shell, from there or from a storehouse.
- A mortar where no belt ends, and that no storehouse reaches, gets no powder, so say so before the player pays. `belt_ends`, the `belts` of the snapshot and the `reach` of a storehouse tell.
- It does not shoot before `loaded_at_step`, which is 0 until its first shot.

The kind of a storehouse has `store`, like `{"goods":["powder"],"holds":30,"reach":1024,"explodes":"powder","explosion_radius":512,"damage_each":1}`. `damage_each` is for each piece of `explodes` in it. Both distances count from its middle: `reach` to the middle of a mortar or the pad, and `explosion_radius` to the nearest part of another building. What lies in one that stands is in `chains`.

For a preview under the player's finger, `building_spot(kind, x, y)` on `SlagfallSim` gives the same `x`, `y`, `tile_x`, `tile_y`, `width` and `depth` for a building that is not placed yet. Its `refused` is the reason an order to place it there now would be refused, or `null`. A bad place is named before a price that is too high. It changes nothing, and gives an empty `Dictionary` if there is no such kind.

### Machine sites

`sites` is in the snapshot only while machine sites are on. It is a list of the ones the player has found. This is one of them:

```json
{"id":5,"x":8064,"y":7808,"kind":"repair_bay","state":"working","health":100,"max_health":100,"half_turned":true,"can_turn_now":false,"break_seconds":6,"turn_seconds":4}
```

- `id` is the site's place in the region's list of sites, so the numbers have gaps.
- `kind` is `depot`, `guard_post`, `repair_bay` or `factory`. `state` is `working`, `broken` or `turned`.
- `half_turned` is true after the first of the two visits. `can_turn_now` says whether `turn_site` would be allowed now. It is false while machines are on guard, even if the player has not found the guard post they come from.
- `break_seconds` and `turn_seconds` are how long a crew works once it is there. Turning takes two visits of that length.
- A crew is inside a site when it stands still on the same tile. `crew_saved` with the reason `shelter` is also for a crew inside a site.

### People

`people` is in the snapshot only while people are on. It is one list of everyone in the crews. This is one of them:

```json
{"id":9,"crew":3,"given_name":23,"family_name":16,"job":20,"reason":2,"habit":4,"hurt_worst":false,"moments":[{"type":"hit","fall":1}]}
```

- `given_name`, `family_name`, `job`, `reason` and `habit` are numbers from 1 in the lists of `game/text/people.csv`. A `given_name` of 7 is the key `people.given.7`.
- `hurt_worst` is true while the crew is down, for the one person who was hurt worst.
- `moments` is what happened to that person, the oldest first, and at most `most_moments` of them. Each has the `fall` it happened in. Its `type` is `hit` for someone who was hit and stayed standing, or `down` for someone who went down and got up again. While fetching is on, it can also be `carried` for someone who went down and was brought home by `crew`, which takes the place of `down`, or `carried_other` for someone who helped to bring `crew` home. While loss is on, it can be `lost_someone`, with the `given_name` and `family_name` of the one who died, or `joined` for someone who came to `crew` later. Those two never make room for smaller news. Skip a `type` you do not know, because more will come, with other fields.

### Loss

While loss is on, each crew has `in_danger`, which is true when it could lose somebody in the next fall, or in this one, if it is left where it is. The fall in which it went down never counts, so a crew that enemies put down in a calm can lose nobody in the coming fall, only in the one after, and `in_danger` is true from the start. It is false for the crew that gets first aid, which is up before that. The snapshot also has `memorials`, one for each fall in which somebody died, whether anyone has built it or not. This is one of them:

```json
{"id":1,"fall":2,"people":[{"given_name":31,"family_name":17}],"metal_cost":5,"tiles":2,"place":null,"built_percent":0,"built":false}
```

`people` holds everyone who died in that fall, the first to die first. `metal_cost` is its price, and `tiles` is how long each side is. `place` is `null` until the player gives it one, and then holds the middle in `x` and `y` and the first tile in `tile_x` and `tile_y`. Draw the memorial once `built` is true, and a building site before that.

For a preview under the player's finger, `memorial_spot(x, y)` on `SlagfallSim` answers like `building_spot`. It is empty while loss is off.

### Upgrades

The snapshot has `upgrades` only while they are on. This example is from a recording with prices of its own.

```json
{"crew_speed_per_second":384,"parts":[{"upgrade":"tuned_dome","on":"shield","needs":null,"metal":0,"rare_metal":0,"radius":1177,"damage_per_size":24,"blast_damage_per_size":12},{"upgrade":"wide_dome","on":"shield","needs":"tuned_dome","metal":2,"rare_metal":1,"radius":1536,"damage_per_size":30,"blast_damage_per_size":15},{"upgrade":"braced_dome","on":"shield","needs":"tuned_dome","metal":2,"rare_metal":1,"radius":1024,"damage_per_size":15,"blast_damage_per_size":7},{"upgrade":"padded_suit","on":"crew","needs":null,"metal":0,"rare_metal":0,"speed_per_second":422,"hot_gather_percent":100,"damage_per_size":40},{"upgrade":"runner_frame","on":"crew","needs":"padded_suit","metal":1,"rare_metal":1,"speed_per_second":576,"hot_gather_percent":100,"damage_per_size":50},{"upgrade":"plated_suit","on":"crew","needs":"padded_suit","metal":1,"rare_metal":1,"speed_per_second":345,"hot_gather_percent":100,"damage_per_size":30}],"fitted":[{"on":"shield","id":1,"upgrade":"tuned_dome"},{"on":"crew","id":2,"upgrade":"padded_suit"}]}
```

- `parts` holds everything that can be fitted, in the order to show it. `on` is what it is for. `needs` is the part that must be fitted first, or `null` for a first step. The parts that need the same one are the choice.
- `speed_per_second` is there for a crew and `radius` for a shield. With `damage_per_size`, they are the numbers a crew or shield has with that part, not what is added. `hot_gather_percent` is there for a crew too: how fast it gathers while the pile's `heat` is above 0, where 100 is as usual. A crew that gathers 1 a second gathers 1 and 2 in turn at 150.
- `crew_speed_per_second` is the speed of a crew with no part.
- A part for a building has the `kind` it fits. `work_percent` is how fast that building then works, and `takes_percent` how much it uses for the same goods, rounded up, where 100 is as usual for both. `damage_per_size` is what slag does to it. The part for the beacon has `reach`, how far every beacon then calls, and `hold`, the total forecast size it then takes. It has a `kind` only if a building of that kind sells it, and not the outpost. A part for a gun has `on` `building` and its `kind`, and instead of those numbers `reach`, `max_health` and `damage_per_second`, without powder. A loaded gun does as many times more as its kind says. A part for a fighter has `reach` and `max_health`.
- `fitted` holds the newest part of each crew, shield and building that has one, and those of the beacon and of all the fighters, with the id 0. Use it to choose the model. Crews, shields and buildings count their ids apart, so look at `on` too.
- A shield's own `radius` in the snapshot already includes its part. `damage_per_size` at the top of the snapshot is for a crew or shield with no part. A part for a shield counts for blasts too: its `blast_damage_per_size` takes the place of `shield_by_blast`.

### Power

`power` is in the snapshot only while power is on, here with too little of it:

```json
{"supply":1,"needed":2,"is_short":true,"short_damage_percent":200,"weakened_by_flare":true}
```

- There is enough for `supply` shields, and `needed` use it now. While `is_short` is true, every shield loses `short_damage_percent` of what it would lose otherwise, so 200 is twice as much. While a solar flare takes some of the outpost's power, there is also `"weakened_by_flare":true`, which `supply` already counts. It lasts until the next warning. At all other times that field is left out.

### The beacon

`beacon` is in the snapshot only while beacons are on. This is what it holds:

```json
{"metal_cost":5,"reach":1500,"hold":5,"standing":{"x":8033,"y":7750,"reach":1500,"takes":[3,4],"size":5,"blast_radius":2560,"largest_size":6,"largest_blast_radius":3072,"would_hurt_pad":true}}
```

- `standing` is `null` when there is no beacon. Its `reach` is how far it calls from there, which is further beside a nest of the hive.
- `takes` holds the zones it calls from where it stands, nearest first. In calm there is no forecast yet, so it takes nothing. If it called nothing, it takes nothing for the rest of the fall either, even if a crew then uncovers a zone.
- While zones are rough areas, `may_take` holds more zones, nearest first: those that it may call, because nobody can tell yet whether they are in reach. Then `takes` and `size` hold only what it is sure to call, which may be nothing and 0, and `largest_size` counts as much of `may_take` as it can hold. `may_take_percent` is how many of `may_take` it calls on average, in hundredths, as far as the areas tell: 150 means one or two. Left out when there are none.
- `size` is the sizes of `takes` added up, and `blast_radius` is that of the one piece they become. `largest_size` and `largest_blast_radius` are the most it can be, worked out from the forecast alone. When the two sizes differ, show both. In a dust storm, `size` is the least it can be, and the beacon counts every zone as the largest size when it works out what it can hold. In a shower, any of the zones it takes may hold the huge piece, so `largest_size` counts it.
- `would_hurt_pad` says whether a piece of any size it can have, from the forecast alone, would get through to the pad, with everything as it is now, counting the shields and generators that will be ready when the fall begins. It also counts what the piece does on its way, such as breaking a generator. Walls count too, with what they would stop and what they would trap. Other slag may weaken the shields first, and crews may move. In a gale it is true if any place that the piece could be carried to is bad for the pad, and `drifts_to` is the furthest of them. Without a gale, or if it takes nothing, that field is left out.
- Once slag is falling, `takes` still holds every zone it called, although only the first is left in `zones`. Both sizes are then what the piece really weighs.

For a preview under the player's finger, `beacon_spot(x, y)` on `SlagfallSim` gives the same fields as `standing` for a beacon that is not placed yet. Its `metal` is what the order would cost now, 0 for a move, and `refused` is the reason it would be refused, or `null`. It changes nothing, and gives an empty `Dictionary` while beacons are off.

### Slag walls

`walls` is in the snapshot only while walls are on. This is what it holds, here with one of its eight sides:

```json
{"max_health":60,"most_without_trap":20,"trapped_sizes":2,"damage_per_size":15,"crumbles":40,"metal_per_second":2,"health_per_metal":6,"health_per_slag_metal":12,"leans_to":4,"sides":[{"side":3,"x":7777,"y":8863,"health":60,"to_crumble":0,"traps_with":7,"would_trap_with":7,"slag":null}]}
```

- `sides` always has all eight. Side 0 is towards larger `x`, and each next one is an eighth of a turn towards larger `y`. A wall with no `health` is not there, and `x` and `y` are where it would stand.
- `most_without_trap` is as far as a wall can go without trapping blasts.
- `traps_with` is the wall across the pad if the two trap blasts as they stand now, or `null`.
- `would_trap_with` is the wall across the pad if that one is strong enough already. Raising this one above `most_without_trap` then traps blasts. Say so before the player orders it.
- `slag` is the pile a crew would build from now, or `null`. It is the nearest slag that fell on that side and has no rare metal left, because it is cold or a crew took it out. That can change at any step, also in the middle of salvage or while a crew works. Metal that was there from the start does not count.
- A crew spends `metal_per_second`, and adds `health_per_metal` for each from the store, or `health_per_slag_metal` for each out of slag. Work goes on once a second.
- `damage_per_size` is what slag of size 1 takes off a wall. A wall holds if it has more than that times the size. With exactly as much it falls, but still stops the whole blast. A trapped blast never meets a wall.
- `crumbles` is what every wall loses in each calm.
- `to_crumble` is how much of its `health` a wall still loses in this calm, once the wave is beaten or the calm is over. It is 0 at any other time. Harm from enemies comes off it first.
- `leans_to` is the side of the latest `fall_leans`, and `null` from the start of salvage until the next calm.

### Goods and belts

`chains` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"deposits":[{"id":1,"goods":"sulphur","x":10368,"y":7808,"left":0,"held":12,"building":1},{"id":2,"goods":"sulphur","x":4224,"y":10880,"left":300,"held":300,"building":null}],"works":[{"building":1,"makes":"sulphur","state":"empty","lacks":null,"stocks":[{"goods":"sulphur","count":0,"holds":10}]},{"building":2,"makes":"powder","state":"stopped","lacks":"sulphur","stocks":[{"goods":"sulphur","count":0,"holds":10},{"goods":"powder","count":0,"holds":10}]}],"pad":[{"goods":"powder","count":6,"holds":20}],"belts":[{"id":1,"from":1,"to":2,"goods":"sulphur","route":[{"x":10624,"y":8064},{"x":10624,"y":9856},{"x":10112,"y":9856},{"x":10112,"y":8064},{"x":9600,"y":8064}],"tiles":17,"goods_an_hour":0,"goods_a_fall":0,"cuts":[{"x":10624,"y":8320}],"ready_at_step":173,"waits":false,"refund":0},{"id":2,"from":2,"to":null,"goods":"powder","route":[{"x":9344,"y":8064},{"x":8832,"y":8064}],"tiles":1,"goods_an_hour":0,"goods_a_fall":0,"cuts":[],"ready_at_step":133,"waits":false,"refund":0}]}
```

- `deposits` is what lies in the ground: how much is `left`, how much it `held` at first, and the drill on it as `building`, or `null`.
- `works` has one entry for each drill and workshop. `state` is `working`, `slow`, `stopped`, `empty` for a drill on an empty deposit, or `out_of_use` for a building that is broken or not finished. `lacks` names the goods that a slow or stopped building is short of. If it is `null` there, what the building makes has nowhere to go. `"slowest":true` says that it holds up the rest of a line to the pad in the long run. It is left out otherwise.
- `pad` is what the landing pad keeps.
- `belts` is what has been laid. `route` holds both ends and every corner, so draw straight lines between them. `waits` is true for one ordered in the salvage until the calm begins; `ready_at_step` is then when it will be ready if the calm begins on time. `tiles` is the length between the two buildings, and `cuts` holds the middle of each tile where it is cut. `goods_an_hour` is what it carries now, and `goods_a_fall` is how many it carries from one calm to the next in the long run, if the calm is as long as usual. What lies in the stores now makes no difference to it, and nor does a full pad or how much is left in the ground. It is 0 while the line is cut or a part of it is broken, not finished or dug out, and for a belt to a building that only fills up, such as a storehouse. `"slowest":true` says that the belt holds up the rest of a line to the pad, because it carries all it can. It is left out otherwise. `refund` is the metal that taking it up would give back now. The simulation does not know where each item is, so items on a belt are only for show.
- Only while splits are on, `split_metal` is what a split costs on top of its belt, and `belt_refunds` has the `metal` that all belts of a `building` give back together when it is removed. That can be more than the sum of their `refund`, because a stretch that two of them share is paid back once neither needs it. It can also be less, when that stretch is cut. A belt that leaves another one has `split`, with that `belt` and the place `x`, `y`. Its `route` starts there, `tiles` and `cuts` leave out the way that it shares, and `from` is the building where the goods start. `goods_an_hour` counts only what reaches its own end, so on a shared stretch add up the belts that use it. `first` is there, and `true`, for a belt that comes before the others from `from`. A belt with no cut of its own can stand still because of a cut before the split.

While storehouses are on, `chains` also has `stores`, with one entry for each, like `{"building":3,"stocks":[{"goods":"powder","count":10,"holds":30}]}`. It can blow up as soon as `count` for powder is more than 0.

While the player drags a belt, `belt_route(from, to, bend)` on `SlagfallSim` gives the `route`, `tiles` and `metal` it would have. `moves` is the id of the belt that would move, with `metal` only what that costs more and `refund` what comes back, or `null` for a new belt. `refused` is the reason an order to lay it now would be refused, or `null`. `to` is `null` for the pad, and `bend` is a `Vector2i` or `null`. The route is there even when there is too little metal or it is the wrong moment. `belt_ends(from)` lists what a belt from this building could go to, with `null` for the pad. `split_route(belt, at, to, bend)` does the same as `belt_route` for a belt that leaves another one near `at`, a `Vector2i`, and is empty while splits are off. Use `belt_ends` with the `from` of that belt. None of them changes anything.

### Belts that wait and move

This is off for now. `wait_and_move` in `belts` of `chains.json` switches it on, and then `chains` in the snapshot has `"wait_and_move":true`.

- In the salvage, `lay_belt` pays for a belt that waits. It is laid as the calm begins, and carries nothing until it is ready. This is refused in the salvage after the last fall, because no calm follows.
- Until the calm, changing one's mind costs nothing: taking up a belt that waits gives its whole price back. If a building at its end is removed, the belt goes too, for its whole price. If that building is only broken, the belt is laid as usual.
- `lay_belt` between ends that have a belt already moves that belt, and keeps its id. Without `wait_and_move` it lays a second one beside it. A belt that waits can move in the salvage and settles the whole difference in price. One that is laid moves only in the calm, costs what the new route costs more, and gives nothing back for a shorter one.
- A belt that moves carries nothing until it is ready again. Goods count as in the buildings until they arrive, so none are lost.
- A cut belt can't move before a crew has mended it.
- While splits are on, a belt that others leave can't move, and `split_belt` is not allowed in the salvage. No second belt is laid between the same ends, also not one that leaves another: that gives `same_belt`.

### Blueprints

A blueprint is a group of buildings and the belts between them. It is not in the snapshot, because the simulation keeps none: the interface holds them, and sends one with each `place_blueprint`.

- `buildings` holds the `kind` of each and where its middle is, counted from the middle of the blueprint. That middle goes on the nearest place where four tiles meet, so the parts keep their places to each other. Only a drill may shift, onto the deposit under it.
- `belts` holds `from` and `to` as places in that list, counted from 0. `to` is `null` for the landing pad. It must be given. Belts have no bend and find their own way when they are laid, and one that left another becomes a whole belt of its own. A blueprint without belts can leave out `belts`.
- Each part follows the rules of a single one. As `lay_belt`, a blueprint with belts is allowed only in the calm and the warning. With `wait_and_move` it is allowed in the salvage too, except after the last fall, and its belts wait.
- All or nothing: if one part does not fit, or the metal does not pay for them all, `order_refused` gives the first reason and nothing has changed. Otherwise there is a `building_placed` for each building and then a `belt_laid` for each belt.
- One with no buildings, more parts than `most_parts` in `blueprints.json`, or a belt to a building that is not in it is `not_understood`. So is one with a field that is not listed here, such as a name, or with a number that is not whole. Godot reads every number in JSON as one with decimals, so turn those of a blueprint that was kept as JSON back into `int` first.

`blueprint_of(buildings)` on `SlagfallSim` takes the ids of buildings and gives a blueprint of them, with the belts that join them to each other and to the pad. It is empty if one of them does not exist or there are too many.

For a preview, `blueprint_spot(blueprint, x, y)` gives `buildings`, each like the answer of `building_spot`, `belts`, each like that of `belt_route`, and `metal` and `rare_metal` for all that fits. Each part has its own `refused`, which never names a price, and the last `refused` is the reason an order would be refused, or `null`. A belt whose building does not fit has the reason `no_such_building`. It changes nothing. Finding a way for every belt takes a while, so ask again only when the place moves by a tile. Both are empty while blueprints are off. `blueprint_spot` is also empty for a blueprint that would be `not_understood`.

### Hiring

While hiring is on, a crew that was hired has `food`, which is `fed`, `hungry` or `resting`, and `food_runs_out`, which is true when the next calm has nothing for it as things are now. The crews of the start have neither. The snapshot also has `hiring`:

```json
{"metal_cost":10,"rare_metal_cost":0,"rations":0,"ration_metal_cost":2,"keeps_fed":true,"rations_per_crew":1,"eaten_each_calm":1,"calms_left":0,"calms_left_with_one_more":0}
```

`metal_cost` and `rare_metal_cost` are the price of the next crew, and `ration_metal_cost` that of one ration. `rare_metal_cost` falls when metal has to be carried home from then on. `rations_per_crew` is what one more crew would eat each calm, and `eaten_each_calm` what all hired crews eat now. `keeps_fed` says whether the outpost buys what is missing. `calms_left` is how many calms the rations last if no more come, and `calms_left_with_one_more` the same with one more crew. Before the first hire `calms_left` is `null`, because nobody eats. Both are `null` if crews need no rations.

### Levels

While levels are on, a crew that came with a level or went to foreman school has `specialist`, which is `gatherer` or `builder`. The snapshot also has `levels`:

```json
{"level":2,"top_level":3,"next":{"metal_cost":6,"rare_metal_cost":0},"specialists":[{"specialist":"gatherer","gather_percent":200,"build_percent":50},{"specialist":"builder","gather_percent":50,"build_percent":200}]}
```

`next` is the price of the next level, or `null` at the top. `specialists` says what the player can pick and how fast each works, in percent of a crew of the start. Work takes whole steps, so a crew builds exactly as fast as it says only at some numbers, such as 50, 100, 125, 200 and 250.

While goods can pay for part of a level, `next` also has `with_goods`, like `{"metal_cost":45,"goods":"powder","goods_cost":15}`. That is the other price, on top of the same `rare_metal_cost`. What the outpost has is in `pad` in `chains`.

### Orders for supplies

`supply_orders` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"goods":"powder","count":4,"metal":30,"first_fall":2,"refused":null,"guns_need":0}
```

- `count` of `goods` is what an order takes from the outpost, and `metal` what it brings if the player picks that.
- `refused` is the reason an order to fill one now would be refused, or `null`.
- `guns_need` is how much of the same goods guns will take from the outpost for the next wave. `mortars_need` is how much would still fit in mortars, and is left out while mortars are off. Both are for a warning beside the order, and never stop it.

A relief crew has `relief` in `crews`, which no other crew has: `here`, `leaves_soon`, or `goes_home` once it takes no more orders.

### Menders

`menders` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"metal_cost":10,"ready_seconds":2,"most":2,"max_health":30,"damage_per_size":30,"metal_floor":44,"seconds_per_crew_second":2,"jobs":["belts","walls"],"on_order":[],"all":[{"id":1,"x":8320,"y":8320,"health":30,"target_x":10624,"target_y":8320,"job":"belts","mends":{"kind":"belt","id":1},"lacks_metal":false,"sheltered":false,"down":false}]}
```

- `most` is how many there can be. Those `on_order` count towards it, and each says its `job` and when it is there.
- `seconds_per_crew_second` is how long a mender needs for what a crew mends in a second.
- `jobs` are those that this game has something to mend for. Any other is refused as `switched_off`.
- `mends` is what a mender works on or flies to, as in `mender_sets_off`, and `null` while it goes home, is at home or is down. It is at work once `x` and `y` are `target_x` and `target_y`.
- `lacks_metal` is true while it waits for metal above the floor.
- One that is `sheltered` is at home, and slag does nothing to it. One that is `down` lies at `x` and `y`, and `repair_mender` is allowed.

### Questions

`questions` is in the snapshot only while the feature is on. This is the audit as it waits for an answer:

```json
{"open":{"question":"audit","stake_metal":20,"first_fall":3,"last_fall":3},"audit":null}
```

- `open` is `null` when nothing waits. `first_fall` and `last_fall` are the falls that count.
- `audit` is `null`, `{"state":"running","first_fall":4,"last_fall":5}` or `{"state":"prize_waiting"}`. While the prize waits, `shield_rare_metal_cost` is 0. If the pad is lost during an audit, the run ends without an `audit_failed`, and the last snapshot still says `running`.

The game does not stop for a question, so the interface may leave one out, for example in a player's first run.

### Roads

`roads` is in the snapshot only while roads are on. This is what it holds:

```json
{"metal_per_tile":2,"repair_metal_per_tile":1,"speed_percent":200,"open":[2006,2007,2008,2009],"cut":[2010,2011,2076,2077]}
```

- `open` and `cut` hold every tile with a road, in order. Tile `x`, `y` is number `y * 64 + x`, as in the lists of the land, and so are the `tiles` in events.
- Two tiles of road that touch, also at a corner, are joined, unless a cliff is between them.

For a preview while the player drags, `road_plan(x, y, to_x, to_y, bend)` on `SlagfallSim`, where `bend` is a `Vector2i` or `null`, gives the new `tiles`, their price as `metal`, and `refused`, the reason an order to lay the road now would be refused, or `null`. It changes nothing, and gives an empty `Dictionary` while roads are off.

### The hive

`hive` is in the snapshot only while the hive is on. This is what it holds:

```json
{"nests":[{"id":5,"x":8064,"y":7808,"first":false,"health":120,"max_health":300,"eats_pile":null,"eats_at_step":null,"metal":40,"rare_metal":0},{"id":6,"x":9088,"y":3968,"first":true,"health":450,"max_health":450,"eats_pile":null,"eats_at_step":null,"metal":80,"rare_metal":10}],"pods":{"x":9088,"y":4736,"health":45,"max_health":45},"watcher":{"state":"watching","x":4224,"y":8576,"stopped_within":256,"flight":{"nest":6,"x":9088,"y":3968}},"tactics":[{"tactic":"breaking","last_share":100,"answered":false,"growing":true,"grows_nothing":false,"harm_percent":100,"percent_once_hatched":50},{"tactic":"guns","last_share":0,"answered":false,"growing":false,"grows_nothing":false,"harm_percent":100,"percent_once_hatched":150}],"hit_radius":512,"beacon_within":512,"crew_damage_per_second":2,"crew_stops_at":20}
```

- `nests` holds those the player has found, also broken ones, with `health` 0. In the salvage, `eats_pile` is the pile a nest will eat at `eats_at_step`. It takes another as soon as a crew begins to cut that one. Both are `null` when it is not about to eat a pile the player can see. `metal` and `rare_metal` are what it leaves on the ground once it is broken.
- `pods` is `null` when none grow or nobody has seen the place. They stand 3 tiles from the First Nest, or nearer where the land is too steep. They live on if the nest beside them is broken while another still stands.
- `watcher` is `null` from the fall to the next calm, and while it is over ground nobody has seen. `state` is `watching`, `flying_home`, `home` or `stopped`. Only one that is flying home can be stopped, by any crew within its `stopped_within`, and with 0 by nobody. `flight` tells where it will fly, or flies now, in a straight line from `x` and `y`, so that the player can choose a place to wait for it. If the player has found the nest it flies to, `nest` is its id, and `x` and `y` are its place. If not, `nest` is `null`, and `x` and `y` are only one tile further on its way. `flight` is `null` once it is home or stopped. It may fly faster than a crew runs.
- `tactics` holds each tactic the hive has seen. `last_share` is its part of the last lesson in percent. `answered` says whether the hive has the answer to it now, and `growing` whether that grows in the pods. `grows_nothing` is true from the calm until the next one if the tactic did the most harm in the fall before, but no pods grow because of it. `harm_percent` is how much of its usual harm the tactic does. For `breaking` it can be more than 100 while the hive answers `guns`, and the other way round. `percent_once_hatched` is what `harm_percent` will be when the pods that grow now have hatched, and `null` while none grow. Both are in the list as soon as either number is not 100, even if the player has never used that tactic, so that the player can be told both halves before and after the pods hatch.
- Slag that comes down within `hit_radius` of a nest hits it. A beacon within `beacon_within` of a nest calls from further, and what it called hits the nest too.
- A crew at work on the hive loses `crew_damage_per_second`, and stops by itself when it has `crew_stops_at` left.

### Trucks

`trucks` is in the snapshot only while trucks are on. This is what it holds:

```json
{"truck_metal_cost":15,"road_speed_percent":300,"open_speed_percent":150,"damage_per_size":15,"placed":[{"id":1,"x":8320,"y":8320,"health":60,"max_health":60,"driver":null},{"id":2,"x":8320,"y":8320,"health":60,"max_health":60,"driver":2}]}
```

- `placed` has every truck there is, with broken ones. `driver` is the id of the crew that drives it, or `null`.
- `truck_metal_cost` is the price of the next one, and `truck_rare_metal_cost` what it costs besides, left out if that is none. `road_speed_percent`, `open_speed_percent` and `damage_per_size` are the numbers from `trucks.json`.
- `fill_up` is there, and `true`, only once trucks that are not full go on to other piles by themselves.

### Vents

`vents` is in the snapshot only while there are some on this map:

```json
{"from_fall":2,"rare_metal":30,"places":[{"x":4353,"y":9625},{"x":6919,"y":11869}],"pile":20,"closes_at_step":1000}
```

- `places` never change, so show them from the start. `from_fall` is the first fall that opens one, and `rare_metal` what it holds each time.
- `pile` and `closes_at_step` are `null` while all are closed or empty. `pile` is the one to send a crew to, and where it lies says which vent is open.

### Charges

`charges` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"goods":"powder","goods_each":2,"gather_times":4,"least_rare_metal":5,"guns_need":0,"in_ground":18,"crews":[2]}
```

- A charge takes `goods_each` of `goods`, from what the pad, a workshop or a storehouse holds in `chains`.
- `gather_times` is how many times as fast a crew empties a pile it has blown open, and `least_rare_metal` what a pile must hold to be worth a charge.
- `guns_need` is how much of `goods` guns will take from the pad for the next wave. While an announced wave is still to set off, that is one load for each gun that is set up and has its powder on, also if the pad holds less. Otherwise it is 0. Crews that shelter take charges only from what is above it. A crew that was sent takes from all of it, so guns can go short. Storehouses hold nothing back.
- `mortars_need` is there only while mortars are on, such as `[{"building":null,"mortars":1,"count":12}]`. It lists the places from which taking `goods` slows the supply of mortars, with how many `mortars` that concerns and the `count` that they still have room for together. `null` is the pad, which comes first, then buildings by id. Only a mortar counts that is not full, has its powder on and gets goods over a belt from a workshop in use. That workshop is such a place, and so are the pad and each storehouse that it also fills, unless the belt to the mortar comes first. Nothing is held back for mortars, so this is only for a warning.
- `in_ground` is how much of `goods` the deposits that have a drill still give, as the first workshop there is makes it with its upgrades, or before one stands, a workshop without upgrades. What is on its way already is not in it. It is `null` while no drill stands, and for goods that are made from more than one kind of goods.
- `crews` lists the crews that have one with them.

### Waves

`waves` is in the snapshot only while the feature is on:

```json
{"coming":{"fall":3,"last_stand":true,"timing":"through_the_fall","kind":"marcher","count":6,"to_come":6,"left":6,"route":[{"x":16256,"y":7040},{"x":10368,"y":7040},{"x":9600,"y":6528},{"x":7040,"y":6784},{"x":6784,"y":7296},{"x":6528,"y":8576},{"x":5504,"y":9600}]},"if_called":null,"here":{"fall":2,"last_stand":false,"timing":"in_calm","kind":"marcher","count":3,"to_come":2,"left":3,"route":[{"x":128,"y":5248},{"x":5504,"y":9600}]},"phase_waits_until_step":360,"enemies":[{"id":1,"kind":"marcher","x":128,"y":5248,"at_pad":false,"at_wall":null,"health":60,"max_health":60}],"reach":384,"pad_damage_per_second":1,"crew_damage_per_second":10,"wall_damage_per_second":10,"building_damage_per_second":10,"damage_per_size":50,"crew_hits_for_per_second":10}
```

- `coming` is the next wave, from a whole fall ahead until it starts, and `here` is the one that has started and is not beaten. Either can be `null`. `to_come` is how many have not set off yet, and `left` is all that are not wrecked, also those out of view. `last_stand` is true for the wave of the last stand. `if_called` is what the coming fall brings instead if the player calls the proving fall now, or `null` while they can't. `route` is the way they all walk, in straight lines from the edge of the map or the factory to the middle of the pad, though they stop at its edge.
- `phase_waits_until_step` is a step while this phase waits for the wave that is here, and otherwise `null`. The phase then goes on after `phase_ends_at_step` until the wave is beaten, but not beyond that step. In that time `phase_ends_at_step` moves on by one with every step, so say that the wave holds up the clock, and do not show a countdown at 0.
- `enemies` are those the player sees now. With scouting on, one can go out of view and come back with the same `id`. One with `at_pad` hits the pad and no crew. `at_wall` is the side of the wall that holds it up, or `null`. That one hits only the wall, which loses `wall_damage_per_second` to each. A climber on top of a wall has `"on_wall"` with the side of it instead, which is left out otherwise. One under a roof has `"covered":true`, which is left out otherwise too, and never there for one whose own roof is still up. Ground guns can't hit it. A roofback that has been at the pad has `"roof_dropped":true`. One that a solar flare has stopped also has `"stopped":true`, which is left out otherwise. It hits nothing until the salvage.
- `kinds` of a wave is there only if it has other enemies than marchers, and says how many of each set off in all, such as `[{"kind":"marcher","count":3},{"kind":"lobber","count":1}]`. `wave_forecast` and `wave_started` have the same. The `kind` beside `count` stays `marcher`.
- `reach` is how far away a marcher can hit a crew or a building, and a crew can hit any enemy. `building_damage_per_second` is what a building loses to each. `damage_per_size` is what slag of size 1 takes off an enemy. These are the numbers of a marcher. While other kinds are on, `kinds` next to them has the same for each of those, with its `max_health`, its `speed_per_second`, what it `ignores`, its `climb_seconds` if it climbs, and its `roof` if it has one. `max_health` of an enemy is always right.

### Fighters

`fighters` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"metal_cost":25,"ready_seconds":2,"most":2,"ready_at_steps":[],"max_health":60,"reach":512,"damage_per_second":15,"damage_per_size":20,"mends_per_second":10,"goes_home_under":30,"wreck_metal":10,"enemy_wreck_metal":5,"all":[{"id":1,"x":14178,"y":10972,"target_x":15326,"target_y":14588,"route":[{"x":15326,"y":14588}],"post_x":15326,"post_y":14588,"health":60,"max_health":60,"reach":512,"home":null,"sheltered":false,"enemy":1},{"id":2,"x":14045,"y":10788,"target_x":15582,"target_y":14588,"route":[{"x":15582,"y":14588}],"post_x":15582,"post_y":14588,"health":60,"max_health":60,"reach":512,"home":null,"sheltered":false,"enemy":null}]}
```

- `metal_cost` is what the next one costs now. `fighter_bought` says what was paid.
- `most` is how many there can be. While levels are on, it grows with the level of the command center. `ready_at_steps` says when each one on order is there. Both count towards it.
- `max_health` and `reach` of each fighter include its part. Those at the top are for one without.
- `post_x` and `post_y` are where the player sent a fighter last, and `target_x` and `target_y` where it is going now or stands. They differ while it is at home or on its way there. `home` then says why: `slag` or `damage`, as in `fighter_goes_home`, and is `null` otherwise.
- `route` is the way still ahead, in straight lines, and is left out once it is there.
- `sheltered` is true in the shelter, where nothing harms it and it shoots at nothing.
- `enemy` is the enemy it shoots at now, or `null`.
- `reach` is how far it shoots. At the pad it also shoots at every enemy that is there. The other numbers are those of `fighters.json`.

### Rams

`rams` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"metal_cost":37,"ready_at_steps":[],"max_health":90,"reach":700,"shove":768,"shove_every_seconds":1,"again_after_seconds":2,"damage":5,"zone_within":2000,"all":[{"fighter":2,"shoves_from_step":610}]}
```

- `all` says which of the `fighters` are rams, by their id. Where each is and its health stand there, and `enemy` is always `null` for them. `max_health` is the most health a ram has, instead of the one in `fighters`.
- `shoves_from_step` is the first step on which it can shove again.
- `ready_at_steps` says when each ram on order is there. These count towards `most` in `fighters` too, but are not in its `ready_at_steps`.
- `metal_cost` is what the next ram costs now. The other numbers are those of `rams.json`.
- An enemy that was shoved off its way is not on the `route` of its wave until it has walked back.
### Trainings

`trainings` is in the snapshot only while they are on. The numbers here are only for tests:

```json
{"card":[],"taken":["evacuation_drill","rally"],"most":2,"metal_cost":10,"rare_metal_cost":null,"instead_of_metal":null,"rally":{"ready":false,"ends_at_step":1080,"rested_at_step":1100},"drilled":[2,3],"foreman_school":null,"first_aid_course":null,"focus_fire":null}
```

- `card` is what the player can choose from now. It is empty once they have chosen, and outside calm.
- `taken` lists the governor's trainings in the order they were bought, after those that Handover notes passed on. It stays there after the run has ended. `most` is how many there can be.
- `metal_cost` and `rare_metal_cost` are the price of the next one, and `rare_metal_cost` is `null` once there can be no more. `instead_of_metal` is what can pay instead of the metal, with `goods` and `count`, or `null` if nothing can in this run.
- `rally` is `null` without that training. `ready` says whether one can be called now. `ends_at_step` is there while crews are fast, and `rested_at_step` from the call until they can walk as usual.
- `drilled` is `null` without the drill, and otherwise lists the crews it has made leave in this fall. It does nothing more for those until the next one, so the player has to watch them.
- `foreman_school` is `null` without that training. `crew` is the one that went, or `null` while the player can still send one.
- `first_aid_course` is `null` without that training. `used` says whether a crew has gone down since the last calm began, so that the next one needs treatment. One that went down in this calm before the course was bought does not count. `gets_up` is the crew that gets up as the next calm begins. It is `null` if that crew is up already, and in the last fall, because no calm follows.
- `focus_fire` is `null` without that training. `marked` is the enemy with the mark, or `null`. `guns` lists the guns that can hit it now, which is empty while it is out of reach. `reach_percent` is how far a gun reaches for it, of the `reach` that the gun has, for a ring around the gun.


### Lobbers

`lobbers` is in the snapshot only while `lobbers.json` is on. Where each one is and its health are in `waves`, like those of every enemy. The numbers here are only for tests:

```json
{"stops_within":2560,"throws_every_seconds":1,"flight_seconds":1,"damage":8,"pad_damage":3,"hits_within":256,"all":[{"enemy":5,"shells":3,"stands":true,"throws_at_step":900},{"enemy":7,"shells":4,"stands":true,"throws_at_step":900}],"shells":[{"enemy":5,"x":5504,"y":9600,"lands_at_step":900}]}
```

- `all` has those the player sees now. `stands` is true while one stands still to throw. `throws_at_step` is `null` while it walks, and in a warning or a fall. With no `shells` left it walks away.
- `shells` are those in the air, the next to land first. `x` and `y` are where each one lands.

### Lasting upgrades

`lasting` is in the snapshot only while they are on:

```json
{"upgrades":{"grace_period":1,"longer_form":1,"lost_property":1},"danger":3,"danger_adds":{"waves_percent":30,"rare_metal_percent":30,"slag":1},"passed_on":[],"familiar_face":null,"can_spare_outpost":true,"spared_until_step":null,"more_training_choices":1,"lost_property":{"pile":11,"x":14981,"y":6638,"metal":60,"gone_after_fall":2}}
```

- `upgrades` has the version of each one that this run was started with. `danger` is what the player chose before it, and `danger_adds` is what that adds to the run, all steps together. `slag` counts in every fall. The forecasts of falls and waves hold it already.
- `passed_on` has the trainings that Handover notes brought from the last run. They are in `taken` too. No event tells of them, because they are there before the first step.
- `familiar_face` is who came back from the last run, such as `{"person":1,"crew":1,"upgrade":"padded_suit","work_percent":150}`, or `null`. Their names are in `people` under that `id`, for as long as they live. They are a member of their crew like the others, and nobody's leader. `upgrade` is the part that the crew had from the start, for free. It is in `fitted` too, and `null` if this run has no such part. `work_percent` is how fast the crew gathers, builds and repairs for the whole run, against a crew of the start, and what a specialist does better multiplies it. Each second of building or repairs takes whole steps, rounded down, so 6 instead of 10 at 150. No event tells of any of this.
- `can_spare_outpost` says whether Grace period is still to come. `spared_until_step` is there while nothing harms the pad, and `null` otherwise.
- `more_training_choices` is what Longer form adds to the choices on a training card.
- `lost_property` says where it lies and what is left in it, also on ground that nobody has seen. `pile` is its `id` in `piles`. It goes away as the salvage of fall `gone_after_fall` ends, so tell the player from the start. It is `null` if there is none, or none any more.

### Mines

`mines` is in the snapshot only while they are on, and `game/data/mines.json` has them switched off. The numbers here are only for tests:

```json
{"laid":[{"id":1,"x":7343,"y":7017}],"most":2,"metal":0,"goods":"powder","goods_each":2,"bury_seconds":1,"damage":100,"hurts_most":1,"blast_radius":1000,"slag_reach":900,"path_reach":256}
```

- `laid` has every mine that lies ready, oldest first. At most `most` can. They stay after their wave, until something sets them off or a crew digs them up.
- A mine costs `metal` and `goods_each` of `goods`, from the stores at the pad. Either can be 0. A crew needs `bury_seconds` at the place, to bury one or to dig it up, and a specialist more or less.
- The first enemy to come to a mine sets it off. So does slag that lands within `slag_reach` of it, whatever its size, unless a shield stops the slag. Either way, the `hurts_most` enemies nearest to it within `blast_radius` lose `damage`, and of two at the same distance the one that came first. Mines never hurt or block anything of the player's, and never set off each other.

## Kinds of fall

`shapes.json` can switch this off. The first fall is always `ordinary`. Each one after it is `ordinary`, a `shower` of many small pieces with one huge one among them, or a `hammer`, with as few pieces as can hold the slag. The kind changes how the slag is split, never how much there is. A fall with weather or with a wave that marches through it is always `ordinary`, and the other falls of the run still have at least one shower and one hammer, if there are two of them.

From the start of calm until the last piece is down, the snapshot holds `next_fall`, with the same fields as `fall_announced`. It is left out after that, and always when this is switched off.

- `then` is the kind of the fall after that one, so the player hears of every shower and hammer a whole fall ahead. It is left out when no fall comes after it.
- `total_size` is the sizes of all the pieces added up, and `pieces` is how many there are.
- `hidden_size` is there only for a shower, and only while its huge piece is still to come. Every zone of a shower has `likely_size` 1, but one of them brings a piece of `hidden_size`. Nothing says which, so the player must be told that one will. The field goes away when that piece lands, seen or not, or a shield stops it. With a beacon, it goes away as the fall begins if the beacon called that piece, because `beacon_answered` then gives the real size.
- A piece of size 4 breaks any single shield and lands. Compare its damage with the shield's health, as for any other size, and show it before the fall. In a hammer the zones show it, but surprises still move one size from one piece to another.

### Mortar shells

`mortars` is in the snapshot only while mortars are on. `shells` are those in the air, the next to land first. `x` and `y` are where each lands, and `building` is the mortar that threw it:

```json
{"shells":[{"building":3,"x":3040,"y":1280,"lands_at_step":940,"blast_radius":900}]}
```

### Rough landing zones

`rough` in `falls.json` has the numbers, and can switch this off.

From the fall `first_fall` on, a landing zone first shows as a rough area: in `zone_forecast` and in `zones` it has `"rough":true`, and `x`, `y` and `radius` are those of the area. The whole zone lies somewhere in it, and not always in the middle. Its slag then does harm up to `blast_radius` beyond that, as for any zone, and in a gale `drifts_to` counts from the middle of the area. An area may reach past the edge of the map.

`exact_seconds` before its own slag lands, each zone becomes exact. `zone_exact` tells so, `rough` is gone, and `lands_at_step` says when the slag comes down. Falls before `first_fall` have neither field. Slag that a beacon called has neither too: it shows exactly as the fall begins.

Near a watch mast, a zone becomes exact sooner, by the mast's own `exact_seconds`, and everything else is the same: one `zone_exact`, and `lands_at_step` from then on. The middle of the rough area decides which zones are near, never the real place, so a screen can mark them beforehand. If a mast is finished or repaired later than that, the zone becomes exact at once. If a mast already sees a zone as the warning starts, its `zone_forecast` is exact, and no `zone_exact` follows. A mast does not uncover zones that scouting hides, and says nothing of them. One that it has made exact comes into view by its exact place, as any exact zone does, and no longer by the larger area.

With Checked twice, one of Tally's lasting upgrades, one zone of each fall is exact from the start of the warning. `largest_zone_checked` tells so right after the forecast, and no `zone_exact` follows. From then on that zone has `by_check`, also in `zones`, until its slag lands or a beacon calls it. It is like `{"spot":{"x":8012,"y":9630},"slag":{"size":2,"blast_radius":1024,"rare_metal":18}}`, with the same meanings as in `by_mast` below, `may_move` too.

- It is the zone with the largest real size, and of several the one whose middle in the forecast is nearest to the outpost. Only zones in view count, and one that comes into view later is never checked. Falls with exact zones have one too.
- In a shower all pieces look the same size, so it is the nearest one in view, and `slag` is left out. The huge piece stays hidden, and what Checked twice tells never says anything of it: Tally has checked the place and not the size, so a screen should say so.
- `likely_size` and `blast_radius` stay those of the forecast, as with a mast.
- A mast can still see this zone. It then tells of it as of any other, with a `zone_exact` that has both `by_mast` and `by_check`.

`crew_in_zone` and `fighter_in_zone` still come only once for each zone, so near a mast that is sooner too. For a zone that Checked twice shows they come `exact_seconds` before it lands, as if it had been rough until then. A crew or fighter that walks in later gets no warning.

A zone that a mast has made exact also has `by_mast`, such as `{"mast":1,"spot":{"x":8012,"y":9630},"slag":{"size":2,"blast_radius":1024,"rare_metal":18}}`, in the events and in `zones`, until its slag lands:

- `mast` is the building, which may be gone by then.
- `spot` is the very place where the slag comes down, also in a gale. Left out if `shows_spot` is `false` for that kind of mast.
- `slag` goes by the real `size`, which `likely_size` may miss by one, or by more in a shower or a dust storm. `rare_metal` is what it holds as it lands. Left out if `shows_size` is `false`.
- `may_move` is `true` while the beacon that stands now could still call the zone, and left out otherwise. Another zone that comes into view can change it, so go by `zones`, which is always up to date. It ends as the fall begins, and nothing else moves slag. `beacon_answered` tells what was called, and that piece has no `by_mast`.

What a mast tells of one zone can also say something of the others, which is part of what it is worth. In a gale all slag is carried alike, so a told spot narrows down how far the rest drifts. In a shower only one piece is huge, so once a mast tells which, the others are all of size 1.

Until a zone is exact, nothing tells where in its area it is, with one exception: `fall_leans` still tells the side that most slag comes from by where the zones really are. Scouting shows a zone when the area comes into view, and a crew that stops before new slag stops at the edge of the area. A beacon calls by where the zones really are, so `may_take` lists those it cannot be sure of.

### Loads

Once carrying has started, each crew in the snapshot has a `load`:

```json
{"metal":20,"rare_metal":0,"most":20,"leave_by_step":1053}
```

- `most` is what the crew can carry of both kinds together, with the truck it drives.
- `leave_by_step` is the last step to set off and be on the pad in time with this load: before the fall in a warning, and before the run ends in the last salvage. In calm it is there only for a crew so far out that the warning alone is too short for its way home, and is then before the next fall. It comes closer as the load grows, and may have passed. Otherwise it is `null`.
- `fills_up_at` is there only while a truck fills up by itself: the pile it is at or on its way to. Say so where the player looks for what the crew does.
- `metal_gathered` says what went into the load, and `load_delivered` what went into the stores.

## The length of a run

Each map is `short`, `normal` or `hard`, which decides how many falls its run has. The seed picks one, and each comes about as often. `extra_zones` and `extra_slag` of each kind of map take the place of those in `falls.json`, and say how fast its falls grow.

To show it before the start, `run_length(seed)` on `SlagfallSim` gives a `Dictionary` such as `{"kind":"short","falls":5}`. It needs no run, and is empty when `lengths.json` is switched off, and then every run has the `count` in `falls.json`. The snapshot holds the same as `length`, which never changes during a run.

Heavy falls are off for now, in `heavy_falls` in `lengths.json`. Each of the `last_falls` at the end of a map then brings more slag, but never more than its zones can hold. `extra_slag` says how much for each kind of map, in sizes, and a kind with 0 has no heavy falls. `heavy_from` stands beside `falls`, in the snapshot and before the start, and is the first of them: `{"kind":"normal","falls":8,"heavy_from":6}`. It is left out where no fall is heavy. Tell the player in the calm before that fall, when the snapshot's `fall` is `heavy_from`, because no event does. If the player calls the proving fall earlier, the run ends before some or all of them. The sizes in the forecast and in `next_fall` have the extra slag in them.

With region stages, `falls` includes the proving fall. The player may call that earlier, so `last_fall` can get smaller than `falls`. If they never do, it is the map's last fall, and `falls_to_call` and `last_fall` in `stages.json` do not count. On a map that would end too soon for the audit and one more fall, the audit is offered earlier. With 5 falls it covers falls 3 and 4.

## Saved runs

`Sim::save` gives a run as text, and `Sim::load` goes on with it as if it had never stopped, even in the middle of a fall. Only `crates/sim` reads that text, so nothing else should count on what is in it. The first line says which build made it and holds a checksum. The second has a section for each feature with its version, the rules the run started with, and its state.

- **Rules stay with the run.** Changing `game/data/` does not change a run in progress.
- **Land is not saved.** The save says whether it is flat or made from the seed, and `Sim::load` makes it again. It refuses the save if that gives another checksum.
- **A newer build opens a save if every section has the version that it knows.** The run keeps the rules it started with.
- **For now, the game also ends a run when the rules in `game/data/` have changed.** Playtests try one rule at a time, so an old run must not go on under the old rule. Parts of upgrades that are off do not count. `load_run` checks this, not `Sim::load`. This ends with the first build that has more than one region. From then on, every raised version needs a step that upgrades older saves. From the first public release on, that is a promise to players.

In Godot, `SlagfallSim` has three functions for this. Each takes a path such as `user://run.save`, and gives an empty text when it worked.

| Function | Otherwise it gives |
| --- | --- |
| `save_run(path)` | What went wrong, for a log |
| `load_run(path)` | `no_save`, `other_version` or `damaged`. The current run stays as it was. |
| `remove_run(path)` | What went wrong, for a log |

A save is written beside the old one and then takes its place, so being closed halfway loses nothing. The one before is kept as `run.save.old`, and `load_run` falls back to it. Events are not repeated after loading, so draw from the snapshot.

## Between runs

`Record` holds what a player keeps from run to run: which version of each upgrade they have, the number, danger and trainings of the last run that counted, one person who was alive at its end, how many in a row were won, and the picks they have not made yet. It holds names and never effects, so changed rules and new builds do not void it. `Record::save` and `Record::load` turn it into text like that of a saved run.

- **Each run that counts gives one pick,** as long as there is something left to pick for it. A win always counts, a loss from the fall `losses_count_from_fall` on, and a run the player gives up from `giving_up_counts_from_fall` on. A saved run that the player replaces with a new one is given up too. `Record::carry` gives the next run its number, and a run counts only if its number is higher than the last. So the same run never counts twice.
- **A pick waits until the player makes it,** and its choices stay the same. There are up to `most_choices`. The one that `fits` what cost the run comes first. An upgrade that the player has in every version is not offered, and nor is `handover_notes` after a run without a training or `familiar_face` after a run without named people. So if several picks wait, one of them may have nothing to offer once the others are made. It is passed over then, and the player gets nothing for that run.
- **The danger** of a run goes from 0 up to one step for each pick the player has made. After `wins_before_harder` wins in a row, `suggested_danger` is one step more than last time, if the player may choose that. The game only suggests it, and never sets it. What a danger adds is in `danger_steps`. Runs that do not count neither add to the wins nor end them.

What cost the run is the first of these that is true. The last two falls count, this one and the one before.

| `cause` and `lost_to` | When | What fits |
| --- | --- | --- |
| `machines` | Enemies did at least half of the harm to the pad | `handover_notes`, if the run had a training |
| `crews_down` | At least `crews_down` crews were down at the end | `familiar_face`, if people had names in the run |
| `no_metal` | The pad was damaged for `no_metal_seconds` while there was too little metal to repair it | `lost_property` |
| `big_hit` | The last hit was slag of size `big_hit_size` or more | `grace_period` |
| `no_cover` | Anything else | `checked_twice` |

A pick can also have the `cause` `won`, `given_up` or `not_secured`. Nothing fits those. It is `null` if only another build of the game knows how the run ended.

In Godot, `SlagfallProgress` keeps the record in a file. Keep a single one for the whole game: each holds its own copy, and a second would undo what the first wrote. Nothing happens to the file while lasting upgrades are off.

| Function | What it does |
| --- | --- |
| `open(path)` | Reads the file, such as `user://progress.save`. Call it first. Gives an empty text, also when there is no file yet. Gives `restored` if the file was damaged and the one before it counts again, so the last change may be missing, or `damaged` if that was no use either and the player starts again with nothing. Tell the player of both. The damaged file is kept as `progress.save.damaged`, or with a number after that if there is one already. Gives `other_version` if a newer build wrote it, or `unreadable` if the disk refuses, perhaps only for now. Then the file stays as it is, and runs give no picks until the game can read it. |
| `view()` | A `Dictionary` such as `{"upgrades":{"grace_period":1},"most_danger":1,"danger_steps":[{"waves_percent":10,"rare_metal_percent":10,"slag":0}],"suggested_danger":null,"to_pass_on":[],"familiar_face":null,"offer":{"cause":"big_hit","choices":[{"upgrade":"lost_property","version":1,"fits":false},{"upgrade":"longer_form","version":1,"fits":false}]},"picks_waiting":1}`. `danger_steps` has what each danger from 1 to `most_danger` adds to a run, all its steps together, so that the player can read it before choosing. `to_pass_on` has the trainings that the next run begins with, which needs `handover_notes` and a last run that had one. `familiar_face` is who comes back in the next run, such as `{"given_name":7,"family_name":21,"job":4,"reason":9,"habit":2}` with the same numbers as in `people`, or `null` if nobody does. `offer` is `null` when no pick waits, and `suggested_danger` when the game suggests nothing. Empty while lasting upgrades are off. |
| `count_run(sim)` | Counts the run of this `SlagfallSim`, which is over or which the player gives up now. Does nothing for one that gives no pick. Gives an empty text, or what went wrong, for a log. Call it before `remove_run`, so that a crash between the two loses nothing. |
| `pick(upgrade)` | Takes one of the choices. Gives an empty text, `no_pick_waiting`, `not_offered`, or what went wrong with the file, and then nothing is picked. |

`start_with(seed, progress, danger)` and `start_on_land_with(seed, progress, danger)` on `SlagfallSim` start a run with what the player has. They refuse a danger that is too high. `start` and `start_on_land` start one without upgrades that never counts.

## The land

In Godot, `region()` on `SlagfallSim` gives the land of the run as a `Dictionary`. It never changes during a run, so read it once after the start. `start(seed)` plays on flat land, and `start_on_land(seed)` on land made from the seed.

| Field | What it holds |
| --- | --- |
| `size` | Tiles along each side, 64. Tile `x`, `y` is at index `y * size + x` in the lists below. `y` on the map is `z` in Godot. |
| `heights` | A `PackedInt32Array`, in the units of position: 256 is as high as a tile is wide. Heights can be negative. |
| `ground` | A `PackedByteArray`: 0 dust, 1 rock, 2 old slag. `crates/planet/FORMATS.md` lists the others, which this land does not use yet. Draw one you do not know as dust. |
| `fall_risk` | A `PackedByteArray`. Of two tiles equally close to the pad, slag is twice as likely to be aimed at the one with twice the number. This alone is not a map of where slag comes down, because most of it is aimed near the pad. Level ground has 96, and no tile has less than 24. |
| `generator_version` | Goes up when the same seed would give different land. It means nothing for flat land. |

## Changing these formats

Adding a type or a field to events or the snapshot is safe, so readers must ignore ones they do not know. Rules files and recordings are strict: an unknown or missing field is an error, so a new rule must be added to them in the same pull request. Recordings are for tests and do not carry over between versions. Renaming or removing one needs the agreement of the leads who use it. Update this file in the same pull request.

## Checking that platforms agree

`platform_check()` plays the recorded runs in `tests/`, on flat land unless the recording says `"land": "generated"`. Each has a checksum of one generated region, every event and the state after every step, as 16 hexadecimal digits. It returns the checksum of `platform_check.json`, the fall loop, which has every type of command and event that the game uses. The others each cover a rule that is off in the fall loop. If another recording goes wrong, it names that one instead. Every platform must return the same text.

Recordings hold their own rules, so tuning `game/data/` does not change them. When a change to the rules in Rust or to the generated land is meant to change the result, run `cargo run -p slagfall-sim --example update_recordings`, which also updates the examples here, and say so in the pull request.
