//! 玩法包带来的稀有矿：世界开着库网包时，生成器要带上它的两种矿，和旧单机生成的地形一致。

use anyhow::Result;
use mw_runtime::{SavedPacks, SAVED_PACKS_RECORD_KEY};
use mw_save::WorldMeta;
use mw_world::{BlockDef, BlockRegistry, Registry};
use mw_worldgen::palette_ore::ExtendedOres;
use mw_worldgen::Palette;

/// 远外域铀矿床可选读取的扩展矿石与露头方块；仅在存档自身已登记时挂载，不改变旧存档方块表。
const FAR_URANIUM_BLOCKS: [&str; 2] = ["base:ore_uranium", "base:outcrop_uranium"];

/// 按存档的启用清单给 `palette` 换上稀有矿（及存档已有的远外域铀矿），补登记进生成器的编号表 `original`。
pub(super) fn with_pack_ores(
    meta: &WorldMeta,
    original: &mut Registry,
    mut palette: Palette,
) -> Result<Palette> {
    if FAR_URANIUM_BLOCKS
        .iter()
        .any(|n| meta.names.names().iter().any(|m| m == n))
    {
        for name in FAR_URANIUM_BLOCKS {
            if meta.names.names().iter().any(|m| m == name) && original.lookup(name).is_none() {
                original
                    .register(BlockDef::solid(name, 1))
                    .map_err(anyhow::Error::msg)?;
            }
        }
        palette = palette.with_extended_ores(ExtendedOres::from_registry(original));
    }
    let active = meta
        .records
        .get(mw_pack_host::ACTIVE_KEY)
        .or_else(|| meta.records.get(SAVED_PACKS_RECORD_KEY));
    let Some(active) = active else {
        return Ok(palette);
    };
    let packs = SavedPacks::decode_text(active).map_err(anyhow::Error::msg)?;
    if !packs.iter().any(|(id, _)| id == "vault") {
        return Ok(palette);
    }
    for name in mw_packs::VAULT_ORE_BLOCKS {
        if original.lookup(name).is_none() {
            original
                .register(BlockDef::solid(name, 1))
                .map_err(anyhow::Error::msg)?;
        }
    }
    let ores = mw_packs::vault_ores(original).map_err(anyhow::Error::msg)?;
    Ok(palette.with_rare_ores(ores))
}

#[cfg(test)]
mod tests {
    use super::super::Loader;
    use crate::authority::{create_world_with, NewWorldSpec};
    use mw_coord::{coord, Coord};
    use mw_save::DirStore;
    use mw_world::{BlockDef, BlockRegistry, ChunkPos, LocalPos, Registry};
    use mw_worldgen::dimension::{DimensionDef, DimensionId};
    use mw_worldgen::versioning::GeneratorPin;
    use mw_worldgen::Palette;

    /// 出生点一带地下的两种稀有矿格数；没装库网时方块表里没有它们，记 0。
    fn ores(packs: Option<Vec<String>>) -> [usize; 2] {
        let dir = tempfile::tempdir().unwrap();
        let spec = NewWorldSpec {
            packs,
            ..NewWorldSpec::new(7)
        };
        create_world_with(dir.path(), &spec).unwrap();
        let loader = Loader::open(dir.path().to_path_buf()).unwrap();
        let ids = mw_packs::VAULT_ORE_BLOCKS.map(|n| loader.registry.lookup(n));
        let mut found = [0; 2];
        for (cx, cz) in (-4..4).flat_map(|x| (-4..4).map(move |z| (x, z))) {
            for cy in 0..3 {
                let chunk = loader.load(ChunkPos::new(cx, cy, cz)).unwrap();
                for i in 0..4096u16 {
                    let at = LocalPos {
                        x: (i % 16) as u8,
                        y: (i / 256) as u8,
                        z: (i / 16 % 16) as u8,
                    };
                    for (n, id) in ids.iter().enumerate() {
                        found[n] += usize::from(Some(chunk.get(at)) == *id);
                    }
                }
            }
        }
        found
    }

    #[test]
    fn rare_ores_follow_the_vault_pack() {
        let full = ores(None);
        assert!(full.iter().all(|&n| n > 0), "{full:?}");
        assert_eq!(ores(Some(Vec::new())), [0, 0]);
    }

    #[test]
    fn rare_ores_follow_explicit_factory_and_vault_packs() {
        let dir = tempfile::tempdir().unwrap();
        let spec = NewWorldSpec {
            packs: Some(vec!["vault".into()]),
            ..NewWorldSpec::new(7)
        };
        assert!(create_world_with(dir.path(), &spec).is_err());
        let with_factory = [
            "blocks",
            "endgame",
            "fluidfield",
            "logistics",
            "machine",
            "magic",
            "power",
            "structure",
            "vault",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let found = ores(Some(with_factory));
        assert!(found.iter().all(|&n| n > 0), "{found:?}");
    }

    #[test]
    fn far_loader_generates_uranium_only_when_registered_in_save() {
        let far = DimensionDef {
            id: DimensionId::parse(mw_voyage::FAR_DIMENSION).unwrap(),
            pin: GeneratorPin {
                preset: mw_voyage::FAR_PRESET.into(),
                ..GeneratorPin::default()
            },
            spawn: None,
        };
        let count_far = |with_uranium: bool| -> (usize, usize) {
            let dir = tempfile::tempdir().unwrap();
            let mut reg = Registry::new();
            Palette::register(&mut reg).unwrap();
            if with_uranium {
                reg.register(BlockDef::solid("base:ore_uranium", 1))
                    .unwrap();
                reg.register(BlockDef::solid("base:outcrop_uranium", 1))
                    .unwrap();
            }
            let meta = mw_save::WorldMeta {
                seed: 7,
                ..mw_save::WorldMeta::default()
            };
            DirStore::create_generational(dir.path(), &reg, meta).unwrap();
            let loader = Loader::open_dim(dir.path().to_path_buf(), Some(&far), true).unwrap();
            let u_id = loader.registry.lookup("base:ore_uranium");
            let w_id = loader.registry.lookup("base:ore_tungsten").unwrap();
            let (mut uranium, mut tungsten) = (0usize, 0usize);
            for cx in (-16..=16).step_by(2) {
                for cz in (-16..=16).step_by(2) {
                    for cy in 0..2 {
                        let pos = ChunkPos::new(coord(cx), cy as Coord, coord(cz));
                        let chunk = loader.load(pos).unwrap();
                        for i in 0..4096u16 {
                            let b = chunk.get(LocalPos {
                                x: (i % 16) as u8,
                                y: (i / 256) as u8,
                                z: (i / 16 % 16) as u8,
                            });
                            uranium += usize::from(Some(b) == u_id);
                            tungsten += usize::from(b == w_id);
                        }
                    }
                }
            }
            (uranium, tungsten)
        };
        let (u_on, w_on) = count_far(true);
        assert!(u_on > 0 && w_on > 0, "uranium={u_on} tungsten={w_on}");
        let (u_off, w_off) = count_far(false);
        assert_eq!(u_off, 0);
        assert!(w_off > 0, "tungsten={w_off}");
    }
}
