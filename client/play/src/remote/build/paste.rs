//! 创造模式粘贴的攒批：隔一小会儿发一条，一条带几百格。

use super::Job;
use crate::remote::inv::RemoteCmd;
use mw_world::Coord;

/// 两条命令的间隔。服务端每 5 秒收 30 条命令，留出余量给别的操作。
const GAP_MS: u32 = 250;
/// 发出的格子这么久还没变出来就重发。
const RESEND_MS: u32 = 3000;
/// 一条命令的格数上限，和服务端一致。
const MAX_CELLS: usize = 256;

pub(super) struct Batch {
    open: bool,
    cells: Vec<([Coord; 3], String)>,
}

impl Batch {
    /// 上一批刚发出不久时不收格子。
    pub(super) fn new(jobs: &[Job]) -> Self {
        let recent =
            |j: &Job| matches!(j, Job::Paste { wait_ms, .. } if *wait_ms > RESEND_MS - GAP_MS);
        Self {
            open: !jobs.iter().any(recent),
            cells: Vec::new(),
        }
    }

    pub(super) fn offer(&mut self, at: [Coord; 3], block: &str, wait_ms: &mut u32) {
        if self.open && *wait_ms == 0 && self.cells.len() < MAX_CELLS {
            self.cells.push((at, block.to_owned()));
            *wait_ms = RESEND_MS;
        }
    }

    pub(super) fn send(self, out: &mut Vec<RemoteCmd>) {
        if !self.cells.is_empty() {
            out.push(RemoteCmd::PasteBlocks(self.cells));
        }
    }
}
