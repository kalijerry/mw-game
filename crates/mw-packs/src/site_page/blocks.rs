//! 有站点页的方块判定。联机客户端据此决定右键时向服务端查询。

/// 去掉朝向后缀：`base:spinner:east` 和 `base:spinner` 是同一台机器。
pub(crate) fn unfaced(name: &str) -> &str {
    match name.rsplit_once(':') {
        Some((base, "east" | "south" | "west" | "up" | "down")) => base,
        _ => name,
    }
}

/// 有站点页的方块名（各朝向都算）。联机客户端据此决定右键时向服务端查询。
pub fn has_site_page(block: &str) -> bool {
    match unfaced(block) {
        #[cfg(feature = "culture")]
        crate::LAB_TERMINAL_BLOCK => true,
        #[cfg(feature = "research")]
        crate::RESEARCH_BOARD_BLOCK => true,
        #[cfg(feature = "farm")]
        b if super::farm::is_block(b) => true,
        #[cfg(feature = "expedition")]
        b if super::expedition::is_block(b) => true,
        #[cfg(feature = "blocks")]
        b if super::puzzle::is_block(b) => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::RESEARCH_BLOCK | mw_mod_magic::garden::GARDEN_BLOCK => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::net_lab::BLOCK => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::BREW_BLOCK | mw_mod_magic::DISTILL_BLOCK | mw_mod_magic::FURNACE_BLOCK => {
            true
        }
        #[cfg(feature = "magic")]
        b if mw_mod_magic::TABLE_BLOCKS.contains(&b) => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::ALTAR_BLOCK | mw_mod_magic::CHARGER_BLOCK => true,
        #[cfg(feature = "magic")]
        b if b == mw_mod_magic::REACTOR_BLOCK || mw_mod_magic::CORE_BLOCKS.contains(&b) => true,
        #[cfg(feature = "magic")]
        mw_mod_magic::SEWING_BLOCK | mw_mod_magic::ENRICH_BLOCK | mw_mod_magic::DYE_BLOCK => true,
        #[cfg(feature = "magic")]
        b if super::generator::is_block(b)
            || super::beam::is_block(b)
            || super::lattice::is_block(b)
            || super::planter::is_block(b)
            || super::augment::is_block(b) =>
        {
            true
        }
        #[cfg(feature = "machine")]
        b if super::endgame::is_block(b)
            || super::works::is_block(b)
            || super::endgame::is_hot_line(b)
            || super::endgame::is_dense_works(b)
            || super::endgame::is_quantum(b) =>
        {
            true
        }
        #[cfg(all(feature = "machine", feature = "powerplant"))]
        b if super::radio::is_block(b) => true,
        #[cfg(feature = "plant")]
        b if super::plant::is_block(b)
            || super::dock::is_block(b)
            || super::bay::is_block(b)
            || super::contract::is_block(b)
            || super::park::is_block(b)
            || super::bay::tether::is_block(b) =>
        {
            true
        }
        #[cfg(feature = "plant")]
        b if super::rail::is_block(b) || super::haul::is_block(b) => true,
        #[cfg(feature = "plant")]
        b if super::launch::is_block(b) => true,
        #[cfg(feature = "powerplant")]
        b if super::station::is_block(b) => true,
        #[cfg(feature = "powerplant")]
        b if super::part::is_block(b) => true,
        #[cfg(feature = "magic")]
        name if super::magic_net::is_block(name) => true,
        #[cfg(feature = "husbandry")]
        mw_mod_husbandry::WOOD_BLOCK | mw_mod_husbandry::INDUSTRIAL_BLOCK => true,
        #[cfg(feature = "diet")]
        mw_mod_diet::STOVE_BLOCK => true,
        _ => {
            let _ = block;
            false
        }
    }
}

#[cfg(all(test, feature = "magic"))]
mod tests {
    #[test]
    fn life_altar_blocks_open_a_page() {
        assert!(super::has_site_page(mw_mod_magic::REACTOR_BLOCK));
        for core in mw_mod_magic::CORE_BLOCKS {
            assert!(super::has_site_page(core), "{core}");
        }
    }
}
