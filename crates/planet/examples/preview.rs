//! Draws a whole planet as an image: the six faces with their ground on the left, and the same
//! faces with their fall risk on the right. Landing pads are green.
//!
//! `cargo run --release -p slagfall-planet --example preview -- SEED SIZE > preview.ppm`, with a
//! size from 1 to 4.

use std::io::Write;

use slagfall_planet::{Ground, Planet, PlanetSize, REGION_SIZE};

const GAP: usize = 8;

fn colour(ground: Ground) -> [i32; 3] {
    match ground {
        Ground::Dust => [138, 108, 82],
        Ground::Rock => [96, 98, 106],
        Ground::OldSlag => [58, 40, 48],
        Ground::Glass => [184, 170, 132],
        Ground::MoltenSlag => [150, 40, 26],
        Ground::Fungus => [70, 112, 76],
        Ground::Ice => [217, 221, 224],
        Ground::Ruin => [122, 122, 140],
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut numbers = Vec::new();
    for arg in std::env::args().skip(1) {
        numbers.push(arg.parse::<u64>()?);
    }
    let seed = numbers.first().copied().unwrap_or(1);
    let wanted = numbers.get(1).copied().unwrap_or(2);
    let size = PlanetSize::ALL
        .into_iter()
        .find(|&size| size as u64 == wanted)
        .ok_or("the size must be from 1 to 4")?;
    let planet = Planet::new(seed, size);
    eprintln!(
        "heat {}, spin {}, first landing in {:?}",
        planet.heat(),
        planet.spin(),
        planet.landing_region()
    );

    let face = REGION_SIZE * usize::from(size.regions_per_edge());
    let step = face + GAP;
    let (width, height) = (step * 6, step * 2);
    let mut pixels = vec![24_u8; width * height * 3];
    for at in size.regions() {
        let region = planet.region(at).ok_or("the region is on the planet")?;
        let site = region.landing_site();
        let left = usize::from(at.face % 3) * step + usize::from(at.x) * REGION_SIZE;
        let top = usize::from(at.face / 3) * step + usize::from(at.y) * REGION_SIZE;
        for index in 0..REGION_SIZE * REGION_SIZE {
            let (x, y) = (index % REGION_SIZE, index / REGION_SIZE);
            let here = i32::from(region.heights()[index]);
            let before = if x > 0 {
                i32::from(region.heights()[index - 1])
            } else {
                here
            };
            let light = (100 + (here - before) / 4).clamp(50, 150);
            let risk = region.fall_risk()[index];
            let mut panels = [
                colour(region.ground()[index]).map(|part| (part * light / 100).min(255) as u8),
                [risk, risk / 3, 255 - risk],
            ];
            if x.abs_diff(site.x) <= 2 && y.abs_diff(site.y) <= 2 {
                panels = [[90, 230, 140]; 2];
            }
            for (panel, colour) in panels.into_iter().enumerate() {
                let start = ((top + y) * width + panel * step * 3 + left + x) * 3;
                pixels[start..start + 3].copy_from_slice(&colour);
            }
        }
    }

    let mut out = std::io::stdout().lock();
    write!(out, "P6\n{width} {height}\n255\n")?;
    out.write_all(&pixels)?;
    Ok(())
}
