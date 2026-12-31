//! 把请求、光影包和设备放在一起，算出每项实际用哪一级，用不了的说明原因。
use super::{Channel, DeviceSupply, Item, Level, PackSupply, Ready, Request};

/// 没按请求生效的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// 设备用不了这个通道。
    Device(Channel),
    /// 光影包没有这个通道。
    Pack(Channel),
    /// 这个效果还没做好。
    NotReady,
    /// 光影包不能单独调这一项，固定在这一级。
    Fixed(Level),
    /// 光影包最高到这一级。
    Most(Level),
    /// 能用，但场景现在没有在画。
    NotRunning,
    /// 画面已经做过色调映射，不能再做一遍。
    ToneMapped,
    /// 要先打开另一项。
    NeedsFirst(&'static str),
    /// 没有装上对应的镜头通道。
    NotInstalled,
}

impl std::fmt::Display for Reason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Device(c) => write!(f, "当前设备用不了{}", c.name()),
            Self::Pack(c) => write!(f, "当前光影包没有{}", c.name()),
            Self::NotReady => write!(f, "这个效果还没做好"),
            Self::Fixed(Level::Off) | Self::Most(Level::Off) => {
                write!(f, "当前光影包没有这个效果")
            }
            Self::Fixed(l) => write!(f, "当前光影包不能单独调这一项，固定为 {}", l.key()),
            Self::Most(l) => write!(f, "当前光影包最高到 {}", l.key()),
            Self::NotRunning => write!(f, "场景现在没有在画这个效果"),
            Self::ToneMapped => write!(f, "当前光影包已经处理过亮度和颜色"),
            Self::NeedsFirst(key) => write!(f, "要先打开 {key}"),
            Self::NotInstalled => write!(f, "没有装上对应的镜头通道"),
        }
    }
}

/// 一项画质的四方情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemReport {
    /// 哪一项。
    pub item: Item,
    /// 玩家要哪一级。
    pub requested: Level,
    /// 光影包给到哪一级。
    pub pack: Level,
    /// 设备缺的通道，不缺为 `None`。
    pub device_lacks: Option<Channel>,
    /// 三方合起来该用哪一级。做效果的一方读它。
    pub effective: Level,
    /// 场景实际在用哪一级。没有渲染器时算不出来，为 `None`。
    pub used: Option<Level>,
    /// 和请求不同的原因。
    pub reason: Option<Reason>,
}

/// 全部画质项的情况。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    items: [ItemReport; Item::ALL.len()],
    /// 光影包声明里自相矛盾的地方。
    pub problems: Vec<String>,
    /// 有通道用不了时，显卡或驱动给的原话。
    pub device_why: Option<String>,
}

impl Report {
    /// 某一项的情况。
    pub fn get(&self, item: Item) -> &ItemReport {
        &self.items[item as usize]
    }

    /// 全部，顺序同 [`Item::ALL`]。
    pub fn items(&self) -> &[ItemReport] {
        &self.items
    }

    /// 按场景实际在画的填上 [`ItemReport::used`]。
    #[must_use]
    pub fn observed(mut self, running: impl Fn(Item) -> bool) -> Self {
        for r in &mut self.items {
            let on = r.effective.on();
            let seen = on && running(r.item);
            r.used = Some(if seen { r.effective } else { Level::Off });
            if on && !seen {
                r.reason = Some(Reason::NotRunning);
            }
        }
        self
    }
}

/// 逐项算出实际用哪一级。各项互不影响：改一项，别的项结果不变。
pub fn resolve(request: &Request, pack: &PackSupply, device: &DeviceSupply) -> Report {
    Report {
        items: Item::ALL.map(|item| one(item, request.level(item), pack, device)),
        problems: pack.problems(),
        device_why: device.why.clone(),
    }
}

/// 一项的结果，[`ItemReport::used`] 留空。
pub(super) fn one(
    item: Item,
    requested: Level,
    pack: &PackSupply,
    device: &DeviceSupply,
) -> ItemReport {
    let spec = item.spec();
    let given = pack.level(item);
    let device_lacks = device.channels.lacks(spec.needs);
    let pack_lacks = pack.channels.lacks(spec.needs);
    let (effective, reason) = if spec.ready == Ready::Planned {
        (Level::Off, Reason::NotReady)
    } else if let Some(channel) = device_lacks {
        (Level::Off, Reason::Device(channel))
    } else if let Some(channel) = pack_lacks {
        (Level::Off, Reason::Pack(channel))
    } else if !pack.alone(item) {
        (given, Reason::Fixed(given))
    } else {
        (requested.min(given), Reason::Most(given))
    };
    ItemReport {
        item,
        requested,
        pack: given,
        device_lacks,
        effective,
        used: None,
        reason: (effective != requested).then_some(reason),
    }
}
