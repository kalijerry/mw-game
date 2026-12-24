//! 从 `smelter_blueprint` 拆出：`every_controller_tier_and_facing_forms_and_a_missing_cell_breaks`、`any_shell_tier_and_any_energy_port_tier_are_accepted`、`the_flue_is_optional_and_may_be_left_out`。

use super::*;

#[test]
fn every_controller_tier_and_facing_forms_and_a_missing_cell_breaks() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    for ctl in controllers_of(SMELTER_BLUEPRINT_ITEM) {
        for facing in Facing::ALL {
            let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
            build(&reg, &mut w, &bp, at, facing, 4, &ctl);
            assert!(
                matches!(check(&bp, at, &w), Check::Formed(_)),
                "{ctl} {facing:?}"
            );
            // 拿掉能量口：能量口是必需的。
            let port = preview(&bp, at, facing, 4)
                .into_iter()
                .find(|c| {
                    c.allowed
                        .contains(&reg.lookup("base:port_energy_t1").unwrap())
                })
                .unwrap()
                .pos;
            w.set_block(port, AIR);
            assert!(matches!(check(&bp, at, &w), Check::Broken(_)));
        }
    }
}

#[test]
fn any_shell_tier_and_any_energy_port_tier_are_accepted() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(
        &reg,
        &mut w,
        &bp,
        at,
        Facing::North,
        3,
        "base:smelter_controller_t1",
    );
    w.set_block(
        BlockPos::new(at.x, at.y + 1, at.z),
        reg.lookup("base:shell_t7").unwrap(),
    );
    w.set_block(
        BlockPos::new(at.x, at.y, at.z + 1),
        reg.lookup("base:port_energy_t7").unwrap(),
    );
    assert!(matches!(check(&bp, at, &w), Check::Formed(_)));
}

#[test]
fn the_flue_is_optional_and_may_be_left_out() {
    let reg = registry();
    let bp = Blueprint::from_json(&smelter_blueprint_json(), &reg).unwrap();
    let (mut w, at) = (world(), BlockPos::new(2, 10, 2));
    build(
        &reg,
        &mut w,
        &bp,
        at,
        Facing::North,
        3,
        "base:smelter_controller_t2",
    );
    // 烟囱在排放口（-1,1,0）之上两格；朝北时 -x 是控制器西侧，直接按偏移取格。
    let Check::Formed(full) = check(&bp, at, &w) else {
        panic!("搭满应成形");
    };
    let flue: Vec<_> = full
        .cells
        .iter()
        .filter(|c| c.y >= at.y + 2)
        .copied()
        .collect();
    assert_eq!(flue.len(), 2, "烟囱两格");
    for c in flue {
        w.set_block(c, AIR);
    }
    let Check::Formed(bare) = check(&bp, at, &w) else {
        panic!("没有烟囱也应成形");
    };
    // 可空格不论放没放都记在成形格里，所以格数不变。
    assert_eq!(bare.cells.len(), full.cells.len());
}
