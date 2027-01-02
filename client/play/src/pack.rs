//! 开局玩法包配置与默认开关。

mod enabled_ids;

pub use mw_pack_view::{ActorTypeReg, GameplayPack};

/// 开局时要启用的内置玩法包开关与外部玩法包列表。
pub struct PackConfig {
    /// 是否启用工厂玩法包（编译期须开启 `factory` 特性）。
    pub enable_factory: bool,
    /// 是否启用库网玩法包（编译期须开启 `vault` 特性，且隐含工厂包材料）。
    pub enable_vault: bool,
    /// 是否启用农耕玩法包（编译期须开启 `farm` 特性）。
    pub enable_farm: bool,
    /// 是否启用畜牧玩法包（编译期须开启 `husbandry` 特性）。
    pub enable_husbandry: bool,
    /// 是否启用战斗玩法包（编译期须开启 `combat` 特性）。
    pub enable_combat: bool,
    /// 是否在清单里带上路标包。路标没有单机玩法包实例（桌面叠加界面直接持有路标域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_waypoints: bool,
    /// 是否在清单里带上领地包。领地没有单机玩法包实例（桌面叠加界面直接持有领地域），
    /// 这个开关只让包清单与服务端一致，联机握手要求清单逐项相同。
    pub enable_claims: bool,
    /// 是否在清单里带上饮食包（单机由核心生命与厨房模块直接持有，开关用于与服务端清单一致）。
    pub enable_diet: bool,
    /// 是否在清单里带上勘测包（经 `mw-packs::survey` 接入，开关用于与服务端清单一致）。
    pub enable_survey: bool,
    /// 是否在清单里带上门网络包（经 `mw-packs::gates` 接入，开关用于与服务端清单一致）。
    pub enable_gates: bool,
    /// 是否启用铁甲蒸汽海战可选玩法包（默认关闭，建世界时按需打开）。
    pub enable_naval: bool,
    /// 本局是完整版还是轻量版；联机局取自服务端下发的清单。
    pub edition: mw_packs::Edition,
    /// 宿主额外挂载的玩法包。有清单的按依赖计划执行，无清单的随后按传入顺序执行。
    pub packs: Vec<Box<dyn GameplayPack>>,
}

// 默认特性下内置开关为 true，不能直接 derive Default。
#[allow(clippy::derivable_impls)]
impl Default for PackConfig {
    fn default() -> Self {
        Self {
            enable_factory: cfg!(feature = "factory"),
            enable_vault: cfg!(feature = "vault"),
            enable_farm: cfg!(feature = "farm"),
            enable_husbandry: cfg!(feature = "husbandry"),
            enable_combat: cfg!(feature = "combat"),
            enable_waypoints: true,
            enable_claims: true,
            enable_diet: true,
            enable_survey: true,
            enable_gates: true,
            enable_naval: false,
            edition: Default::default(),
            packs: Vec::new(),
        }
    }
}
