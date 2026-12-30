use super::*;

/// The design lead's rule: 4 zones and 8 slag, then 1 zone and 2 slag more each time.
#[test]
fn every_fall_is_heavier_than_the_last_and_lands_where_it_was_forecast() {
    let mut surprises = [0; 3];
    for seed in 0..100 {
        let mut rules = rules();
        rules.pad.damage_per_size = 0;
        let mut sim = sim_with(seed, rules);
        let mut earlier = None;
        for fall in 1..=6 {
            let events = run(&mut sim, CYCLE);
            let start = (fall - 1) * CYCLE;
            let forecast: Vec<_> = events
                .iter()
                .filter_map(|event| match &event.kind {
                    EventKind::ZoneForecast(zone) => Some(zone),
                    _ => None,
                })
                .collect();
            let likely: u32 = forecast.iter().map(|zone| zone.likely_size).sum();
            assert_eq!((forecast.len() as u32, likely), (3 + fall, 6 + 2 * fall));

            let (mut pieces, mut slag) = (0, 0);
            for event in &events {
                let (EventKind::SlagLanded {
                    zone, x, y, size, ..
                }
                | EventKind::ShieldHeld {
                    zone, x, y, size, ..
                }) = event.kind
                else {
                    continue;
                };
                pieces += 1;
                slag += size;
                let zone = forecast.iter().find(|other| other.zone == zone).unwrap();
                let (dx, dy) = (i64::from(x - zone.x), i64::from(y - zone.y));
                assert!(dx * dx + dy * dy <= i64::from(zone.radius).pow(2));
                assert!((0..MAP_SIZE).contains(&x) && (0..MAP_SIZE).contains(&y));
                assert!((1..=3).contains(&size));
                surprises[(1 + size - zone.likely_size) as usize] += 1;
                assert!((start + FALL_AT + 1..start + SALVAGE_AT).contains(&event.step));
            }
            assert_eq!((pieces, slag), (3 + fall, likely));

            let first = Some((forecast[0].x, forecast[0].y));
            assert_ne!(first, earlier, "two falls in a row started the same");
            earlier = first;
        }
    }
    let [smaller, same, larger] = surprises;
    assert!(smaller == larger && smaller > 300 && same > smaller + larger);
}

#[test]
fn player_orders_do_not_change_the_forecast() {
    let mut quiet = sim(9);
    let mut busy = sim(9);
    give(&mut busy, move_crew(1, 100, 100));
    give(
        &mut busy,
        Order::MoveShield {
            shield: 1,
            x: 5,
            y: 5,
        },
    );
    run(&mut quiet, WARNING_AT);
    run(&mut busy, WARNING_AT);
    assert!(!quiet.snapshot().zones.is_empty());
    assert_eq!(quiet.snapshot().zones, busy.snapshot().zones);
}

#[test]
fn riskier_land_gets_more_zones() {
    let land = Region::generate(5, RegionPos { x: 0, y: 0 });
    let average =
        |risks: &[u8]| risks.iter().map(|&risk| u64::from(risk)).sum::<u64>() / risks.len() as u64;
    let mut rules = rules();
    rules.falls.near_pad_percent = 0;
    let mut hit = Vec::new();
    for seed in 0..200 {
        let mut sim = Sim::new(seed, rules.clone(), land.clone()).unwrap();
        run(&mut sim, WARNING_AT);
        for zone in sim.snapshot().zones {
            hit.push(land.fall_risk()[(zone.y / 256 * 64 + zone.x / 256) as usize]);
        }
    }
    let (land, hit) = (average(land.fall_risk()), average(&hit));
    assert!(hit > land + 5, "land {land}, hit {hit}");
}
