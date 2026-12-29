use super::*;

fn root() -> Vec<u8> {
    Writer::new().u8(VERSION).u64(77).finish()
}

fn decode(root: &[u8], pages: &[&[u8]]) -> Result<Index, String> {
    Index::decode(root, pages.iter().copied())
}

#[test]
fn rejects_future_version_invalid_kind_repeated_cells_and_truncation() {
    let p = BlockPos::new(-16, 65, 0);
    let panel = Writer::new().pos(p).u8(PANEL).u64(1 << 63).finish();
    let index = decode(&root(), &[&panel]).unwrap();
    assert_eq!(index.at, 77);
    assert_eq!(index.shades, [(p, 1 << 63)]);
    for n in 1..panel.len() {
        assert!(decode(&root(), &[&panel[..n]]).is_err());
    }
    for n in 0..root().len() {
        assert!(decode(&root()[..n], &[]).is_err());
    }
    assert!(decode(&[root(), vec![1]].concat(), &[]).is_err());
    let future = Writer::new().u8(VERSION + 1).u64(77).finish();
    assert!(decode(&future, &[]).is_err());
    let unknown = Writer::new().pos(p).u8(4).finish();
    assert!(decode(&root(), &[&unknown]).is_err());
    let device = Writer::new().pos(p).u8(DEVICE).finish();
    assert!(decode(&root(), &[&device, &panel]).is_err());
}

#[test]
fn keeps_attachment_order_and_sorts_wires() {
    let at = |x| BlockPos::new(x, 65, 0);
    let one = |x, kind| Writer::new().pos(at(x)).u8(kind).finish();
    let (late, early) = (one(9, DEVICE), one(3, DEVICE));
    let (far, near) = (one(40, WIRE), one(-40, WIRE));
    let index = decode(&root(), &[&late, &early, &far, &near]).unwrap();
    assert_eq!(index.positions, [at(9), at(3), at(-40), at(40)]);
    assert!(decode(&root(), &[&far, &late]).is_err());
}

#[test]
fn page_keys_of_the_three_kinds_never_meet() {
    // 空间页键最高只用到第 62 位，和电缆标记不重叠。
    assert_eq!(page_of(BlockPos::new(-1, -1, -1)) & WIRE_PAGES, 0);
    assert_eq!((u64::from(u32::MAX) / RUN) & (POWER_PAGES | WIRE_PAGES), 0);
}

#[test]
fn cached_resident_revs_skip_reencode_and_recover_after_rollback() {
    use mw_machine::Plant;
    use mw_power::{FlowAllocator, Grid, GridSpec};
    use mw_save::SaveError;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Mem {
        map: BTreeMap<String, Vec<u8>>,
        writes: usize,
    }
    impl StateStore for Mem {
        fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
            Ok(self.map.get(domain).cloned())
        }
        fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
            self.writes += 1;
            self.map.insert(domain.to_string(), bytes.to_vec());
            Ok(())
        }
        fn immutable_generations(&self) -> bool {
            true
        }
    }

    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let mut mem = Mem::default();
    let mut state = SiteLedger::default();
    save(&factory, &mut mem, &mut state).unwrap();
    let first_writes = mem.writes;
    assert_eq!(first_writes, 1);

    // 布局未变、仅推进时钟：不重写任何页，仅更新根目录字节。
    factory.plant.advance_to(100).unwrap();
    save(&factory, &mut mem, &mut state).unwrap();
    assert_eq!(mem.writes, first_writes + 1);

    // 模拟回退/丢失目录：惰性回填仍能成功重写。
    mem.map.clear();
    save(&factory, &mut mem, &mut state).unwrap();
    let dir = mem.map[DOMAIN].clone();
    let parsed = read_paged_with(&mut |n| Ok(mem.map.get(n).cloned()), DOMAIN, &dir).unwrap();
    let idx = Index::decode(&parsed.root, parsed.pages.iter().map(|p| p.2.as_slice())).unwrap();
    assert_eq!(idx.at, 100);
}
