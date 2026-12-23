//! 玩法包带来的稀有矿：世界开着库网包时，生成器要带上它的两种矿，和旧单机生成的地形一致。

use anyhow::Result;
use mw_runtime::{SavedPacks, SAVED_PACKS_RECORD_KEY};
use mw_save::WorldMeta;
use mw_world::{BlockDef, BlockRegistry, Registry};
use mw_worldgen::Palette;

/// 按存档的启用清单给 `palette` 换上稀有矿，矿的方块补登记进生成器的编号表 `original`。
pub(super) fn with_pack_ores(
    meta: &WorldMeta,
    original: &mut Registry,
    palette: Palette,
) -> Result<Palette> {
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
    use mw_world::{BlockRegistry, ChunkPos, LocalPos};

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
}
