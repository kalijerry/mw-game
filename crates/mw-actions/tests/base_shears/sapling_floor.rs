//! 保苗规则：同一处反复种树，每棵树的叶子采完至少掉两株树苗。

use crate::kit::{Rig, LEAVES};
use mw_mod_terrain::TerrainRead;
use mw_world::Coord;
use mw_worldgen::land::Species;
use mw_worldgen::tree_growth::planted_cells_varied;

/// 把一棵树的叶子逐格空手拆掉，返回掉出的树苗数。每次只摆一片叶子，免得挡视线。
fn harvest(leaves: &[[Coord; 3]], floor: bool) -> u32 {
    let mut rig = Rig::new(true, leaves[0], LEAVES);
    rig.flat.sapling_floor = floor;
    assert_eq!(rig.flat.sapling_floor(), floor);
    for &leaf in leaves {
        rig.flat.blocks.clear();
        rig.flat.blocks.insert(leaf, LEAVES);
        rig.join(leaf, None, None, false);
        rig.run_break(leaf, 0).unwrap();
    }
    rig.ground_count("sapling_oak")
}

#[test]
fn twenty_trees_on_one_spot_never_run_out_of_saplings() {
    for salt in 0..20 {
        let (_, leaves) = planted_cells_varied(2026, salt * 90_000, -3, 65, -3, Species::Oak);
        let got = harvest(&leaves, true);
        assert!(got >= 2, "第 {salt} 棵只掉了 {got} 株");
    }
}

#[test]
fn every_spot_keeps_two_saplings_even_when_every_corner_is_pruned() {
    let kinds = [Species::Oak, Species::Birch, Species::Pine];
    let items = crate::kit::reg(true);
    for (x, z, species, salt) in (0..11).flat_map(|x| {
        kinds
            .into_iter()
            .flat_map(move |s| (0..8).map(move |salt| (x, 7, s, salt)))
    }) {
        let (logs, leaves) = planted_cells_varied(7, salt, x, 65, z, species);
        let top = logs[logs.len() - 1][1];
        let highest = leaves.iter().map(|l| l[1]).max().unwrap_or(top);
        // 树冠外角是随机修掉的，这里当它们全没了。
        let sure = leaves.iter().filter(|&&[lx, ly, lz]| {
            let (dx, dz) = (lx - x, lz - z);
            let r = leaves
                .iter()
                .filter(|l| l[1] == ly)
                .map(|l| (l[0] - x).abs().max((l[2] - z).abs()))
                .max()
                .unwrap_or(0);
            !logs.contains(&[lx, ly, lz]) && (r < 2 || ly == highest || dx * dx + dz * dz <= r * r)
        });
        let hits = sure
            .filter(|&&leaf| {
                mw_sandbox::mapping::floor_sapling(&items, "base:leaves", leaf).is_some()
            })
            .count();
        assert!(hits >= 2, "{species:?} x={x} salt={salt} 只有 {hits} 格");
    }
}

#[test]
fn without_the_rule_drops_stay_as_before() {
    let (_, leaves) = planted_cells_varied(2026, 0, -3, 65, -3, Species::Oak);
    let plain = harvest(&leaves, false);
    let items = crate::kit::reg(true);
    let usual = leaves
        .iter()
        .filter(|&&leaf| mw_sandbox::mapping::bonus_drop(&items, "base:leaves", leaf).is_some())
        .count();
    assert_eq!(plain as usize, usual);
    assert!(harvest(&leaves, true) >= plain);
}
