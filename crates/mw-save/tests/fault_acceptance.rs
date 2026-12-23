//! 存档异常场景自动化验收测试（#1781 场景 1、3）。
//!
//! 补齐既有测试之外的关键断言：
//! 1. 自动保存崩溃后活跃清单引用文件无半写/截断、无校验误差、清理后无 `.tmp` 残留；
//! 3. 停用玩法包（整域、分页键、额外维度域）经多代写入与回收后原样保留且不串写。

mod background_common;
use background_common::{chunk, pos, to_saved};
use mw_save::background::Saver;
use mw_save::generation::{FaultIo, FileRef, GenStore, SaveIo, Tear};
use std::sync::Arc;

type Digest = Vec<(String, Vec<u8>)>;

fn digest(s: &GenStore<FaultIo>) -> Digest {
    let mut out = vec![("meta".into(), s.read_meta().unwrap().unwrap())];
    let m = s.manifest().unwrap();
    for d in m.domains.keys() {
        out.push((format!("d:{d}"), s.read_domain(d).unwrap().unwrap()));
    }
    for r in m.regions.keys() {
        out.push((format!("r:{r:?}"), s.read_region(*r).unwrap().unwrap()));
    }
    for (dim, d) in m.dim_domains.keys() {
        out.push((
            format!("dd:{dim}:{d}"),
            s.read_domain_in(dim, d).unwrap().unwrap(),
        ));
    }
    for (dim, r) in m.dim_regions.keys() {
        out.push((
            format!("dr:{dim}:{r:?}"),
            s.read_region_in(dim, *r).unwrap().unwrap(),
        ));
    }
    out
}

/// 核对当前活跃清单引用的每一个文件（元数据、域、区域、增量补丁、额外维度）长度和校验和全部吻合。
fn assert_no_torn_active_files(s: &GenStore<FaultIo>, io: &FaultIo, ctx: &str) {
    let m = s.manifest().expect("active manifest");
    let check = |f: &FileRef| {
        let bytes = io.read(&f.name).expect(ctx);
        assert!(
            f.matches(&bytes),
            "{ctx}: active file {} length/checksum mismatch",
            f.name
        );
    };
    check(&m.meta);
    for f in m.domains.values().chain(m.dim_domains.values()) {
        check(f);
    }
    for f in m
        .regions
        .values()
        .chain(m.dim_regions.values())
        .chain(m.region_deltas.values().flatten())
        .chain(m.dim_region_deltas.values().flatten())
    {
        check(f);
    }
}

#[test]
fn autosave_crash_yields_complete_gen_with_no_torn_active_files() {
    let mut s = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 42\nv 1\n".to_vec());
    tx.put_domain("chests", vec![1; 32]);
    tx.put_domain("machines", vec![3; 24]);
    tx.commit(100).unwrap();
    let base = s.into_io();
    let old = digest(&GenStore::open(base.clone()).unwrap());

    let run_gen2 = |io: FaultIo| {
        let mut sv = Saver::new(GenStore::open(io).unwrap());
        sv.stage_meta(Arc::from(b"seed 42\nv 2\n".to_vec()));
        sv.stage_domain("chests", Arc::from(vec![2u8; 32]));
        sv.stage_remove_domain("machines");
        sv.stage_chunk(pos(1), chunk(1));
        sv.stage_chunk(pos(40), chunk(2));
        let _ = sv.barrier(&to_saved(), 200);
        sv.finish().into_io()
    };

    let done = run_gen2(base.clone());
    assert!(!done.crashed());
    let new = digest(&GenStore::open(done.clone()).unwrap());
    let total = done.ops() - base.ops();
    assert!(total > 6);

    for k in 0..total {
        for tear in [Tear::Empty, Tear::Half] {
            let mut io = base.clone();
            io.crash_at(base.ops() + k);
            let crashed = run_gen2(io);
            assert!(crashed.crashed(), "k={k}");
            let restarted = crashed.restart(tear);
            let mut opened = GenStore::open(restarted.clone()).unwrap();
            assert!(
                opened.problems().is_empty(),
                "k={k} {tear:?}: {:?}",
                opened.problems()
            );
            let got = digest(&opened);
            assert!(got == old || got == new, "k={k} {tear:?}: mixed generation");
            assert_no_torn_active_files(&opened, &restarted, &format!("k={k} {tear:?}"));
            opened.cleanup_orphans().unwrap();
            let after_gc = opened.into_io().list().unwrap();
            assert!(
                !after_gc.iter().any(|n| n.ends_with(".tmp")),
                "k={k} {tear:?}: leftover .tmp: {after_gc:?}"
            );
        }
    }
}

#[test]
fn disabled_pack_domains_survive_gc_without_cross_contamination() {
    let mut s = GenStore::open(FaultIo::new()).unwrap();
    let pack_a_whole = vec![0xA1; 32];
    let pack_a_page = vec![0xA2; 48];
    let pack_a_dim = vec![0xA3; 20];
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 9\n".to_vec());
    tx.put_domain("pack_a", pack_a_whole.clone());
    tx.put_domain("pg--pack_a--0000000000000000", pack_a_page.clone());
    tx.put_domain_in("base-nether", "pack_a", pack_a_dim.clone());
    tx.put_domain("pack_b", vec![0xB0; 16]);
    tx.put_domain_in("base-nether", "pack_b", vec![0xB1; 16]);
    tx.commit(10).unwrap();

    // 停用 pack_a 期间，pack_b 连续提交 3 代触发旧清单回收。
    for gen in 2u8..=4 {
        let mut tx = s.begin_commit();
        tx.put_domain("pack_b", vec![gen; 16]);
        tx.put_domain_in("base-nether", "pack_b", vec![gen + 10; 16]);
        tx.commit(u64::from(gen) * 10).unwrap();
    }

    let io = s.into_io();
    let names = io.list().unwrap();
    assert!(!names.iter().any(|n| n == "save.1.manifest"));
    assert!(!names.iter().any(|n| n == "save.2.manifest"));

    // 重新启用 pack_a：整域、分页键、额外维度域全部原样保留且未与 pack_b 混杂。
    let back = GenStore::open(io).unwrap();
    assert_eq!(back.generation(), 4);
    assert!(back.problems().is_empty());
    assert_eq!(back.read_domain("pack_a").unwrap().unwrap(), pack_a_whole);
    assert_eq!(
        back.read_domain("pg--pack_a--0000000000000000")
            .unwrap()
            .unwrap(),
        pack_a_page
    );
    assert_eq!(
        back.read_domain_in("base-nether", "pack_a")
            .unwrap()
            .unwrap(),
        pack_a_dim
    );
    assert_eq!(back.read_domain("pack_b").unwrap().unwrap(), vec![4; 16]);
    assert_eq!(
        back.read_domain_in("base-nether", "pack_b")
            .unwrap()
            .unwrap(),
        vec![14; 16]
    );
}
