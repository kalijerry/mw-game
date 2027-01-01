//! 标题页只接收完整列表。刷新或离开时丢弃接收端，不等待旧扫描结束。

use super::TitleScene;
use crate::storage;
use mw_ui::{Title, WorldEntry};
use std::sync::mpsc::{self, Receiver, TryRecvError};

pub(super) struct Scan {
    result: Receiver<Result<Vec<WorldEntry>, String>>,
    select: Option<String>,
}

impl Scan {
    pub(super) fn start(title: &mut Title, select: Option<String>) -> Option<Self> {
        let previous = title.begin_world_scan();
        let (tx, result) = mpsc::channel();
        let job = std::thread::Builder::new()
            .name("title-worlds".into())
            .spawn(move || {
                let _ = tx.send(storage::world_entries());
            });
        if let Err(error) = job {
            failed(title, &error.to_string());
            return None;
        }
        Some(Self {
            result,
            select: select.or(previous),
        })
    }
}

fn failed(title: &mut Title, error: &str) {
    crate::diag::log(mw_telemetry::Level::Error, "title-worlds", error);
    title.world_scan_failed();
}

impl TitleScene {
    pub(super) fn poll_worlds(&mut self) {
        let Some(scan) = &self.worlds else { return };
        match scan.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(e) => failed(&mut self.title, &e.to_string()),
            Ok(Err(error)) => failed(&mut self.title, &error),
            Ok(Ok(entries)) => {
                self.title.set_worlds(entries);
                if let Some(slug) = &scan.select {
                    self.title.set_selected_world(slug);
                }
            }
        }
        self.worlds = None;
    }
}
