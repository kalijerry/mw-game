//! 光束中继的种类与只读视图。

use crate::beam::LENS;
use mw_runtime::sites::power_link::{BeamHop, Conducts, Signals};
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};

/// 中继的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamKind {
    /// 普通中继。
    Relay,
    /// 分流镜。
    Splitter,
    /// 探测器。
    Detector,
    /// 转台中继。
    Turntable,
}

impl BeamKind {
    /// 全部种类连放置参数，下标即存档里的编号。
    pub(crate) const ALL: [(Self, &'static str); 4] = [
        (Self::Relay, "relay"),
        (Self::Splitter, "splitter"),
        (Self::Detector, "detector"),
        (Self::Turntable, "turntable"),
    ];
}

/// 光束中继的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeamView {
    /// 种类。
    pub kind: BeamKind,
    /// 探测器读数，或转台各面收到信号的位掩码。
    pub signal: u8,
    /// 朝向编号：东、西、上、下、南、北。
    pub dir: u8,
    /// 装没装远射透镜。
    pub lens: bool,
    pub(crate) hop: BeamHop,
    pub(crate) requests: Vec<WorldRequest>,
}

impl Conducts for BeamView {
    fn hop(&self) -> BeamHop {
        self.hop.clone()
    }
}

impl Signals for BeamView {
    fn emits(&self) -> Option<u8> {
        (self.kind == BeamKind::Detector).then_some(self.signal)
    }

    fn listens(&self) -> bool {
        self.kind == BeamKind::Turntable
    }
}

impl Stocked for BeamView {
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        u64::from(item == LENS && !self.lens)
    }
}

impl WorldRequests for BeamView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}
