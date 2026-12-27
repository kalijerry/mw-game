//! 每座厂按一键图纸搭好后喂多少料、该出多少成品，全部按工序表手算。

/// 料与数量：固体按件，流体按毫升。
type Goods = &'static [(&'static str, u32)];

/// 一座厂的一次生产。
pub struct Case {
    /// 图纸。
    pub print: &'static str,
    /// 一个进料口放一样。
    pub goods: Goods,
    /// 一个进液口灌一样。
    pub fluids: Goods,
    /// 出厂的成品和件数。
    pub made: (&'static str, u32),
    /// 料都进厂以后，这么久一定做完。
    pub ms: u64,
}

/// 4 份多晶硅、2 只坩埚拉两根晶锭（氢 200）切 8 片；洗 2 批用水 400；镀膜 2 批用氧 200；写 2 张掩模版，曝光 2 批（每批 4 片、1 张版）用水 800；刻蚀 8 批用氢 400，
/// 满洁净时每批 8 枚。
pub const CHIP: Case = Case {
    print: "chip_shop",
    goods: &[
        ("polysilicon", 4),
        ("quartz_crucible", 2),
        ("mask_blank", 2),
    ],
    fluids: &[
        ("hydrogen", 600),
        ("distilled_water", 1_200),
        ("oxygen", 200),
    ],
    made: ("chip_g2", 56),
    ms: 240_000,
};

/// 8 枚裸片分 2 批贴片（焊锡 40）、2 批键合（线 2），塑封一批（沙 1、石脑油 100）。
pub const PACK: Case = Case {
    print: "pack_shop",
    goods: &[
        ("chip_g2", 8),
        ("copper_plate", 1),
        ("wire", 2),
        ("sand", 1),
    ],
    fluids: &[("molten_tin", 100), ("naphtha", 100)],
    made: ("ic_g2", 8),
    ms: 90_000,
};

/// 8 煤出 6 焦；12 矿配 4 焦得铁水 1200；吹两炉用氧 600；连铸 4 批用水 1200，出 12 锭，轧成 16 块板。
pub const STEEL: Case = Case {
    print: "steel_hall",
    goods: &[("coal", 8), ("iron_ore", 12)],
    fluids: &[("oxygen", 600), ("water", 1_200)],
    made: ("plate_steel", 16),
    ms: 120_000,
};

/// 10000 毫升原油得轻气 1000，正好聚合一釜。
pub const REFINERY: Case = Case {
    print: "refinery_hall",
    goods: &[("catalyst", 1)],
    fluids: &[("crude_oil", 10_000)],
    made: ("plate_plastic", 5),
    ms: 150_000,
};

/// 16 铝土配 2 碱、800 水得 8 氧化铝；两槽各用 1 焦，得铝水 800，铸 8 锭。
pub const ALUM: Case = Case {
    print: "alum_shop",
    goods: &[("ore_bauxite", 16), ("lye", 2), ("coke", 2)],
    fluids: &[("water", 800)],
    made: ("ingot_aluminum", 8),
    ms: 120_000,
};

/// 两份料：16 矿配 4 沙、氧 800 得 24 冰铜；吹炼用氧 600；精炼用 2 煤、浇铸用水 1200 得 24 阳极；
/// 电解 3 批（每批 8 块出 7 块）得 21 阴极铜，够铸一批 12 锭，拉 6 批线，每批 5 根。
pub const COPPER: Case = Case {
    print: "copper_shop",
    goods: &[("copper_ore", 16), ("sand", 4), ("coal", 2)],
    fluids: &[("oxygen", 1_400), ("water", 1_200), ("sulfuric_acid", 600)],
    made: ("wire", 30),
    ms: 360_000,
};

/// 2 石灰石、1 煤烧 4 纯碱；4 锅各用 6 沙、1 纯碱、1 煤，出 8 块玻璃。
pub const GLASS: Case = Case {
    print: "glass_shop",
    goods: &[("sand", 24), ("limestone", 2), ("coal", 5)],
    fluids: &[],
    made: ("glass", 32),
    ms: 120_000,
};

/// 两份料搅 4 批、出 16 只电芯，装 2 个电池组。隔膜卷芯只用 16 张。
pub const BATTERY: Case = Case {
    print: "battery_hall",
    goods: &[
        ("powder_nickel", 8),
        ("lithium_salt", 12),
        ("graphite_powder", 8),
        ("foil_aluminum", 4),
        ("copper_plate", 4),
        ("separator_film", 16),
        ("plate_steel", 8),
    ],
    fluids: &[("naphtha", 800)],
    made: ("battery_pack_t2", 2),
    ms: 240_000,
};

/// 4 片基板镀膜用 1 铜板，曝光用水 200，刻蚀用溶剂 200；配 4 片彩膜玻璃灌液晶 2 批（石脑油 200）出 24 块，
/// 贴片 6 批用芯片 6、塑料板 6。
pub const DISPLAY: Case = Case {
    print: "display_shop",
    goods: &[
        ("substrate_glass", 8),
        ("copper_plate", 1),
        ("ic_g2", 6),
        ("plate_plastic", 6),
    ],
    fluids: &[("distilled_water", 200), ("solvent", 200), ("naphtha", 200)],
    made: ("display_panel", 24),
    ms: 180_000,
};

/// 12 沙、4 焦铸一锭，切 36 片；扩散 3 批用氧 300；印 3 批用 3 银线；6 片一批层压 6 批，每批 2 块板。
pub const SOLAR: Case = Case {
    print: "solar_shop",
    goods: &[
        ("sand", 12),
        ("coke", 4),
        ("wire_silver", 3),
        ("glass", 6),
        ("plate_aluminum", 6),
    ],
    fluids: &[("oxygen", 300)],
    made: ("solar_panel_t1", 12),
    ms: 180_000,
};

/// 一辆小车 15 段车身，烘干一批 8 段，得做 16 段：32 钢板、4 涂料。其余部件用现成的。
pub const CAR: Case = Case {
    print: "car_shop",
    goods: &[
        ("plate_steel", 32),
        ("paint_white", 4),
        ("glass", 6),
        ("vehicle_engine", 3),
        ("vehicle_wheel", 4),
        ("vehicle_core", 1),
    ],
    fluids: &[],
    made: ("vehicle_kit_car", 1),
    ms: 260_000,
};

/// 一条船 27 个分段，一批 4 段，得做 28 段：56 钢板、7 涂料。舵、桨、发动机和核心用现成的。
pub const SHIP: Case = Case {
    print: "ship_shop",
    goods: &[
        ("plate_steel", 56),
        ("paint_white", 7),
        ("vehicle_engine", 6),
        ("vehicle_core", 1),
        ("vehicle_propeller", 1),
        ("vehicle_fin", 2),
    ],
    fluids: &[],
    made: ("vehicle_kit_boat", 1),
    ms: 420_000,
};

/// 一枚探空火箭：贮箱用铝板 16、钛板 4，发动机用钛板 8、铜板 8、芯片 1，试车用燃油 500、氧 1000，总装再用芯片 1；
/// 装罐架另用氢 500、氧 1000。
pub const ROCKET: Case = Case {
    print: "rocket_shop",
    goods: &[
        ("plate_aluminum", 16),
        ("plate_titanium", 12),
        ("copper_plate", 8),
        ("ic_g3", 2),
    ],
    fluids: &[("fuel_oil", 500), ("oxygen", 2_000), ("hydrogen", 500)],
    made: ("rocket_sounding", 1),
    ms: 180_000,
};

/// 32 沤制纤维梳出 40 条子，纺 50 细纱，并出 54 线（余 2），织 30 帆布（余 6）。
/// 宽幅机 96 粗纱出 28 匹布，漂白机漂三批 24 匹（余 4），用灰 6、水 1500。
pub const TEXTILE: Case = Case {
    print: "textile_shop",
    goods: &[("retted_fiber", 32), ("yarn", 96), ("ash_plant", 6)],
    fluids: &[("water", 1_500)],
    made: ("canvas", 30),
    ms: 180_000,
};

/// 钢锭 16 配 1 副锻模锻出 16 件，一半调质成轴，一半配焦炭 4 做齿轮；两批箱体出 4 台减速箱，
/// 总装出 4 台驱动件（润滑脂 4）。另一边 8 件半成品用润滑脂 2 跑合出 7 件优级。
/// 用油：调质和齿轮各 1 批，淬火油共 2000；齿轮一批冷却液 500。
pub const DRIVELINE: Case = Case {
    print: "driveline_hall",
    goods: &[
        ("ingot_steel", 16),
        ("forging_die", 1),
        ("coke", 4),
        ("housing_machined", 4),
        ("ball_bearing", 16),
        ("rubber_gasket", 4),
        ("drive_t3", 4),
        ("motor_constant", 4),
        ("coupling_t4", 4),
        ("brake_t4", 4),
        ("lubricating_grease", 6),
        ("drive_blank_t5", 8),
    ],
    fluids: &[("quench_oil", 2_000), ("cutting_coolant", 500)],
    made: ("drive_t4", 4),
    ms: 300_000,
};
