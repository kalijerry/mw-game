//! 纯底座 16 色染料混色/漂白、染色建筑变体与铜建材氧化存档规则的确定性测试。

use mw_sandbox::building_material_rules::{
    advance_copper_block, bleach_to_white, mix_dyes, pack_glazed_state, parse_copper_block,
    parse_dyed_block, redye_block, scrape_copper_block, unpack_glazed_state, wax_copper_block,
    CopperFamily, CopperState, DyedBlockFamily,
};
use mw_sandbox::building_palette::{DyeColor, GlazedFacing, OxidationStage};

#[test]
fn dye_mixing_is_order_independent_and_covers_core_pairs() {
    for a in DyeColor::ALL {
        for b in DyeColor::ALL {
            assert_eq!(mix_dyes(a, b), mix_dyes(b, a));
        }
    }
    assert_eq!(
        mix_dyes(DyeColor::Red, DyeColor::Yellow),
        Some(DyeColor::Orange)
    );
    assert_eq!(
        mix_dyes(DyeColor::Red, DyeColor::White),
        Some(DyeColor::Pink)
    );
    assert_eq!(
        mix_dyes(DyeColor::Blue, DyeColor::Green),
        Some(DyeColor::Cyan)
    );
    assert_eq!(
        mix_dyes(DyeColor::Blue, DyeColor::White),
        Some(DyeColor::LightBlue)
    );
    assert_eq!(
        mix_dyes(DyeColor::Yellow, DyeColor::Green),
        Some(DyeColor::Lime)
    );
    assert_eq!(
        mix_dyes(DyeColor::Black, DyeColor::White),
        Some(DyeColor::Gray)
    );
    assert_eq!(
        mix_dyes(DyeColor::Gray, DyeColor::White),
        Some(DyeColor::LightGray)
    );
    assert_eq!(
        mix_dyes(DyeColor::Red, DyeColor::Green),
        Some(DyeColor::Brown)
    );
    assert_eq!(
        mix_dyes(DyeColor::Violet, DyeColor::Pink),
        Some(DyeColor::Magenta)
    );
    assert_eq!(mix_dyes(DyeColor::White, DyeColor::White), None);
}

#[test]
fn dyed_block_families_parse_redye_and_bleach_roundtrip() {
    for family in DyedBlockFamily::ALL {
        for color in DyeColor::ALL {
            let name = family.block_name(color);
            assert_eq!(parse_dyed_block(&name), Some((family, color)));
            if color == DyeColor::White {
                assert_eq!(bleach_to_white(&name), None);
            } else {
                assert_eq!(
                    bleach_to_white(&name),
                    Some(family.block_name(DyeColor::White))
                );
            }
            assert_eq!(redye_block(&name, color), None);
            let target = if color == DyeColor::Red {
                DyeColor::Blue
            } else {
                DyeColor::Red
            };
            assert_eq!(redye_block(&name, target), Some(family.block_name(target)));
        }
    }
    assert_eq!(parse_dyed_block("base:stone"), None);
    assert_eq!(parse_dyed_block("base:wool_unknown"), None);
    assert_eq!(redye_block("base:stone", DyeColor::Red), None);
}

#[test]
fn copper_state_compact_byte_roundtrips_and_rejects_invalid_values() {
    for stage in OxidationStage::ALL {
        for waxed in [false, true] {
            let state = CopperState { stage, waxed };
            let encoded = state.to_u8();
            assert!(encoded <= 0b111);
            assert_eq!(CopperState::from_u8(encoded), Some(state));
        }
    }
    for invalid in 8u8..=u8::MAX {
        assert_eq!(CopperState::from_u8(invalid), None);
    }
}

#[test]
fn copper_block_parse_advance_wax_and_scrape_across_all_families() {
    for family in CopperFamily::ALL {
        for stage in OxidationStage::ALL {
            for waxed in [false, true] {
                let state = CopperState { stage, waxed };
                let name = state.block_name(family);
                assert_eq!(parse_copper_block(&name), Some((family, state)));
            }
        }
        let clean = format!("base:{}", family.base_key());
        assert_eq!(advance_copper_block(&clean, 50, 50), None);
        let exposed = advance_copper_block(&clean, 49, 50).unwrap();
        let weathered = advance_copper_block(&exposed, 0, 1).unwrap();
        let oxidized = advance_copper_block(&weathered, 0, 1).unwrap();
        assert_eq!(advance_copper_block(&oxidized, 0, 1), None);

        let waxed = wax_copper_block(&oxidized).unwrap();
        assert_eq!(wax_copper_block(&waxed), None);
        assert_eq!(advance_copper_block(&waxed, 0, 100), None);

        assert_eq!(scrape_copper_block(&waxed), Some(oxidized));
        assert_eq!(scrape_copper_block(&weathered), Some(exposed));
        assert_eq!(scrape_copper_block(&clean), None);
    }
    assert_eq!(parse_copper_block("base:iron_block"), None);
}

#[test]
fn glazed_terracotta_state_packs_and_rejects_high_bits() {
    for color in DyeColor::ALL {
        for facing in [
            GlazedFacing::North,
            GlazedFacing::East,
            GlazedFacing::South,
            GlazedFacing::West,
        ] {
            let packed = pack_glazed_state(color, facing);
            assert_eq!(packed & 0b1100_0000, 0);
            assert_eq!(unpack_glazed_state(packed), Some((color, facing)));
        }
    }
    assert_eq!(unpack_glazed_state(0b0100_0000), None);
    assert_eq!(unpack_glazed_state(0b1000_0000), None);
    assert_eq!(unpack_glazed_state(0b1100_0000), None);
}
