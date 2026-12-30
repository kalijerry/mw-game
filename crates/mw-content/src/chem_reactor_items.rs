//! 可更换的反应炉加热线圈及其生存合成材料。

use crate::whole_machines::{Entry, Topic};

const MACHINES: [Entry; 3] = [
    (
        "reaction_coil_t2",
        "反应炉线圈 T2",
        &[("shell_t2", 1), ("coil_copper", 2)],
    ),
    (
        "reaction_coil_t4",
        "反应炉线圈 T4",
        &[("shell_t4", 1), ("coil_aluminum", 2)],
    ),
    (
        "reaction_coil_t6",
        "反应炉线圈 T6",
        &[("shell_t6", 1), ("w_filament", 2)],
    ),
];

pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};

/// 两档裂解的配方编号与最低温度（摄氏度）。编号按现有化工表解析。
pub fn chem_reactor_temperatures() -> [(u32, u32); 2] {
    let table: crate::data::Tier1 =
        serde_json::from_str(crate::content_shell::SHELL_CHEM_JSON).expect("内置化工表有效");
    [("crack_light", 1500), ("crack_heavy", 2500)].map(|(key, degrees)| {
        let row = table
            .fluid_recipes
            .iter()
            .position(|r| r.key == key)
            .expect("内置化工表含两档裂解");
        (
            crate::content::SHELL_FLUID_RECIPE_BASE + row as u32,
            degrees,
        )
    })
}
