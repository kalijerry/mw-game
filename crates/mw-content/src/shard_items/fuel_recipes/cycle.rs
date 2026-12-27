//! 发电支线的装配件与回收件。消耗过的芯块可替代一部分新料。
use super::Parts;

pub(super) type Row = (&'static str, Parts, &'static str, u32, u64);
pub(super) const ROWS: &[Row] = &[
    (
        "assembler",
        &[("rod_steel", 2), ("gear", 1)],
        "rod_tongs",
        1,
        3000,
    ),
    (
        "assembler",
        &[("fission_rod_fresh", 1), ("plate_steel", 1)],
        "source_rod_t1",
        1,
        6000,
    ),
    (
        "assembler",
        &[("source_rod_t1", 1), ("circuit", 1)],
        "source_rod_t2",
        1,
        9000,
    ),
    (
        "assembler",
        &[("source_rod_t2", 1), ("plate_titanium", 1)],
        "source_rod_t3",
        1,
        12000,
    ),
    (
        "assembler",
        &[("circuit", 2), ("gear", 1), ("wire", 4)],
        "accelerator_t1",
        1,
        6000,
    ),
    (
        "assembler",
        &[("accelerator_t1", 1), ("plate_steel", 2)],
        "accelerator_t2",
        1,
        9000,
    ),
    (
        "assembler",
        &[("accelerator_t2", 1), ("plate_titanium", 2)],
        "accelerator_t3",
        1,
        12000,
    ),
    (
        "assembler",
        &[("circuit", 1), ("wire", 2), ("plate_steel", 1)],
        "regulator",
        1,
        4000,
    ),
    (
        "assembler",
        &[
            ("source_rod_depleted", 1),
            ("decay_pellet_spent", 1),
            ("fission_rod_fresh", 1),
        ],
        "source_rod_t1",
        1,
        4000,
    ),
    (
        "centrifuge_t2",
        &[("fission_rod_spent", 1), ("salt", 2)],
        "decay_pellet",
        1,
        8000,
    ),
];
