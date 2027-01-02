pub use mw_items::fill_plan::FillMode;
use mw_items::ItemStack;

use crate::form_screen::FormChoice;
use crate::label_screen::TagChoice;
use crate::list_screen::ListChoice;
use crate::route_screen::RouteChoice;
use crate::settings::Settings;
use crate::vault_screen::VaultQuery;

/// 界面交给游戏处理的结果。界面本身不碰世界。
// 设置整份放在里面，比别的项大；一次点击才有一个，不值得装箱。
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    /// 把物品丢到玩家面前。
    Drop(ItemStack),
    /// 界面已关闭，客户端应重新接管鼠标。
    Closed,
    /// 有界面打开，客户端应释放鼠标。
    Opened,
    SettingsChanged(Box<Settings>),
    /// 光影包页上的操作，含原生扩展的授权决定，交给宿主处理。
    ShaderPack(crate::shader_packs::PackIntent),
    /// 单独静音页请求试听一条声音（忽略单独静音与冷却，仍受总音量与分类音量控制）。
    PreviewSound {
        id: String,
        channel: crate::settings::audio::SoundChannel,
    },
    /// 实验页点了第几项，以及点完是开是关。
    ToggleLab(usize, bool),
    /// 实验页点了“跑性能测试”。
    LabBench,
    /// 任务书里的领取、交付或勾选，宿主交给服务端。
    Quest(mw_quest::Command),
    /// 任务书的追踪或章节栏收放变了，已写进设置，宿主落盘。
    QuestTracked,
    /// 设置页点了“性能测试…”：宿主保存并离开当前界面，换到性能测试页。
    OpenPerfTest,
    /// 玩家在标签页点了应用。游戏把它写进标签表并给手持打标机对准的线路打标。
    ApplyTag(TagChoice),
    /// 玩家在名单页点了应用：各行名单按打开时的顺序。
    ApplyLists(ListChoice),
    /// 玩家在设置表单点了应用或取下。
    ApplyForm(FormChoice),
    /// 玩家在调度节点页点了应用：完整的新设置行，第一条是清空。
    ApplyRoute(RouteChoice),
    /// 同频窗口向宿主提交设置或存取，等待权威快照后刷新。
    Frequency {
        pos: [mw_coord::Coord; 3],
        spec: String,
    },
    /// 砂床窗口里做了一件事，窗口保持打开。
    Casting(crate::casting_screen::CastingCmd),
    /// 制图台窗口发出的放大、复制或锁定请求，窗口保持打开。
    Cartography(crate::cartography_screen::CartographyCmd),
    /// 铭刻附魔三页签界面发出的交互或事务请求，窗口保持打开。
    Enchant(crate::enchant_screen::EnchantCmd),
    /// 载具蓝图工坊与车队/停靠管理面板发出的指令。
    Fleet(crate::fleet_screen::FleetCmd),
    /// 站点页按下了第几个按钮，页面保持打开。
    SitePress(usize),
    /// 机器窗口里点了“补盖厂房”按钮。
    CoverHall,
    /// 库网终端的查询条件变了，游戏重新查询并换上新条目。
    VaultQuery(VaultQuery),
    /// 从库网取出，流体 `amount` 是毫升。取出的东西放进背包由游戏处理。
    VaultTake {
        fluid: bool,
        key: u32,
        amount: u64,
    },
    /// 把背包这一格整堆存入库网。
    VaultPut {
        slot: usize,
    },
    /// 把光标上拿着的物品存入库网，`one` 为真只存一件。
    VaultPutCursor {
        one: bool,
    },
    /// 合成终端的摆放变了：外壳据此算出成品预览并换上。
    VaultPattern([Option<u32>; 9]),
    /// 点了成品：按摆放从网络取料制作，`all` 为真时连续做到上限。
    VaultCraft {
        pattern: [Option<u32>; 9],
        all: bool,
    },
    /// 库网终端内自底向上一键连锁合成（单机与联机统一经稳定 `recipe_id` 派发）。
    VaultChainCraft {
        steps: Vec<(String, u32)>,
        pull_player: bool,
    },
    /// 库网终端 BOM 一键派单预演：请求宿主对目标列表调用 `mw-vault::plan::expand` 核对原料与工位。
    VaultOrderDispatchPlan {
        targets: Vec<(String, u64)>,
        local_steps: Vec<(String, u32)>,
        missing_patterns: Vec<String>,
    },
    /// 玩家在库网终端预演弹窗确认后，批量提交 `OrderStart` 启动工单。
    VaultOrderDispatchConfirm {
        targets: Vec<(String, u64)>,
    },
    /// 编码终端的摆放变了：外壳据此算出合成成品。
    PatternEdit(Box<crate::pattern_screen::PatternCells>),
    /// 把摆好的内容写成一张工艺卡。
    PatternWrite(Box<crate::pattern_screen::PatternCells>),
    /// 供料终端：取下第 `group` 组第 `slot` 格的卡。
    PatternTake {
        group: usize,
        slot: usize,
    },
    /// 供料终端：把手持的卡放进这个空格。
    PatternPut {
        group: usize,
        slot: usize,
    },
    /// 把背包第 `bag` 格的工艺卡放进第 `group` 组的第 `slot` 个卡位。
    CardPut {
        group: usize,
        slot: usize,
        bag: usize,
    },
    /// 库网终端：给这种物品下单。
    OrderOpen {
        item: u32,
    },
    /// 库网终端：打开订单进度。
    OrderJobs,
    /// 下单窗口：算一份计划。
    OrderPlan {
        item: u32,
        qty: u64,
    },
    /// 下单窗口：确认开工。
    /// 让网络里这种物品保持不少于 `qty` 个。
    OrderKeep {
        item: u32,
        qty: u64,
    },
    OrderStart {
        item: u32,
        qty: u64,
    },
    /// 订单列表：撤单、放弃或清除。
    OrderCancel {
        id: u64,
    },
    /// 磁盘驱动器窗口：取出这个盘位里的盘。
    DriveEject {
        slot: usize,
    },
    /// 磁盘驱动器窗口：把手持的盘插进这个空盘位。
    DriveInsert {
        slot: usize,
    },
    /// 磁盘驱动器窗口：这个盘位里的盘换下一档优先级。
    DrivePriority {
        slot: usize,
    },
    /// 磁盘驱动器窗口：这个盘位里的盘指定或解除指定种类。
    DrivePartition {
        slot: usize,
    },
    /// 通用机柜窗口：点了这个插槽（插手上的部件，或拆下来，由外壳决定）。
    CabinetClick {
        slot: usize,
    },
    /// 玩家明确点下销毁或取回按钮。
    Dispose {
        recover: bool,
    },
    /// 玩家在轮盘、交互菜单或动作搜索里选了一个动作；宿主按 id 执行。
    RunAction(String),
    /// 轮盘摆法改了，设置里已换上新的，宿主落盘。
    WheelChanged(Vec<String>),
    /// 收藏栏与配方组数据变更，宿主落盘到独立收藏文件。
    BookmarksChanged,
    /// 将文本写入系统剪贴板（由客户端宿主执行）。
    CopyClipboard(String),
    /// 请求客户端宿主读取系统剪贴板并经 `UiEvent::Paste` 回传。
    RequestPaste,
    /// 原子配方填料：宿主按模式从背包、行囊、副手与可达未上锁容器将原料填入合成格。
    FillRecipe {
        recipe_id: String,
        dim: u8,
        mode: mw_items::fill_plan::FillMode,
    },
    /// BOM 自底向上一键连锁合成：宿主补全可达邻近容器后走单机/联机原子权威事务。
    ChainCraft(mw_items::craft_plan::ChainCraftSpec),
    SaveGame,
    /// 把单人世界开放给局域网。
    LanOpen {
        /// 房主的用户名。
        name: String,
        /// 为空表示不要密码。
        password: String,
        /// 开放期间让所有人用玩法指令。
        cheats: bool,
    },
    /// 关掉局域网开放。
    LanClose,
    QuitToTitle,
    ExitGame,
    /// 存盘退出，再把游戏开起来，让要重启的设置生效。
    Restart,
}
