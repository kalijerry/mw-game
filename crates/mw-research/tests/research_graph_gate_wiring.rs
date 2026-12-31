//! 研究模块 `graph`、`gate`、`alloc`、`progress`、`layers`、`codec` 接线集成测试。

use mw_research::{
    judge, BenchInput, DecodeError, Device, DoneSet, Face, GraphError, Lab, Need, Pause,
    QueueError, ResearchGraph, Verdict,
};

const DIAMOND_TEXT: &str = "\
research.root | 基础加工 | 10 | iron_sample | - | recipe.base_plate,place.base_bench | 2
research.branch_b | 分支乙 | 15 | - | research.root | recipe.branch_b | 3
research.branch_a | 分支甲 | 12 | gear_sample | research.root | recipe.branch_a | 3
research.apex | 总装集成 | 20 | core_sample | research.branch_b,research.branch_a | recipe.apex,place.apex_rig | 4
research.solo | 独立记录 | 8 | - | - | recipe.solo | 1
";

const DIAMOND_REVERSED: &str = "\
research.solo | 独立记录 | 8 | - | - | recipe.solo | 1
research.apex | 总装集成 | 20 | core_sample | research.branch_a,research.branch_b | recipe.apex,place.apex_rig | 4
research.branch_a | 分支甲 | 12 | gear_sample | research.root | recipe.branch_a | 3
research.branch_b | 分支乙 | 15 | - | research.root | recipe.branch_b | 3
research.root | 基础加工 | 10 | iron_sample | - | recipe.base_plate,place.base_bench | 2
";

fn bench(id: u32, sample_present: bool) -> BenchInput {
    BenchInput {
        bench: id,
        sample_present,
    }
}

fn face(supply_tier: Option<u8>, power_ok: bool) -> Face {
    Face {
        supply_tier,
        power_ok,
    }
}

fn push_str(buf: &mut Vec<u8>, s: &str) {
    buf.extend((s.len() as u64).to_le_bytes());
    buf.extend(s.as_bytes());
}

fn encode_done_raw(ids: &[&str]) -> Vec<u8> {
    let mut buf = vec![1, b'D'];
    buf.extend((ids.len() as u64).to_le_bytes());
    for id in ids {
        push_str(&mut buf, id);
    }
    buf
}

fn encode_lab_raw(scope: u32, done: &[&str], jobs: &[(u32, &str, u64, u8)]) -> Vec<u8> {
    let mut buf = vec![1, b'L'];
    buf.extend(scope.to_le_bytes());
    buf.extend((done.len() as u64).to_le_bytes());
    for id in done {
        push_str(&mut buf, id);
    }
    buf.extend((jobs.len() as u64).to_le_bytes());
    for &(bench_id, research, progress_milli, sample_flag) in jobs {
        buf.extend(bench_id.to_le_bytes());
        push_str(&mut buf, research);
        buf.extend(progress_milli.to_le_bytes());
        buf.push(sample_flag);
    }
    buf
}

#[test]
fn layer_order_gates_unlock_chain_and_device_verdict() {
    let graph = ResearchGraph::parse(DIAMOND_TEXT).unwrap();
    let expected_layers = vec![
        vec!["research.root", "research.solo"],
        vec!["research.branch_a", "research.branch_b"],
        vec!["research.apex"],
    ];
    assert_eq!(graph.layers(), expected_layers);
    assert_eq!(graph.isolated(), vec!["research.solo"]);

    let empty = DoneSet::default();
    let full_path = [
        "research.root",
        "research.branch_a",
        "research.branch_b",
        "research.apex",
    ];
    assert_eq!(graph.path_to("research.apex", &empty), full_path);
    assert_eq!(graph.locked_places(&empty), vec!["apex_rig", "base_bench"]);
    assert!(!graph.recipe_unlocked("recipe.base_plate", &empty));

    let root = graph.get("research.root").unwrap();
    let apex = graph.get("research.apex").unwrap();
    let need = Need {
        process: Some("press".into()),
        device_tier: root.min_tier,
        supply_tier: root.min_tier,
    };
    let weak = Device {
        processes: vec!["press".into()],
        tier: root.min_tier - 1,
        accepts_up_to: apex.min_tier,
    };
    let good = Device {
        processes: vec!["press".into()],
        tier: apex.min_tier,
        accepts_up_to: root.min_tier,
    };
    let ok = face(Some(root.min_tier), true);
    assert_eq!(judge(&need, &weak, &ok), Verdict::DeviceMissing);
    assert_eq!(
        judge(&need, &good, &face(None, true)),
        Verdict::SupplyTierLow
    );
    assert_eq!(
        judge(&need, &good, &face(Some(root.min_tier + 1), true)),
        Verdict::Overvoltage
    );
    assert_eq!(
        judge(&need, &good, &face(Some(root.min_tier), false)),
        Verdict::PowerShort
    );
    assert_eq!(judge(&need, &good, &ok), Verdict::Ok);

    let mut lab = Lab::new(graph.clone());
    assert_eq!(
        lab.enqueue(1, "research.branch_a"),
        Err(QueueError::NotAvailable)
    );
    lab.enqueue(1, "research.root").unwrap();
    let timed = lab.advance_timed(4, 2_500, &[bench(1, true)]);
    assert_eq!(timed.step.finished, vec!["research.root"]);
    assert_eq!(timed.offsets_ms, vec![4]);
    assert_eq!(timed.discarded_milli, 0);
    assert!(graph.recipe_unlocked("recipe.base_plate", lab.done()));
    assert_eq!(graph.locked_places(lab.done()), vec!["apex_rig"]);
    assert_eq!(graph.path_to("research.apex", lab.done()), full_path[1..]);
}

#[test]
fn alloc_surplus_carry_and_conservation_across_multi_layer_queue() {
    let graph = ResearchGraph::parse(DIAMOND_TEXT).unwrap();
    let root_done: DoneSet = ["research.root".to_owned()].into_iter().collect();
    let mut lab = Lab::with_done(graph.clone(), root_done);
    assert_eq!(
        lab.enqueue(1, "research.root"),
        Err(QueueError::AlreadyDone)
    );
    lab.enqueue(1, "research.branch_a").unwrap();
    lab.enqueue(2, "research.branch_b").unwrap();
    lab.enqueue(3, "research.solo").unwrap();

    // 1 号台缺少样品被跳过，2 号台完成后剩余算力在同毫秒结转给 3 号台。
    let s1 = lab.advance_timed(10, 1_700, &[bench(1, false)]);
    assert_eq!(s1.step.finished, vec!["research.branch_b"]);
    assert_eq!(s1.step.pauses, vec![(1, Pause::NoSample)]);
    assert_eq!(s1.offsets_ms, vec![9]);
    assert_eq!(lab.job(3).unwrap().progress_milli, 2_000);
    assert_eq!(lab.eta_ms(1, 1_700), None);
    assert_eq!(lab.eta_ms(3, 1_700), Some(4));

    let s2 = lab.advance_timed(20, 1_000, &[bench(1, true)]);
    let finished = vec!["research.branch_a", "research.solo"];
    assert_eq!(s2.step.finished, finished);
    assert_eq!(s2.offsets_ms, vec![12, 18]);

    let total_input = 10u128 * 1_700 + 20u128 * 1_000;
    let total_discard = s1.discarded_milli + s2.discarded_milli;
    assert_eq!(total_discard, 2_000);
    let finished_cost: u128 = lab
        .done()
        .iter()
        .filter(|id| *id != "research.root")
        .map(|id| u128::from(graph.get(id).unwrap().cost) * 1000)
        .sum();
    let in_progress: u128 = (1..=3)
        .filter_map(|id| lab.job(id))
        .map(|j| u128::from(j.progress_milli))
        .sum();
    assert_eq!(total_input, finished_cost + in_progress + total_discard);

    lab.enqueue(4, "research.apex").unwrap();
    let s3 = lab.advance_timed(5, 4_000, &[bench(4, true)]);
    assert_eq!(s3.step.finished, vec!["research.apex"]);
    assert!(graph.locked_places(lab.done()).is_empty());
}

#[test]
fn input_order_determinism_for_layers_and_codec() {
    let forward = ResearchGraph::parse(DIAMOND_TEXT).unwrap();
    let reversed = ResearchGraph::parse(DIAMOND_REVERSED).unwrap();
    assert_eq!(forward.layers(), reversed.layers());
    assert_eq!(forward.isolated(), reversed.isolated());

    let empty = DoneSet::default();
    assert_eq!(
        forward.path_to("research.apex", &empty),
        reversed.path_to("research.apex", &empty)
    );
    assert_eq!(
        forward.locked_places(&empty),
        reversed.locked_places(&empty)
    );

    let mut lab_a = Lab::new(forward);
    let mut lab_b = Lab::new(reversed);
    for lab in [&mut lab_a, &mut lab_b] {
        lab.enqueue(10, "research.root").unwrap();
        lab.enqueue(20, "research.solo").unwrap();
        lab.advance_timed(7, 2_000, &[bench(10, true)]);
    }
    assert_eq!(lab_a.encode(), lab_b.encode());
    assert_eq!(lab_a.done().encode(), lab_b.done().encode());
}

#[test]
fn codec_round_trip_and_bad_payload_rejection() {
    let graph = ResearchGraph::parse(DIAMOND_TEXT).unwrap();
    let mut lab = Lab::new(graph.clone());
    lab.scope = 42;
    lab.enqueue(1, "research.root").unwrap();
    lab.advance_timed(5, 2_000, &[bench(1, true)]);
    lab.enqueue(1, "research.branch_a").unwrap();
    lab.enqueue(2, "research.branch_b").unwrap();
    lab.advance_timed(3, 1_000, &[bench(1, false)]);

    let encoded_lab = lab.encode();
    let decoded_lab = Lab::decode(graph.clone(), &encoded_lab).unwrap();
    assert_eq!(decoded_lab, lab);
    assert_eq!(decoded_lab.scope, 42);
    assert_eq!(decoded_lab.eta_ms(1, 1_000), None);
    assert_eq!(decoded_lab.job(2).unwrap().progress_milli, 3_000);

    let encoded_done = lab.done().encode();
    assert_eq!(&DoneSet::decode(&encoded_done).unwrap(), lab.done());
    assert_eq!(
        Lab::decode(graph.clone(), &[2, b'L']),
        Err(DecodeError::Version)
    );
    assert_eq!(
        Lab::decode(graph.clone(), &encoded_done),
        Err(DecodeError::Invalid)
    );
    assert_eq!(DoneSet::decode(&encoded_lab), Err(DecodeError::Invalid));
    assert_eq!(
        Lab::decode(graph.clone(), &encoded_lab[..encoded_lab.len() - 1]),
        Err(DecodeError::Truncated)
    );
    let mut trailing = encoded_lab.clone();
    trailing.push(0);
    assert_eq!(
        Lab::decode(graph.clone(), &trailing),
        Err(DecodeError::Trailing)
    );
    let mut trailing_done = encoded_done.clone();
    trailing_done.push(0);
    assert_eq!(DoneSet::decode(&trailing_done), Err(DecodeError::Trailing));

    for bad_done in [
        encode_done_raw(&[""]),
        encode_done_raw(&["research.solo", "research.root"]),
        encode_done_raw(&["research.root", "research.root"]),
    ] {
        assert_eq!(DoneSet::decode(&bad_done), Err(DecodeError::Invalid));
    }
    let bad_labs = [
        encode_lab_raw(1, &["research.branch_a"], &[]),
        encode_lab_raw(1, &[], &[(1, "research.root", 10_000, 1)]),
        encode_lab_raw(1, &[], &[(1, "research.solo", 0, 0)]),
        encode_lab_raw(1, &[], &[(1, "research.root", 0, 2)]),
    ];
    for payload in bad_labs {
        assert_eq!(
            Lab::decode(graph.clone(), &payload),
            Err(DecodeError::Invalid)
        );
    }
    let mut bad_utf8 = vec![1, b'D'];
    bad_utf8.extend(1u64.to_le_bytes());
    bad_utf8.extend(1u64.to_le_bytes());
    bad_utf8.push(0xff);
    assert_eq!(DoneSet::decode(&bad_utf8), Err(DecodeError::Invalid));
}

#[test]
fn cycle_witness_excludes_non_cycle_prefix() {
    let text = "\
entry | 入口 | 1 | - | - | - | 1
a | 环甲 | 1 | - | entry,c | - | 1
b | 环乙 | 1 | - | a | - | 1
c | 环丙 | 1 | - | b | - | 1
";
    assert_eq!(
        ResearchGraph::parse(text),
        Err(GraphError::Cycle(vec!["a".into(), "b".into(), "c".into()]))
    );
}
