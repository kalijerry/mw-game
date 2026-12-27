//! 催化熔炉的炼法表。只讲配料和用液，与结构外形无关，换大外形时原样沿用。

/// 一种炼法。
pub struct CatalystSmelt {
    /// 一批的配料。
    pub inputs: &'static [(&'static str, u32)],
    /// 一批的产物与数量。
    pub output: (&'static str, u32),
    /// 催化液与残液的流体键。
    pub fluids: [&'static str; 2],
    /// 至少要几档线圈。
    pub coil: u8,
}

/// 全部炼法。料口里同时够几种时取靠前的。
pub const CATALYST_SMELTS: [CatalystSmelt; 5] = [
    // 原初合金：星熔合金锭加六个族各一枚致密核。
    CatalystSmelt {
        inputs: &[
            ("stellar_alloy_ingot", 4),
            ("dense_core_iron", 1),
            ("dense_core_gold", 1),
            ("dense_core_quartz", 1),
            ("dense_core_sulfur", 1),
            ("dense_core_resin", 1),
            ("dense_core_coal", 1),
        ],
        output: ("primal_alloy_ingot", 1),
        fluids: ["catalyst_fluid_t7", "catalyst_residue_t7"],
        coil: 7,
    },
    CatalystSmelt {
        inputs: &[
            ("ingot_tungsten", 4),
            ("ingot_titanium", 4),
            ("ingot_nickel", 2),
        ],
        output: ("catalyst_alloy_ingot", 8),
        fluids: ["catalyst_fluid_t6", "catalyst_residue_t6"],
        coil: 6,
    },
    // 星熔合金增强炼法：催化合金配三枚致密金属核与铂锭在 7 档线圈下重铸。
    CatalystSmelt {
        inputs: &[
            ("catalyst_alloy_ingot", 4),
            ("dense_core_iron", 1),
            ("dense_core_copper", 1),
            ("dense_core_nickel", 1),
            ("ingot_platinum", 2),
        ],
        output: ("stellar_alloy_ingot", 2),
        fluids: ["catalyst_fluid_t7", "catalyst_residue_t7"],
        coil: 7,
    },
    // 催化合金致密扩容炼法：致密镍核配铬/钢/铂锭在 6 档线圈下补炼催化合金锭。
    CatalystSmelt {
        inputs: &[
            ("dense_core_nickel", 1),
            ("ingot_chromium", 4),
            ("ingot_steel", 4),
            ("ingot_platinum", 1),
        ],
        output: ("catalyst_alloy_ingot", 12),
        fluids: ["catalyst_fluid_t6", "catalyst_residue_t6"],
        coil: 6,
    },
    // 硫负荷高的粉料路线节省星熔料，残液中毒后要先走排放阀。
    CatalystSmelt {
        inputs: &[
            ("stellar_alloy_dust", 3),
            ("dense_core_sulfur", 2),
            ("dense_core_nickel", 1),
            ("catalyst_precursor_t5", 1),
        ],
        output: ("primal_alloy_ingot", 1),
        fluids: ["catalyst_fluid_t7", "poisoned_catalyst_t7"],
        coil: 7,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalyst_smelts_keep_base_entries_and_match_coil_fluids() {
        assert_eq!(CATALYST_SMELTS[0].output, ("primal_alloy_ingot", 1));
        assert_eq!(CATALYST_SMELTS[1].output, ("catalyst_alloy_ingot", 8));
        assert!(CATALYST_SMELTS.len() >= 4);
        for smelt in &CATALYST_SMELTS {
            assert!(!smelt.inputs.is_empty());
            assert!(smelt.output.1 > 0);
            let expected_tier = format!("_t{}", smelt.coil);
            assert!(smelt.fluids[0].ends_with(&expected_tier));
            assert!(smelt.fluids[1].ends_with(&expected_tier));
        }
    }
}
