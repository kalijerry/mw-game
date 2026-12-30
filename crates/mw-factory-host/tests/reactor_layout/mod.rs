//! 三节化工反应炉的结构方块，控制器朝北、炉膛向东；供电线路由各测试自己接。

/// 三节炉膛时物品出口相对控制器的位置。
pub const ITEM_OUT: [i32; 3] = [4, 0, 0];
/// 耗材口相对控制器的位置。
pub const SUPPLY: [i32; 3] = [-1, 0, 1];

/// 除控制器以外的全部结构方块：相对控制器的位置与方块短名。
pub fn shell(tier: u8) -> Vec<([i32; 3], String)> {
    let tiered = |key: &str| format!("{key}_t{tier}");
    let mut out = vec![
        ([0, 1, 0], "reaction_coil_t2".to_owned()),
        ([0, -1, 0], "catalyst_bed".to_owned()),
        (SUPPLY, "port_supply".to_owned()),
        ([0, 0, 1], tiered("port_energy")),
        ([0, 0, -1], "port_item_in".to_owned()),
        ([1, 0, -1], tiered("port_fluid_in")),
        ([2, 0, -1], tiered("port_fluid_in")),
        ([1, 0, 1], tiered("port_fluid_out")),
        ([2, 0, 1], tiered("port_fluid_out")),
        (ITEM_OUT, "port_item_out".to_owned()),
    ];
    for x in 1..=3 {
        out.push(([x, 0, 0], tiered("shell")));
        out.push(([x, -1, 0], tiered("shell")));
    }
    out
}
