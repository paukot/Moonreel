// SPDX-License-Identifier: GPL-3.0-or-later

//! Who started what the engine does. A new pack is tested behind the user's own use of the
//! source and behind nothing else (docs/17-decisions.md, G40 and G61).

tokio::task_local! {
    /// Of one piece of work and set only around it, so that no caller hands it through.
    static STARTED_BY: StartedBy;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartedBy {
    /// A click or a key asked for just this.
    User,
    /// Moonreel does it by itself, also when it follows from something the user once asked for,
    /// such as the queue.
    Moonreel,
}

impl StartedBy {
    /// Runs the calls of the engine in `work` as started by this one. A task that `work` spawns
    /// has to say it again.
    pub async fn run<T>(self, work: impl Future<Output = T>) -> T {
        STARTED_BY.scope(self, work).await
    }

    /// Who started the work that is running here. A caller that has not said it is Moonreel.
    pub fn of_this_work() -> Self {
        STARTED_BY.try_get().unwrap_or(Self::Moonreel)
    }
}
