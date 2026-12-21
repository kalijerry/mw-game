//! 站点页内容：宿主无关地描述“这座站点现在怎样、能按哪些按钮”。
//!
//! 只给稳定键和数值，文字由客户端本地化；按钮是一条站点命令（操作名与参数）。
//! 新增一种站点时在 [`describe_site`] 里登记自己的描述函数。

use mw_runtime::World;

/// 一行的值：原样显示的文本，或需要本地化的键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteValue {
    /// 数字、清单等原样文本。
    Text(String),
    /// 状态词的稳定键，例如 `busy`。
    Key(&'static str),
}

/// 一个按钮对应的站点命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteAction {
    /// 按钮的稳定键。
    pub key: &'static str,
    /// 站点模块目标名。
    pub target: &'static str,
    /// 操作名。
    pub op: &'static str,
    /// 坐标之后的参数。
    pub args: &'static str,
}

/// 一页站点内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SitePage {
    /// 站点种类键，例如 `lab`。
    pub kind: &'static str,
    /// 状态行：行键与值。
    pub rows: Vec<(&'static str, SiteValue)>,
    /// 按钮。
    pub actions: Vec<SiteAction>,
}

/// 按方块名描述 `pos` 处的站点；没有站点或该种类还没有页面时返回 `None`。
pub fn describe_site(block: &str, sim: &World, pos: [i32; 3]) -> Option<SitePage> {
    match block {
        #[cfg(feature = "culture")]
        crate::LAB_TERMINAL_BLOCK => lab(sim, pos),
        _ => {
            let _ = (sim, pos);
            None
        }
    }
}

#[cfg(feature = "culture")]
fn lab(sim: &World, [x, y, z]: [i32; 3]) -> Option<SitePage> {
    use mw_mod_culture::{CultureSnapshot, CULTURE_ID};
    let (_, views) = sim.snapshot::<CultureSnapshot>()?;
    let view = views.get(&mw_runtime::BlockPos::new(x, y, z))?;
    let act = |key, op, args| SiteAction {
        key,
        target: CULTURE_ID,
        op,
        args,
    };
    let stock: Vec<String> = view
        .stock
        .iter()
        .map(|(id, n)| format!("{id} ×{n}"))
        .collect();
    let lab_state = match (&view.lab_stall, view.busy) {
        (Some(_), _) => "stalled",
        (None, true) => "busy",
        (None, false) => "idle",
    };
    let vat_state = if view.vat_stall.is_some() {
        "stalled"
    } else {
        "running"
    };
    let (known, total) = view.bank;
    Some(SitePage {
        kind: "lab",
        rows: vec![
            ("bank", SiteValue::Text(format!("{known} / {total}"))),
            ("lab", SiteValue::Key(lab_state)),
            ("vat", SiteValue::Key(vat_state)),
            ("colony", SiteValue::Text(view.colony.to_string())),
            ("genomes", SiteValue::Text(view.genomes.len().to_string())),
            (
                "stock",
                if stock.is_empty() {
                    SiteValue::Key("empty")
                } else {
                    SiteValue::Text(stock.join("，"))
                },
            ),
        ],
        actions: vec![
            act("power_on", "power", "32 64"),
            act("power_off", "power", "0 0"),
            act("nutrient_on", "nutrient", "true"),
            act("nutrient_off", "nutrient", "false"),
        ],
    })
}
