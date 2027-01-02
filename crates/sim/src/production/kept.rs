//! Keeps the flows in the long run, because working them out takes far longer than looking.

use std::cell::RefCell;

use super::{Production, SiteId};

/// The flows in the long run, for the buildings and belts that there were when they were last
/// asked for. It follows from those alone, so it is not saved, and two of them are always equal.
#[derive(Debug, Default)]
pub struct LongRun(RefCell<Option<Kept>>);

#[derive(Debug)]
struct Kept {
    emptied: Production,
    later: Production,
}

impl LongRun {
    /// Gives what [`Production::in_the_long_run`] does to `look`.
    pub fn look<T>(
        &self,
        flows: &Production,
        endless: SiteId,
        look: impl FnOnce(&Production) -> T,
    ) -> T {
        let emptied = flows.emptied(endless);
        let mut kept = self.0.borrow_mut();
        let kept = match kept.take() {
            Some(same) if same.emptied == emptied => kept.insert(same),
            _ => kept.insert(Kept {
                later: emptied.settled_down(),
                emptied,
            }),
        };
        look(&kept.later)
    }
}

impl Clone for LongRun {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for LongRun {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for LongRun {}

#[cfg(test)]
mod tests {
    use super::super::{Good, Plan};
    use super::*;

    #[test]
    fn it_works_the_flows_out_again_only_for_other_buildings_or_belts() {
        let good = Good(0);
        let mut flows = Production::new(0);
        let drill = flows.add_site(Plan::Maker {
            takes: Vec::new(),
            makes: (good, 1),
            batch_seconds: 1,
            holds: 10,
            deposit: None,
        });
        let pad = flows.add_site(Plan::Store {
            goods: vec![good],
            holds: 10,
        });
        let (drill, pad) = (drill.unwrap(), pad.unwrap());
        let belt = flows.add_belt(drill, pad, good, 60).unwrap();
        let kept = LongRun::default();
        kept.look(&flows, pad, |_| ());
        // Shows whether what is kept was used.
        let mark = Production::new(0);
        kept.0.borrow_mut().as_mut().unwrap().later = mark.clone();
        flows.advance_to(5_000);
        assert!(kept.look(&flows, pad, |later| *later == mark));
        flows.set_cut(belt, true).unwrap();
        assert!(kept.look(&flows, pad, |later| *later == flows.in_the_long_run(pad)));
    }
}
