//! 站点页专题视图模型（纯数据，严守 `mw-ui` 零玩法依赖）。
//!
//! 外壳将 `SitePage` 或交易报价翻译为对应的脱敏展示结构，本模块只描述排版语义、
//! 数值、比例、色码、`ItemId` 图标与按钮动作下标。

use crate::machine::Tone;
use crate::site_diagram::Layer;
use mw_items::ItemId;

/// 站点页六大布局专题枚举。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SiteLayout {
    /// 能源与核电控制台（发电站、储能塔、反应釜、解析炉、催化熔炉、发生器）。
    PowerStation,
    /// 多方块与厂房分层蓝图视窗。
    Blueprint,
    /// 农牧、温室、蜂场与生物实验室。
    BioFarm,
    /// 谐质魔法与研究树页。
    EssenceResearch,
    /// 村民交易双栏界面。
    Trade,
    /// 状态、多选一、量条与装取格的控制台。
    Console,
    /// 升级版结构化通用站点卡片基座（解谜盘面、港口、立库、灶台、发射场等）。
    #[default]
    General,
}

/// 专题视图数据容器。
#[derive(Clone, Debug, PartialEq)]
pub enum SiteView {
    Power(PowerView),
    Blueprint(BlueprintView),
    Bio(BioView),
    Essence(EssenceView),
    Trade(TradeView),
    Console(super::console_model::ConsoleView),
    General(GeneralView),
}

impl Default for SiteView {
    fn default() -> Self {
        Self::General(GeneralView::default())
    }
}

impl SiteView {
    /// 返回该视图对应的专题枚举。
    pub fn layout(&self) -> SiteLayout {
        match self {
            Self::Power(_) => SiteLayout::PowerStation,
            Self::Blueprint(_) => SiteLayout::Blueprint,
            Self::Bio(_) => SiteLayout::BioFarm,
            Self::Essence(_) => SiteLayout::EssenceResearch,
            Self::Trade(_) => SiteLayout::Trade,
            Self::Console(_) => SiteLayout::Console,
            Self::General(_) => SiteLayout::General,
        }
    }
}

/// 发电站/能源专题的单机组或堆芯卡片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerUnitView {
    pub label: String,
    pub status: String,
    pub tone: Tone,
    /// 附加说明（如停机原因、阀位或坐标）。
    pub detail: Option<String>,
    /// 可选关联的单机启停/停堆按钮下标。
    pub action_idx: Option<usize>,
    /// 若该按钮为紧急停堆类危险操作，渲染为 `Danger` 变体。
    pub danger_action: bool,
}

/// 能源与核电控制台视图模型。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerView {
    pub output_label: String,
    pub output_value: String,
    /// 归一化运行/出力占比（`0.0..=1.0`），若无上限则由运行台数占比估算。
    pub load_ratio: f32,
    pub running_units: usize,
    pub total_units: usize,
    pub fault_units: usize,
    pub units: Vec<PowerUnitView>,
    /// 紧急停堆防护区按钮下标（如「全部停堆」与单堆停堆操作）。
    pub scram_all_idx: Option<usize>,
    pub scram_indices: Vec<usize>,
    /// 其他辅助说明行（如未识别字段或位置提示）。
    pub notes: Vec<(String, Tone)>,
}

/// 蓝图缺料清单中的单条物料。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintItem {
    pub item: Option<ItemId>,
    /// 没有 `ItemId` 贴图时的回退代表色。
    pub color: [u8; 3],
    pub name: String,
    pub needed: u32,
}

/// 多方块与厂房分层蓝图视窗视图模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlueprintView {
    pub layers: Vec<Layer>,
    pub items: Vec<BlueprintItem>,
    pub total_missing: u32,
    pub wrong_count: u32,
    /// 默认是否单层逐层浏览（`true` = L1..LN 步进，`false` = 全览平面）。
    pub single_layer: bool,
    pub selected_layer: usize,
    pub gap_look_idx: Option<usize>,
    pub gap_toggle_idx: Option<usize>,
    pub gap_hidden: bool,
    pub primary_action_idx: Option<usize>,
    pub hall_action_idx: Option<usize>,
    /// 4 色图例文字：已就位 / 缺失 / 错块 / 控制器。
    pub legend: [String; 4],
    /// 附加说明文字。
    pub notes: Vec<(String, Tone)>,
}

/// 农牧/温室/蜂场顶部环境与生态因子。
#[derive(Clone, Debug, PartialEq)]
pub struct BioFactor {
    pub label: String,
    pub value_text: String,
    /// `0.0..=1.0` 指示条比例。
    pub ratio: f32,
    /// `true` 使用水蓝 `func_fluid`，`false` 使用生态绿 `func_logistics`。
    pub fluid: bool,
}

/// 农牧/温室/实验室中部状态与样本卡片。
#[derive(Clone, Debug, PartialEq)]
pub struct BioCard {
    pub item: Option<ItemId>,
    pub color: [u8; 3],
    pub label: String,
    pub value: String,
    pub tone: Tone,
    /// 可选生长/培育/存量进度条（`0.0..=1.0`）。
    pub progress: Option<f32>,
}

/// 农牧、温室与生物实验室视图模型。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BioView {
    pub factors: Vec<BioFactor>,
    pub cards: Vec<BioCard>,
    /// 底部按钮分组分界：前 `control_count` 个为控制/操作，后续为投取/模块按钮。
    pub control_count: usize,
}

/// 谐质徽章芯片（彩色圆点 + 名称 + 等宽计数）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EssenceChip {
    pub label: String,
    pub count: u32,
    pub color: [u8; 3],
}

/// 研究节点三态层级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResearchNodeState {
    Unlocked,
    Ready,
    Locked,
}

/// 研究树结构化节点卡片。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResearchNode {
    pub label: String,
    pub state: ResearchNodeState,
    pub cost: Vec<EssenceChip>,
    /// `Ready` 状态且存在解锁按钮时的按钮下标。
    pub action_idx: Option<usize>,
}

/// 谐质魔法与研究树视图模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EssenceView {
    /// 顶部概括状态卡片（如储量、法阵、样本、已解锁比）。
    pub stats: Vec<(String, String, Tone)>,
    /// 顶部谐质余量徽章芯片。
    pub chips: Vec<EssenceChip>,
    /// 研究节点列表。
    pub nodes: Vec<ResearchNode>,
}

/// 村民交易买卖方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TradeSide {
    /// 玩家卖出物品换工分。
    Sell,
    /// 玩家花工分买入物品。
    Buy,
}

/// 村民交易单条报价视图模型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeOfferView {
    pub item: Option<ItemId>,
    pub color: [u8; 3],
    pub name: String,
    pub count: u32,
    pub coins: u64,
    pub side: TradeSide,
    pub ready: bool,
    pub sold_out: bool,
    pub action_idx: usize,
    /// 解锁阶位（`1..=5`）。
    pub tier: u8,
    /// 本窗口剩余可交易手数。
    pub remaining: u32,
    /// 本窗口限购总手数。
    pub daily_limit: u32,
    /// 相对原价千分比增减（负数折扣，正数涨价）。
    pub discount_permille: i32,
    /// 是否为可预测锚点货单。
    pub predictable: bool,
    /// 可选附属标签（探险图目标或铭文类别已本地化短文）。
    pub meta_label: Option<String>,
    /// 一键补料快捷按钮对应的手数与动作下标（可成交时提供）。
    pub quick_lots: u32,
    pub quick_action_idx: Option<usize>,
}

/// 村民交易双栏界面视图模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeView {
    pub villager_name: String,
    pub profession: String,
    pub coins_label: String,
    pub coins_value: u64,
    /// 阶位与经验读数（如 `新手 · 经验 4/10`）。
    pub tier_label: String,
    /// 永久治愈折扣层数（`> 0` 时展示徽标）。
    pub cured_stacks: u8,
    /// 是否激活村落英雄折扣。
    pub hero_active: bool,
    pub offers: Vec<TradeOfferView>,
}

/// 通用结构化站点卡片基座视图模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneralView {
    /// 判定为「物料投取区」的按钮下标（其余归入「控制命令区」）。
    pub transfer_indices: Vec<usize>,
    /// 按钮区是否显式展示双区分隔标签。
    pub show_group_headers: bool,
}

/// 将稳定的谐质键映射为高辨识度语义 RGB 色点（供 `EssenceChip` 使用）。
pub fn essence_color(key: &str) -> [u8; 3] {
    match key {
        "rigid" => [146, 166, 184],
        "flow" => [74, 163, 232],
        "heat" => [240, 128, 72],
        "decay" => [138, 178, 92],
        "tough" => [186, 148, 96],
        "cast" => [228, 139, 60],
        "rust" => [184, 96, 72],
        "steam" => [198, 224, 232],
        "silt" => [156, 132, 98],
        "ash" => [136, 138, 148],
        "free" => [172, 144, 242],
        _ => [53, 210, 224],
    }
}

/// 转发本地化查表（全部键已登记于 `zh_cn.txt` 与 `en_us.txt`）。
pub(crate) fn tr_key(key: &str) -> String {
    crate::i18n::tr(key)
}
