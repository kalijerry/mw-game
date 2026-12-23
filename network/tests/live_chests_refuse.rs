//! 当前版本的 `chests` 存档原样读取，启动不改盘；损坏、截断或旧版编码拒绝开服。

use anyhow::Result;
use mw_network::authority::{AuthorityConfig, AuthorityService};
use mw_save::DirStore;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save_raw, seeded, stored, CHEST};
use support::make_grants;

fn open(dir: &std::path::Path) -> Result<std::sync::Arc<AuthorityService>> {
    AuthorityService::open(AuthorityConfig::new(dir, make_grants()?))
}

fn disk(dir: &std::path::Path, blocks: &mw_world::Registry) -> Result<Vec<u8>> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    Ok(
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .expect("chests domain"),
    )
}

#[test]
fn a_clean_start_does_not_rewrite_the_chests() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save_raw(&dir, Some(&seeded().encode().unwrap()), &[])?;
    let before = disk(&dir, &blocks)?;
    open(&dir)?.save_at_boundary(&dir)?;
    assert_eq!(disk(&dir, &blocks)?, before);
    assert_eq!(held(&stored(&dir, &blocks)?, CHEST, "cobble"), Some(8));
    Ok(())
}

#[test]
fn corrupt_or_old_chests_refuse_to_start() -> Result<()> {
    let good = seeded().encode().unwrap();
    let with_version = |v: u8| [&[v], &good[1..]].concat();
    let cases = [
        ("截断", good[..good.len() - 3].to_vec()),
        ("尾部多余", [&good[..], &[0]].concat()),
        ("第一版", with_version(1)),
        ("第二版", with_version(2)),
        ("未知版本", with_version(9)),
        ("只有版本字节", good[..1].to_vec()),
    ];
    for (name, bytes) in cases {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        make_save_raw(&dir, Some(&bytes), &[])?;
        let err = open(&dir)
            .err()
            .unwrap_or_else(|| panic!("{name} 应拒绝开服"));
        assert!(err.to_string().contains("chests"), "{name}：{err}");
    }
    Ok(())
}
