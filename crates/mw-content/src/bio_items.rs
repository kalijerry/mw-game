//! 生物制造和神经处理器的设备、厂内中间料和用途配方（数量全部暂定）。
//!
//! 工序在 `mw-factory-host` 的生物制造厂、数据中心和电路板厂，分批发酵和废液处理在 `data/topics/bio.json`。
//! 处理器训练成排产、图像检测还是预测维护由玩家在装配机上选；改用途要再花一台服务器的算力重训。

use crate::whole_machines::{parts, parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 13] = [
    ("plant_terminal_bio", "生物制造厂终端", &parts(16, 8, 6)),
    ("bio_sterilizer", "灭菌罐", &parts_t6(24, 8, 2)),
    ("bio_seed_tank", "菌种扩培罐", &parts_t6(16, 8, 2)),
    ("bio_fermenter", "连续发酵罐", &parts_t6(32, 12, 4)),
    ("bio_centrifuge", "碟片离心机", &parts_t6(24, 16, 2)),
    ("bio_chromatograph", "层析柱组", &parts_t6(24, 4, 4)),
    ("bio_seeder", "支架接种台", &parts_t6(16, 8, 4)),
    ("bio_perfusion", "灌流培养架", &parts_t6(24, 4, 4)),
    ("bio_inspector", "组织成熟检测台", &parts_t6(16, 8, 8)),
    ("bio_bonder", "电极接合台", &parts_t6(16, 8, 8)),
    ("dc_rack_neural", "神经机架", &parts_t6(16, 4, 4)),
    (
        "dc_rack_predictive",
        "预测维护机柜",
        &[
            ("dc_rack_t6", 1),
            ("processor_predict", 1),
            ("plate_titanium", 8),
        ],
    ),
    (
        "pcb_tester_neural",
        "神经视觉检测台",
        &[
            ("pcb_tester_t5", 1),
            ("processor_vision", 1),
            ("plate_titanium", 8),
        ],
    ),
];

/// 厂内流转的料：编号、名字、颜色。
const GOODS: [Good; 14] = [
    ("industrial_strain", "工业菌株", 0xb8_c2_6a),
    ("crude_enzyme", "粗酶", 0xc9_a8_5c),
    ("enzyme_prep", "酶制剂", 0xe0_c2_72),
    ("bioplastic_resin", "生物塑料粒", 0xd6_dc_c0),
    ("dead_cells", "失活细胞", 0x8a_86_74),
    ("gel_scaffold", "凝胶支架", 0xbf_e0_da),
    ("seeded_scaffold", "接种支架", 0xc8_d6_b0),
    ("raw_tissue", "待检组织", 0xd8_c8_b8),
    ("mature_tissue", "成熟组织", 0xe8_d8_c4),
    ("electrode_array", "电极阵列", 0xd4_b0_48),
    ("neural_tissue", "神经组织片", 0xa8_b8_d8),
    ("processor_schedule", "排产处理器", 0x5a_8a_c8),
    ("processor_vision", "图像检测处理器", 0x5a_b8_8a),
    ("processor_predict", "预测维护处理器", 0xb8_7a_c0),
];

/// 装配机配方：支架、电极、训练与重训，以及副产物和产物的去处。
const USES: [Use; 14] = [
    (
        "gel_scaffold",
        ("gel_scaffold", 8),
        &[("glass_fiber", 2), ("enzyme_prep", 1)],
    ),
    (
        "electrode_array",
        ("electrode_array", 4),
        &[("wire_platinum", 4), ("plate_plastic", 2), ("ic_g3", 1)],
    ),
    (
        "train_schedule",
        ("processor_schedule", 1),
        &[("neural_tissue", 1), ("server_node", 1)],
    ),
    (
        "train_vision",
        ("processor_vision", 1),
        &[
            ("neural_tissue", 1),
            ("server_node", 1),
            ("laser_source", 1),
        ],
    ),
    (
        "train_predict",
        ("processor_predict", 1),
        &[("neural_tissue", 1), ("server_node", 1), ("signal_wire", 4)],
    ),
    (
        "retrain_schedule_vision",
        ("processor_vision", 1),
        &[("processor_schedule", 1), ("server_node", 1)],
    ),
    (
        "retrain_vision_predict",
        ("processor_predict", 1),
        &[("processor_vision", 1), ("server_node", 1)],
    ),
    (
        "retrain_predict_schedule",
        ("processor_schedule", 1),
        &[("processor_predict", 1), ("server_node", 1)],
    ),
    (
        "bioplastic_plate",
        ("plate_plastic", 2),
        &[("bioplastic_resin", 2)],
    ),
    (
        "bioplastic_sheet",
        ("sheet_polyethylene", 2),
        &[("bioplastic_resin", 2), ("enzyme_prep", 1)],
    ),
    ("compost_cells", ("fertilizer", 2), &[("dead_cells", 4)]),
    (
        "feed_cells",
        ("feed_mix", 2),
        &[("dead_cells", 2), ("plank", 1)],
    ),
    (
        "biopolymer_pipe",
        ("tube_polypropylene", 2),
        &[("bioplastic_resin", 3), ("glass_fiber", 1)],
    ),
    (
        "enzyme_glue",
        ("glue", 4),
        &[("enzyme_prep", 1), ("plank", 4)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
