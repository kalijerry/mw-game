//! 手动存档的后台队列与退出屏障。

use crate::{LocalHost, Problem};
use mw_network::authority::AuthorityService;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{Builder, JoinHandle};

#[derive(Default)]
pub(super) struct ManualSave {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    worker: Option<JoinHandle<()>>,
    saving: bool,
    pending: bool,
    stopping: bool,
    problem: Option<Problem>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait_while(&self, condition: impl FnMut(&mut State) -> bool) -> MutexGuard<'_, State> {
        self.changed
            .wait_while(self.lock(), condition)
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, mut save: impl FnMut() -> Result<(), Problem>) {
        loop {
            let mut state = self.wait_while(|state| !state.pending && !state.stopping);
            if !state.pending {
                return;
            }
            state.pending = false;
            state.saving = true;
            drop(state);

            let result = catch_unwind(AssertUnwindSafe(&mut save))
                .unwrap_or_else(|_| Err(worker_panicked()));

            let mut state = self.lock();
            if let Err(problem) = result {
                state.problem = Some(problem);
            }
            state.saving = false;
            self.changed.notify_all();
        }
    }
}

fn worker_panicked() -> Problem {
    Problem::Save("manual save worker panicked".into())
}

impl ManualSave {
    fn request(
        &self,
        save: impl FnMut() -> Result<(), Problem> + Send + 'static,
    ) -> Result<(), Problem> {
        let mut state = self.shared.lock();
        if state.worker.is_none() {
            let shared = Arc::clone(&self.shared);
            state.worker = Some(
                Builder::new()
                    .name("mw-local-save".into())
                    .spawn(move || shared.run(save))
                    .map_err(|e| Problem::Save(e.to_string()))?,
            );
        }
        state.pending = true;
        self.shared.changed.notify_all();
        Ok(())
    }

    pub(super) fn wait(&self) {
        drop(
            self.shared
                .wait_while(|state| state.saving || state.pending),
        );
    }

    pub(super) fn take_problem(&self) -> Option<Problem> {
        self.shared.lock().problem.take()
    }

    pub(super) fn stop(&mut self) -> Option<Problem> {
        let worker = {
            let mut state = self.shared.lock();
            state.stopping = true;
            self.shared.changed.notify_all();
            state.worker.take()
        };
        if worker.is_some_and(|worker| worker.join().is_err()) {
            return Some(worker_panicked());
        }
        self.take_problem()
    }
}

pub(super) fn persist(service: &AuthorityService, dir: &Path) -> Result<(), Problem> {
    service
        .save_at_boundary(dir)
        .map_err(|e| Problem::Save(format!("{e:#}")))
}

impl LocalHost {
    /// 请求后台存档，写盘期间还可合并一次后续请求。暂停时也受理。
    /// 后台失败经 [`Self::take_problems`] 报告。
    pub fn request_save(&self) -> Result<(), Problem> {
        let service = Arc::clone(&self.service);
        let dir = self.dir.clone();
        self.manual_save.request(move || persist(&service, &dir))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, TryRecvError};
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn requests_during_a_write_share_one_follow_up() {
        let mut saves = ManualSave::default();
        let (started, starts) = channel();
        let (release, releases) = channel();
        saves
            .request(move || {
                started.send(()).unwrap();
                releases.recv_timeout(WAIT).unwrap();
                Ok(())
            })
            .unwrap();
        starts.recv_timeout(WAIT).unwrap();
        for _ in 0..10 {
            saves.request(|| unreachable!()).unwrap();
        }
        release.send(()).unwrap();
        starts.recv_timeout(WAIT).unwrap();
        release.send(()).unwrap();

        assert_eq!(saves.stop(), None);
        assert_eq!(starts.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn stopping_drains_a_request_and_returns_its_failure() {
        let mut saves = ManualSave::default();
        let problem = Problem::Save("write failed".into());
        let failure = problem.clone();
        saves.request(move || Err(failure.clone())).unwrap();

        assert_eq!(saves.stop(), Some(problem));
    }

    #[test]
    fn failed_write_is_reported_even_after_a_later_success() {
        let mut saves = ManualSave::default();
        let problem = Problem::Save("write failed".into());
        let mut failure = Some(problem.clone());
        saves
            .request(move || failure.take().map_or(Ok(()), Err))
            .unwrap();
        saves.wait();
        saves.request(|| unreachable!()).unwrap();
        saves.wait();

        assert_eq!(saves.take_problem(), Some(problem));
        assert_eq!(saves.stop(), None);
    }
}
