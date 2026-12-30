//! 只对本次已授权快照生成展示结果，不持有上次查询缓存。
use std::collections::BTreeSet;

/// 目标要求的挖掘工具类型与最低硬度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    /// 所需工具类型标识。
    pub kind: String,
    /// 所需最低工具硬度。
    pub hardness: u8,
}
/// 玩家当前手持工具的类型与硬度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// 当前工具类型标识。
    pub kind: String,
    /// 当前工具硬度。
    pub hardness: u8,
}
/// 被观察设备的当前运行状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// 运行中。
    Running,
    /// 空闲。
    Idle,
    /// 已暂停，附带暂停原因。
    Paused(String),
}
/// 准星观察查询的已授权只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// 目标显示名称。
    pub name: String,
    /// 可选的挖掘工具与硬度要求。
    pub need: Option<Need>,
    /// 可选的设备运行状态。
    pub status: Option<Status>,
    /// 可选的当前加工进度（毫秒）。
    pub progress_ms: Option<u64>,
    /// 可选的预计完成耗时（毫秒）。
    pub eta_ms: Option<u64>,
    /// 观察者是否有权查看除名称外的详情。
    pub viewer_may_see_detail: bool,
}

/// 按观察快照、手持工具与潜行状态生成提示文本行；无详情权限时仅返回名称。
pub fn look_lines(l: &Look, held: &Held, sneaking: bool) -> Vec<String> {
    let mut lines = vec![l.name.clone()];
    if !l.viewer_may_see_detail {
        return lines;
    }
    if let Some(need) = &l.need {
        lines.push(if held.kind != need.kind || held.hardness < need.hardness {
            format!("需要硬度 {}，当前工具无法挖下", need.hardness)
        } else {
            format!("挖掘：{}，硬度 {}", need.kind, need.hardness)
        });
    }
    if let Some(status) = &l.status {
        lines.push(match status {
            Status::Running => "运行中".to_owned(),
            Status::Idle => "空闲".to_owned(),
            Status::Paused(reason) => format!("暂停：{reason}"),
        });
    }
    if sneaking {
        if let Some(progress) = l.progress_ms {
            lines.push(format!("进度 {progress} 毫秒"));
        }
        if let Some(eta) = l.eta_ms {
            lines.push(format!("预计完成 {eta} 毫秒"));
        } else if l.status.is_some() || l.progress_ms.is_some() {
            lines.push("交期未知".to_owned());
        }
    }
    lines
}

/// 物品查找时参与汇总与高亮的候选容器或网络节点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// 候选所在的世界坐标 `[x, y, z]`。
    pub pos: [i64; 3],
    /// 该候选贡献的物品数量。
    pub count: u32,
    /// 当前玩家是否有权访问该候选。
    pub allowed: bool,
    /// 是否属于统一网络库存节点。
    pub network: bool,
    /// 该网络节点是否可作为取货终端高亮。
    pub pickup_ok: bool,
}

/// 物品查找结果摘要与高亮坐标列表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// 可访问范围内匹配物品的总数（饱和相加）。
    pub total: u32,
    /// 距玩家最近的可取货高亮坐标（同距按坐标字典序取首）。
    pub nearest: Option<[i64; 3]>,
    /// 需高亮显示的目标坐标列表（升序去重）。
    pub highlight: Vec<[i64; 3]>,
    /// 高亮提示持续时间（毫秒，固定为 `5000`）。
    pub expires_in_ms: u64,
}

// 三个 u64 差值的平方和最多 130 位。先比进位，再比低 128 位。
fn distance(a: [i64; 3], b: [i64; 3]) -> (u8, u128) {
    let mut total = 0u128;
    let mut carry = 0;
    for (x, y) in a.into_iter().zip(b) {
        let d = u128::from(x.abs_diff(y));
        let (sum, overflow) = total.overflowing_add(d * d);
        total = sum;
        carry += u8::from(overflow);
    }
    (carry, total)
}

/// 网络库存由调用方先按权限去重汇总，可为同一网络追加 count=0 的取货终端。
/// 普通容器按各轴距离过滤。相同距离的最近目标按坐标字典序取首个。
pub fn find_item(player: [i64; 3], cands: &[Candidate]) -> Found {
    let mut total = 0u32;
    let mut found = BTreeSet::new();
    let mut terminals = BTreeSet::new();
    let mut has_network_stock = false;
    for c in cands.iter().filter(|c| c.allowed) {
        if c.network {
            has_network_stock |= c.count > 0;
            if c.pickup_ok {
                terminals.insert(c.pos);
            }
        } else {
            if c.count == 0
                || player
                    .into_iter()
                    .zip(c.pos)
                    .any(|(a, b)| a.abs_diff(b) > 16)
            {
                continue;
            }
            found.insert(c.pos);
        }
        total = total.saturating_add(c.count);
    }
    if has_network_stock {
        found.extend(terminals);
    }
    let nearest = found.iter().copied().min_by_key(|p| distance(player, *p));
    Found {
        total,
        nearest,
        highlight: found.into_iter().collect(),
        expires_in_ms: 5000,
    }
}
