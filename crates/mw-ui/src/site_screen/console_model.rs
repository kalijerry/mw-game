//! 控制台版面的视图数据：状态、进度、多选一、量条、装取格和读数页。

use crate::machine::Tone;
use mw_items::ItemId;

/// 控制台版面。按钮一律用页面按钮的序号指代。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConsoleView {
    /// 主页与读数页的页签文字。
    pub tabs: [String; 2],
    /// 状态行左右两段。
    pub status: (String, String),
    pub tone: Tone,
    /// 当前这一批的进度（`0.0..=1.0`）；不知道总长就没有。
    pub progress: Option<f32>,
    /// 主页上状态行下面的几行提示（左标签、右内容）。
    pub notes: Vec<(String, String)>,
    pub choices: Vec<ChoiceRow>,
    pub meters: Vec<Meter>,
    pub cells: Vec<Cell>,
    /// 读数页的键值行。
    pub readouts: Vec<(String, String)>,
    /// 没归进上面几类的按钮，照原样排在主页底部。
    pub extras: Vec<usize>,
}

/// 一组多选一。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceRow {
    pub caption: String,
    pub options: Vec<ChoiceOption>,
}

/// 多选一里的一项；不是当前项又没有按钮的画成不可点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceOption {
    pub label: String,
    pub selected: bool,
    pub action: Option<usize>,
    /// 按钮左侧画的物品图标和缺图时的颜色。
    pub item: Option<(ItemId, [u8; 3])>,
}

/// “够不够”量条。
#[derive(Clone, Debug, PartialEq)]
pub struct Meter {
    /// 标签前画的物品图标和缺图时的颜色。
    pub item: Option<(ItemId, [u8; 3])>,
    pub label: String,
    pub value: String,
    pub ratio: f32,
    pub tone: Tone,
}

/// 设备里装的一种东西：点格子放入，点下面的按钮取回。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub item: Option<ItemId>,
    pub color: [u8; 3],
    pub name: String,
    /// 设备里现有件数。
    pub count: u32,
    /// 背包里现有件数。
    pub have: u32,
    pub put: Option<usize>,
    pub take: Option<usize>,
    /// 取回按钮上的字。
    pub take_label: String,
}
