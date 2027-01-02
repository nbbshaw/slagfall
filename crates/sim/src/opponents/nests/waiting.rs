//! Crews that the player sent to wait for the watcher. They do not go to the shelter by
//! themselves before it has come by.

use serde::{Deserialize, Serialize};

use super::{HiveEvent, Watcher};
use crate::Phase;
use crate::crews::Task;
use crate::point::Point;
use crate::save::ensure;
use crate::sim::Sim;

/// Where the player last sent a crew, for as long as it has done nothing else since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Post {
    crew: u32,
    /// The step on which it got there. Any other order or work gives the crew another one.
    since: u32,
    /// Whether it stays out for the watcher now.
    waits: bool,
}

impl Sim {
    /// A crew is where the player sent it, and has no work there. Whether it waits for the watcher
    /// is for later, because slag that comes to light in this very step can still stop it.
    pub(crate) fn crew_takes_post(&mut self, index: usize) {
        let since = self.clock.step;
        let crew = self.crews[index].id;
        let is_post = !self.drill_sent(crew, self.crews[index].target);
        let Some(hold) = &mut self.hive else {
            return;
        };
        hold.posts.retain(|post| post.crew != crew);
        if !is_post {
            return;
        }
        hold.posts.push(Post {
            crew,
            since,
            waits: false,
        });
    }

    /// It never got there after all.
    pub(crate) fn crew_leaves_post(&mut self, crew: u32) {
        if let Some(hold) = &mut self.hive {
            hold.posts.retain(|post| post.crew != crew);
        }
    }

    /// A crew that came to its post in this step of the warning may wait there.
    pub(crate) fn wait_if_just_sent(&mut self, index: usize) {
        if self.clock.phase == Phase::Warning
            && self.crews[index].arrived_on_step == Some(self.clock.step)
        {
            self.wait_for_watcher(index);
        }
    }

    fn is_at_post(&self, post: &Post) -> bool {
        self.crews.iter().any(|crew| {
            crew.id == post.crew
                && crew.health > 0
                && crew.task == Task::Idle
                && crew.arrived_on_step == Some(post.since)
        })
    }

    pub(crate) fn waits_for_watcher(&self, index: usize) -> bool {
        let crew = self.crews[index].id;
        let mut posts = self.hive.iter().flat_map(|hold| &hold.posts);
        posts.any(|post| post.crew == crew && post.waits && self.is_at_post(post))
    }

    /// Keeps this crew outside if the player sent it to where the watcher will come by, and tells
    /// the player. A crew that would stay anyway does not wait.
    pub(crate) fn wait_for_watcher(&mut self, index: usize) {
        let (crew, at) = (self.crews[index].id, self.crews[index].at);
        let mut posts = self.hive.iter().flat_map(|hold| &hold.posts);
        let found = posts.position(|post| post.crew == crew && self.is_at_post(post));
        // One that the audit needs outside could not go in once the watcher is gone.
        let goes_in = self.shelters_alone() && !self.audit_needs_outside(index);
        let (Some(post), true) = (found, goes_in) else {
            return;
        };
        let Some(meets) = self.watcher_comes_by(at) else {
            return;
        };
        let home = self.length_to_walk(index, at, self.pad.at);
        let back_in_time = home.is_some_and(|length| {
            let steps = self.steps_for(index, length, meets);
            meets.saturating_add(steps) <= self.clock.phase_ends
        });
        if let Some(hold) = &mut self.hive {
            hold.posts[post].waits = true;
        }
        let Point { x, y } = at;
        self.tell_of_hive(HiveEvent::HiveCrewWaits {
            crew,
            x,
            y,
            back_in_time,
        });
    }

    /// The first step on which a crew here could stop the watcher in this warning. Not the one
    /// now, because an order comes after everything else in it.
    fn watcher_comes_by(&self, place: Point) -> Option<u32> {
        let near = self.rules.hive.as_ref()?.watcher.stopped_within()?;
        let watcher = self.hive.as_ref()?.watcher?;
        let Watcher::Flying { until, .. } = watcher else {
            return None;
        };
        (self.clock.step + 1..=until).find(|&step| {
            let at = watcher.at(step);
            watcher.is_on_its_way(at, step) && place.within(near, at)
        })
    }

    /// Sends in the crews that waited, once there is nothing to wait for.
    pub(super) fn end_waiting(&mut self) {
        let step = self.clock.step;
        let Some(hold) = &mut self.hive else {
            return;
        };
        if matches!(hold.watcher, Some(Watcher::Flying { until, .. }) if step < until) {
            return;
        }
        let mut waited = hold.posts.clone();
        waited.retain(|post| post.waits);
        hold.posts.retain(|post| !post.waits);
        for post in waited {
            let index = self.crews.iter().position(|crew| crew.id == post.crew);
            if let Some(index) = index.filter(|_| self.is_at_post(&post)) {
                self.seek_shelter(index);
            }
        }
    }

    pub(super) fn check_saved_posts(&self, posts: &[Post]) -> Result<(), String> {
        for (index, post) in posts.iter().enumerate() {
            ensure(
                self.crews.iter().any(|crew| crew.id == post.crew)
                    && posts[..index].iter().all(|other| other.crew != post.crew)
                    && post.since <= self.clock.step,
                "a crew that waits for the watcher",
            )?;
        }
        Ok(())
    }
}
