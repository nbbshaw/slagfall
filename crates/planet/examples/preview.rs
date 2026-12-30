//! Draws regions as an image: height, ground and fall risk side by side, one row per seed.
//!
//! `cargo run -p slagfall-planet --example preview -- 1 2 3 > preview.ppm`

use std::io::Write;

use slagfall_planet::{Ground, REGION_SIZE, Region, RegionPos};

const SCALE: usize = 6;
const GAP: usize = 2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut seeds = Vec::new();
    for arg in std::env::args().skip(1) {
        seeds.push(arg.parse::<u64>()?);
    }
    if seeds.is_empty() {
        seeds.push(1);
    }

    let step = REGION_SIZE + GAP;
    let (width, height) = (step * 3 * SCALE, step * seeds.len() * SCALE);
    let mut pixels = vec![24_u8; width * height * 3];
    for (row, &seed) in seeds.iter().enumerate() {
        let region = Region::generate(seed, RegionPos { x: 0, y: 0 });
        let site = region.landing_site();
        for index in 0..REGION_SIZE * REGION_SIZE {
            let (x, y) = (index % REGION_SIZE, index / REGION_SIZE);
            let shade = ((i32::from(region.heights()[index]) + 2800) * 255 / 4200) as u8;
            let ground = match region.ground()[index] {
                Ground::Dust => [176, 150, 120],
                Ground::Rock => [96, 98, 106],
                Ground::OldSlag => [58, 40, 48],
                Ground::Glass => [164, 152, 128],
                Ground::MoltenSlag => [200, 70, 30],
                Ground::Fungus => [70, 102, 76],
                Ground::Ice => [217, 216, 210],
                Ground::Ruin => [128, 126, 134],
            };
            let risk = region.fall_risk()[index];
            let pad = x.abs_diff(site.x) <= 2 && y.abs_diff(site.y) <= 2;
            let panels = [[shade; 3], ground, [risk, risk / 3, 255 - risk]];
            for (panel, colour) in panels.into_iter().enumerate() {
                let colour = if pad { [90, 230, 140] } else { colour };
                for py in 0..SCALE {
                    for px in 0..SCALE {
                        let left = (panel * step + x) * SCALE + px;
                        let top = (row * step + y) * SCALE + py;
                        let start = (top * width + left) * 3;
                        pixels[start..start + 3].copy_from_slice(&colour);
                    }
                }
            }
        }
    }

    let mut out = std::io::stdout().lock();
    write!(out, "P6\n{width} {height}\n255\n")?;
    out.write_all(&pixels)?;
    Ok(())
}
