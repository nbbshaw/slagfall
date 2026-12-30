# Globe prototype

A test of the riskiest part of milestone 3: one seed gives a whole planet, and the globe zooms into local maps that match their spot. It is not part of the game and is not meant to be merged. The planet that ships belongs in `crates/planet`.

```sh
cargo test --release                          # borders, matching, checksums
cargo run --release --example survey          # type mix, stretch and speed
cargo run --release --example seams           # borders compared with ordinary ground
cargo run --release --example playable        # the landing, risk and rock checks per type
cargo run --release --example tiny            # planets of 6, 24 and 54 regions compared
cargo build --release && mkdir -p game/bin/linux.x86_64 && cp target/release/libglobe.so game/bin/linux.x86_64/
godot --path game                             # add "-- --test" to run the speed test and quit
```

## How it works

- **Layout:** a cube wrapped onto a sphere, with `size` by `size` regions on each of the six faces and 64 by 64 tiles in each region. Equal angles keep tiles close to one size.
- **Land:** height and region type depend only on the seed and the tile's 3D point on the sphere, in whole numbers. The globe and the local maps ask the same function, so they cannot disagree.
- **Crossing a cube edge:** `Planet::neighbour` gives the region, the edge you enter by, and whether tiles along it are counted the other way.
- **Zoom:** one metre is one unit on both screens. The region and the land around it are one mesh that holds both its curved and its flat shape, and the shader moves between them as the camera descends.

## Known gaps

- Fall risk still has a faint seam within 8 tiles of the eight cube corners, where only three regions meet.
- About 1 in 25 slag sea regions has no dry spot for the landing pad, and half have little difference between safe and dangerous ground.
- Three in four small planets, with 24 regions, lack at least one of the seven region types.
- A planet of 6 regions is only a little wider than one region's map. Its hills are drawn at a quarter of their height on the globe, the camera barely moves closer during the zoom, and only 16 tiles of scenery fit around a region.
