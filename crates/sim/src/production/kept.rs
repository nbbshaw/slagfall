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
