//! 镜头各项能不能用，用不了的原因。
use super::{LensSettings, Slot};
use crate::caps::{Channel, Channels, Reason};

/// 看设置里某件事成不成立。
type Check = fn(&LensSettings) -> bool;

/// 一项镜头设置的说明。
#[derive(Clone, Copy)]
pub struct LensSpec {
    /// 存盘和对照用的名字。
    pub key: &'static str,
    /// 设置里是不是改过，中性值为假。
    pub on: Check,
    /// 至少要有的通道。
    pub needs: Channels,
    /// 靠哪个位置上的通道实现；后处理自己做的为 `None`。
    pub slot: Option<Slot>,
    /// 要先打开的另一项：名字和判断。
    pub first: Option<(&'static str, Check)>,
    /// 做好没有。
    pub ready: bool,
}

impl LensSpec {
    /// 还没做的一项，其余字段按需要改。
    pub const fn planned(key: &'static str, needs: Channels) -> Self {
        Self {
            key,
            on: |_| false,
            needs,
            slot: None,
            first: None,
            ready: false,
        }
    }

    /// 按给定的情况说能不能用。
    pub fn check(
        &self,
        settings: &LensSettings,
        (pack, device): (Channels, Channels),
        installed: impl Fn(Slot) -> bool,
    ) -> Option<Reason> {
        if let Some(channel) = device.lacks(self.needs) {
            return Some(Reason::Device(channel));
        }
        match pack.lacks(self.needs) {
            Some(Channel::LinearColor) => return Some(Reason::ToneMapped),
            Some(channel) => return Some(Reason::Pack(channel)),
            None => {}
        }
        if !self.ready {
            return Some(Reason::NotReady);
        }
        if self.slot.is_some_and(|s| !installed(s)) {
            return Some(Reason::NotInstalled);
        }
        let (key, open) = self.first?;
        (!open(settings)).then_some(Reason::NeedsFirst(key))
    }
}

/// 一项镜头设置的情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LensReport {
    /// 名字。
    pub key: &'static str,
    /// 玩家有没有改过它。
    pub requested: bool,
    /// 改过而且能生效。
    pub effective: bool,
    /// 用不了的原因。没改过的项也给，界面据此停用控件。
    pub reason: Option<Reason>,
}

/// 镜头全部项的情况。`pack` 和 `device` 是各自能给的通道，`installed` 说某个位置装了没有。
pub fn lens_report(
    settings: &LensSettings,
    pack: Channels,
    device: Channels,
    installed: impl Fn(Slot) -> bool,
) -> Vec<LensReport> {
    let all = super::SPECS.iter().chain(&crate::optics::SPECS);
    all.map(|spec| {
        let requested = (spec.on)(settings);
        let reason = spec.check(settings, (pack, device), &installed);
        LensReport {
            key: spec.key,
            requested,
            effective: requested && reason.is_none(),
            reason,
        }
    })
    .collect()
}
