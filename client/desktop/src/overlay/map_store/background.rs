//! 地图后台任务的调度、确认及失败重试。

use super::{prefix, worker, Active, Done, Job, MapStore};
use std::collections::BTreeMap;
use std::sync::mpsc::TryRecvError;
use std::sync::Arc;
use std::time::{Duration, Instant};

const WRITE_BATCH: usize = 16;
const READ_RETRY_DELAY: Duration = Duration::from_secs(5);

impl MapStore {
    pub(super) fn snapshots(&self, prefix: &str) -> worker::ReadSnapshots {
        self.retry
            .iter()
            .chain(&self.pending)
            .filter_map(|(path, region)| {
                let at = worker::region_pos(path.to_str()?, prefix)?;
                Some((at, Arc::clone(region)))
            })
            .collect()
    }

    /// 每次至多提交一项工作。冷读只保留最新请求，排在尚未提交的写批次之前。
    pub(super) fn pump(&mut self) -> Option<String> {
        if self.active.is_some() {
            return None;
        }
        if let Some(request) = &self.request {
            if self.loaded.is_none() && self.read_retry_at.is_none_or(|at| Instant::now() >= at) {
                let prefix = prefix(&request.slug);
                let snapshots = self.snapshots(&prefix);
                let active = Active::Read(request.clone());
                let job = Job::Read { prefix, snapshots };
                if let Err(err) = self.submit(job, active) {
                    eprintln!("地图后台读取无法启动：{err}");
                    self.defer_read();
                } else {
                    self.read_retry_at = None;
                }
                return None;
            }
        }
        self.start_write().err()
    }

    fn defer_read(&mut self) {
        self.read_retry_at = Some(Instant::now() + READ_RETRY_DELAY);
    }

    fn submit(&mut self, job: Job, active: Active) -> Result<(), String> {
        if self.worker.is_none() {
            let dir = self
                .dir
                .clone()
                .expect("map worker requires a world directory");
            self.worker = Some(worker::spawn(dir).map_err(|err| err.to_string())?);
        }
        let worker = self.worker.as_ref().expect("map worker was started");
        if worker.jobs.send(job).is_err() {
            self.worker = None;
            return Err("map-io".into());
        }
        self.active = Some(active);
        Ok(())
    }

    fn start_write(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let batch: BTreeMap<_, _> = std::iter::from_fn(|| self.pending.pop_first())
            .take(WRITE_BATCH)
            .collect();
        let batch = Arc::new(batch);
        let job = Job::Write(Arc::clone(&batch));
        if let Err(err) = self.submit(job, Active::Write(Arc::clone(&batch))) {
            self.retry.extend(Arc::unwrap_or_clone(batch));
            self.retry.append(&mut self.pending);
            return Err(err);
        }
        Ok(())
    }

    /// 收当前任务的结果。等待时会排空待写的区域，失败快照留到下一次存盘。
    pub(super) fn collect(&mut self, all: bool) -> Vec<String> {
        let mut errors = Vec::new();
        loop {
            if self.active.is_none() {
                if !all || self.pending.is_empty() {
                    break;
                }
                if let Err(err) = self.start_write() {
                    errors.push(err);
                    break;
                }
            }
            let worker = self.worker.as_ref().expect("active map job has a worker");
            let result = if all {
                worker.done.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                worker.done.try_recv()
            };
            if matches!(result, Err(TryRecvError::Empty)) {
                break;
            }
            let active = self.active.take().expect("map job is active");
            match (active, result) {
                (Active::Read(request), Ok(Done::Read(cache))) => {
                    if self.request.as_ref() == Some(&request) {
                        self.loaded = Some(cache);
                    }
                }
                (Active::Write(batch), Ok(Done::Write(failed))) => {
                    for (path, reason) in failed {
                        if !self.pending.contains_key(&path) {
                            self.retry.insert(path.clone(), Arc::clone(&batch[&path]));
                            errors.push(reason);
                        }
                    }
                }
                (active, Err(TryRecvError::Disconnected)) => {
                    self.worker = None;
                    match active {
                        Active::Read(_) => {
                            eprintln!("地图后台读取线程已退出");
                            self.defer_read();
                        }
                        Active::Write(batch) => {
                            self.retry.extend(
                                Arc::unwrap_or_clone(batch)
                                    .into_iter()
                                    .filter(|(path, _)| !self.pending.contains_key(path)),
                            );
                            errors.push("map-io".into());
                        }
                    }
                }
                _ => unreachable!("unexpected map worker result"),
            }
            if !all {
                break;
            }
        }
        errors
    }
}
