//! Compares steps across borders with steps inside regions. `cargo run --release --example seams`
use globe_core::{LocalMap, Planet, REGION_SIZE, RegionPos, Side};
use std::collections::HashMap;

#[derive(Default)]
struct Tally {
    n: u64,
    height: i64,
    worst: i64,
    risk: i64,
    worst_risk: i64,
    ground: u64,
}
impl Tally {
    fn add(&mut self, a: &LocalMap, i: usize, b: &LocalMap, j: usize) {
        let h = i64::from(a.heights[i]) - i64::from(b.heights[j]);
        let r = i64::from(a.fall_risk[i]) - i64::from(b.fall_risk[j]);
        self.n += 1;
        self.height += h.abs();
        self.worst = self.worst.max(h.abs());
        self.risk += r.abs();
        self.worst_risk = self.worst_risk.max(r.abs());
        self.ground += u64::from(a.ground[i] != b.ground[j]);
    }
    fn show(&self, name: &str) {
        let n = self.n as f64;
        println!(
            "  {name:<32} height {:5.1} (worst {:4}) | risk {:.2} (worst {:3}) | ground differs {:.1}%",
            self.height as f64 / n,
            self.worst,
            self.risk as f64 / n,
            self.worst_risk,
            100.0 * self.ground as f64 / n
        );
    }
}

fn main() {
    const L: usize = REGION_SIZE - 1;
    let at = |side: Side, i: usize| match side {
        Side::Left => i * REGION_SIZE,
        Side::Right => i * REGION_SIZE + L,
        Side::Up => i,
        Side::Down => L * REGION_SIZE + i,
    };
    for stitched in [false, true] {
        println!(
            "{}",
            if stitched {
                "reading the real tiles across cube edges"
            } else {
                "extending each face's own grid"
            }
        );
        let mut t: [Tally; 4] = Default::default();
        for seed in 0..12_u64 {
            let planet = Planet::new(seed, 3);
            let maps: HashMap<RegionPos, LocalMap> = planet
                .regions()
                .map(|p| (p, LocalMap::build(&planet, p, 0, stitched)))
                .collect();
            for (&pos, map) in &maps {
                for y in 0..REGION_SIZE {
                    for x in 0..L {
                        t[0].add(map, y * REGION_SIZE + x, map, y * REGION_SIZE + x + 1);
                        t[0].add(map, x * REGION_SIZE + y, map, (x + 1) * REGION_SIZE + y);
                    }
                }
                for side in [Side::Left, Side::Right, Side::Up, Side::Down] {
                    let (next, entered, reversed) = planet.neighbour(pos, side);
                    for i in 0..REGION_SIZE {
                        let j = if reversed { L - i } else { i };
                        let along = match side {
                            Side::Left | Side::Right => pos.y,
                            _ => pos.x,
                        } as usize
                            * 64
                            + i;
                        let class = if next.face == pos.face {
                            1
                        } else if along < 8 || along >= 3 * 64 - 8 {
                            3
                        } else {
                            2
                        };
                        t[class].add(map, at(side, i), &maps[&next], at(entered, j));
                    }
                }
            }
        }
        for (tally, name) in t.iter().zip([
            "inside a region",
            "between regions on one face",
            "across a cube edge",
            "within 8 tiles of a cube corner",
        ]) {
            tally.show(name);
        }
    }
}
