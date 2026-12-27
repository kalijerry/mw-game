use super::*;
use mw_save::WorldMeta;
use mw_worldgen::digest;
use mw_worldgen::versioning::RECORD_GENERATOR_PRESET;

fn make_save(preset: &str, seed: i64) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut reg = Registry::new();
    Palette::register(&mut reg).unwrap();
    for name in mw_sites::EXTRA_BLOCKS
        .iter()
        .copied()
        .chain(mw_hamlet::BLOCKS.into_iter().skip(1))
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let mut meta = WorldMeta {
        seed,
        spawn: Some([0, 70, 0]),
        ..WorldMeta::default()
    };
    meta.records
        .insert(RECORD_GENERATOR_PRESET.into(), preset.into());
    DirStore::create(dir.path().to_path_buf(), &reg, meta).unwrap();
    dir
}

#[test]
fn frontier_and_standard_stages_and_parity() {
    let std_dir = make_save(DEFAULT_PRESET, 2026);
    let std_loader = Loader::open(std_dir.path().to_path_buf()).unwrap();
    let std_names = std_loader.generator.as_ref().unwrap().stage_names();
    assert!(!std_names.contains(&"sites"));
    assert!(std_names.contains(&"hamlets"));

    let fr_dir = make_save(mw_sites::FRONTIER_PRESET, 2026);
    let fr_loader = Loader::open(fr_dir.path().to_path_buf()).unwrap();
    let fr_names = fr_loader.generator.as_ref().unwrap().stage_names();
    let spec = fr_names.iter().position(|&n| n == "specialty").unwrap();
    let sites = fr_names.iter().position(|&n| n == "sites").unwrap();
    let sup = fr_names.iter().position(|&n| n == "support").unwrap();
    assert_eq!(sites, spec + 1);
    assert_eq!(fr_names[sites + 1], "realm");
    assert_eq!(sup, sites + 2);
    assert!(!fr_names.contains(&"hamlets"));

    // 双端共享的实测站点区块（seed=2026）；锁定 standard 与 frontier 摘要以验证与单机逐位一致。
    let probe = ChunkPos::new(-62, 4, 42);
    let d_std = digest(&std_loader.load(probe).unwrap());
    let d_fr = digest(&fr_loader.load(probe).unwrap());
    assert_eq!(d_std, 0x6531_38a4_410f_85e0);
    assert_eq!(d_fr, 0xe914_7f0f_3d35_013f);
    assert_ne!(d_std, d_fr);
}

#[test]
fn a_store_left_behind_by_two_saves_is_reopened() {
    use mw_save::ChunkStore;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    crate::authority::create_world(&dir, 7).unwrap();
    let loader = Loader::open(dir.clone()).unwrap();
    let pos = ChunkPos::new(40, 0, 40);
    let mut writer = mw_save::DirStore::open(&dir, loader.registry.as_ref()).unwrap();
    let mut save = |block: u32| {
        writer.put(pos, &Chunk::filled(BlockId(block)));
        writer.flush().unwrap();
    };
    save(1);
    let mut held = loader.open_store().unwrap();
    // 两次提交之后，held 那一代的区域文件已经删掉了。
    save(2);
    save(1);
    save(2);
    let chunk = loader.load_in(&mut held, pos).unwrap();
    assert!(chunk.iter().eq(Chunk::filled(BlockId(2)).iter()));
}
