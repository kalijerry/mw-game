//! 盘上真有损坏时世界照样打开：退回最近完好的内容，说明丢了什么，坏文件留底。
use mw_local_host::{HostConfig, Problem};
use std::path::{Path, PathBuf};

#[allow(dead_code)] // 台架里挖掘那些这里用不到。
mod yard;
use yard::{new_world, Yard};

fn play(dir: &Path, block: &str) {
    let mut yard = Yard::open(HostConfig::new(dir));
    yard.put(block);
    yard.see(block);
    assert_eq!(yard.close(), []);
}

/// 打开一次，应当告诉房主恢复过，之后照常能改；再开一次就没有提示了。
fn opens_with_a_note(dir: &Path, word: &str) {
    let mut yard = Yard::open(HostConfig::new(dir));
    let told = yard.host.take_problems();
    assert!(
        matches!(&told[..], [Problem::Recovered(note)] if note.contains(word)),
        "{told:?}"
    );
    yard.put("base:sand");
    yard.see("base:sand");
    assert_eq!(yard.close(), []);
    let mut again = Yard::open(HostConfig::new(dir));
    assert_eq!(again.host.take_problems(), []);
    again.see("base:sand");
    assert_eq!(again.close(), []);
}

fn manifests(dir: &Path) -> Vec<(u64, PathBuf)> {
    let mut found: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let path = e.unwrap().path();
            let name = path.file_name()?.to_str()?;
            let gen = name.strip_prefix("save.")?.strip_suffix(".manifest")?;
            Some((gen.parse().ok()?, path))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn an_unusable_journal_is_set_aside() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    play(&dir, "base:stone");
    std::fs::write(dir.join("journal/instance"), b"junk").unwrap();
    opens_with_a_note(&dir, "journal.broken-1");
    assert!(dir.join("journal.broken-1/instance").exists());
}

#[test]
fn a_broken_latest_save_falls_back_to_the_previous_one() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    play(&dir, "base:stone");
    play(&dir, "base:dirt");
    let (latest, path) = manifests(&dir).pop().unwrap();
    std::fs::write(&path, b"junk").unwrap();
    opens_with_a_note(&dir, "broken-save-");
    let aside = dir.join(format!("broken-save-{latest}"));
    assert!(aside.join(format!("save.{latest}.manifest")).exists());
}
