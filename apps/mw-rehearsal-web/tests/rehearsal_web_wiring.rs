//! `mw-rehearsal-web` C ABI 接线测试：会话状态机、快照错误拒收、
//! 改动 JSON 编解码与边界、64 位坐标、以及推进步长无关性与确定性。

use mw_rehearsal::{BlockInfo, Snapshot};
use mw_rehearsal_web::{rh_alloc, rh_change, rh_load, rh_out_len, rh_out_ptr, rh_report, rh_run};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const LARGE_POS_X: i64 = i32::MAX as i64 + 100;
const LARGE_NEG_Z: i64 = i32::MIN as i64 - 100;
const PACKS: &[&str] = &["machine", "logistics", "structure", "power", "fluidfield"];
const BLOCK_DEFS: &[&str] = &[
    include_str!("../../../crates/mw-content/data/tier1.json"),
    include_str!("../../../crates/mw-content/data/chem1.json"),
    include_str!("../../../crates/mw-content/data/coke_chem.json"),
    include_str!("../../../crates/mw-content/data/cold_chem.json"),
    include_str!("../../../crates/mw-content/data/extraction_chem.json"),
    include_str!("../../../crates/mw-content/data/machining_chem.json"),
    include_str!("../../../crates/mw-content/data/motor_chem.json"),
    include_str!("../../../crates/mw-content/data/optics_chem.json"),
    include_str!("../../../crates/mw-content/data/plating_chem.json"),
    include_str!("../../../crates/mw-content/data/power_shard.json"),
    include_str!("../../../crates/mw-content/data/rf_chem.json"),
    include_str!("../../../crates/mw-content/data/server_chem.json"),
    include_str!("../../../crates/mw-content/data/shell_chem.json"),
    include_str!("../../../crates/mw-content/data/shell_machines.json"),
    include_str!("../../../crates/mw-content/data/shell_rail.json"),
    include_str!("../../../crates/mw-content/data/steam_water.json"),
    include_str!("../../../crates/mw-content/data/timber_chem.json"),
    include_str!("../../../crates/mw-content/data/vault_machines.json"),
];

fn collect_base_blocks(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::String(s) if s.starts_with("base:") => {
            out.insert(s.clone());
        }
        Value::Array(items) => items.iter().for_each(|x| collect_base_blocks(x, out)),
        Value::Object(map) => map.values().for_each(|x| collect_base_blocks(x, out)),
        _ => {}
    }
}

fn minimal_snapshot(clock_ms: u64) -> Snapshot {
    let mut names = BTreeSet::new();
    for raw in BLOCK_DEFS {
        collect_base_blocks(&serde_json::from_str(raw).expect("合法 JSON"), &mut names);
    }
    names.extend(["base:kiln_ctrl", "base:kiln_brick", "base:kiln_port"].map(str::to_owned));
    names.remove("base:air");
    let blocks = std::iter::once(("base:air".to_owned(), false))
        .chain(names.into_iter().map(|n| (n, true)))
        .map(|(name, solid)| BlockInfo {
            name,
            solid,
            opaque: false,
        })
        .collect();
    Snapshot {
        seed: 7,
        clock_ms,
        packs: PACKS.iter().map(|&p| p.into()).collect(),
        blocks,
        chunks: vec![],
        domains: vec![],
        chests: vec![],
    }
}

fn write_input(bytes: &[u8]) {
    let ptr = rh_alloc(bytes.len());
    if !bytes.is_empty() {
        assert!(!ptr.is_null(), "rh_alloc 返回空指针");
        // SAFETY: rh_alloc 刚刚为当前线程会话分配了长度至少为 bytes.len() 的可写缓冲区。
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        }
    }
}

fn read_output() -> String {
    let len = rh_out_len();
    let ptr = rh_out_ptr();
    let slice = if len == 0 {
        &[]
    } else {
        assert!(!ptr.is_null(), "rh_out_ptr 在非空输出时返回空指针");
        // SAFETY: rh_out_ptr/rh_out_len 指向当前线程会话刚写入的有效输出缓冲。
        unsafe { std::slice::from_raw_parts(ptr, len) }
    };
    std::str::from_utf8(slice)
        .expect("输出缓冲应为合法 UTF-8")
        .to_owned()
}

fn call_load(bytes: &[u8]) -> (u32, String) {
    write_input(bytes);
    (rh_load(), read_output())
}
fn call_change(bytes: &[u8]) -> (u32, String) {
    write_input(bytes);
    (rh_change(), read_output())
}
fn call_change_json(v: &Value) -> (u32, String) {
    call_change(v.to_string().as_bytes())
}
fn call_run(ms: u32, step_ms: u32) -> (u32, String) {
    (rh_run(ms, step_ms), read_output())
}
fn call_report() -> (u32, String) {
    (rh_report(), read_output())
}

fn load_minimal(clock_ms: u64) {
    let (ok, out) = call_load(&minimal_snapshot(clock_ms).encode());
    assert_eq!(ok, 1, "最小快照装载失败：{out}");
    assert!(out.is_empty(), "装载成功时输出应为空，实际：{out}");
}

#[test]
fn operations_before_load_report_missing_snapshot() {
    // 显式清空线程本地会话，保证并行与单线程执行顺序一致。
    let (ok, out) = call_load(&[]);
    assert_eq!(ok, 0);
    assert!(!out.is_empty());

    assert_eq!(call_run(100, 50), (0, "还没有装载快照".into()));
    assert_eq!(call_report(), (0, "还没有装载快照".into()));
    let order = json!({"type": "PlaceOrder", "desk": [0, 0, 0], "recipe": "gear", "qty": 2});
    assert_eq!(call_change_json(&order), (0, "还没有装载快照".into()));
    // JSON 解析在检查快照之前执行。
    assert_eq!(call_change(b"{not-json"), (0, "改动不是 JSON".into()));
}

#[test]
fn load_rejects_corrupt_truncated_trailing_and_mismatched_snapshots() {
    load_minimal(0);
    // 失败的 rh_load 会先清掉旧会话。
    assert_eq!(call_load(&[]).0, 0);
    assert_eq!(call_report(), (0, "还没有装载快照".into()));

    let (ok, err) = call_load(b"NOPE\x01\x00\x00\x00");
    assert_eq!(ok, 0);
    assert!(err.contains("不是预演快照"), "实际错误：{err}");

    let valid = minimal_snapshot(0).encode();
    let mut bad_ver = valid.clone();
    bad_ver[4] = 99;
    let (ok, err) = call_load(&bad_ver);
    assert_eq!(ok, 0);
    assert!(err.contains("版本不符"), "实际错误：{err}");

    assert_eq!(call_load(&valid[..valid.len() - 1]).0, 0);

    let mut trailing = valid;
    trailing.push(0xAA);
    let (ok, err) = call_load(&trailing);
    assert_eq!(ok, 0);
    assert!(err.contains("多余数据"), "实际错误：{err}");

    let mut unknown_pack = minimal_snapshot(0);
    unknown_pack.packs = vec!["no_such_pack".into()];
    let (ok, err) = call_load(&unknown_pack.encode());
    assert_eq!(ok, 0);
    assert!(err.contains("没有玩法包"), "实际错误：{err}");

    let mut bad_blocks = minimal_snapshot(0);
    bad_blocks.blocks[0].name = "base:not_air".into();
    let (ok, err) = call_load(&bad_blocks.encode());
    assert_eq!(ok, 0);
    assert!(err.contains("方块表"), "实际错误：{err}");
}

#[test]
fn load_run_and_report_shape_and_boundaries() {
    load_minimal(5_000);
    let (ok, text) = call_report();
    assert_eq!(ok, 1, "report 失败：{text}");
    let v: Value = serde_json::from_str(&text).expect("report 应为合法 JSON");
    assert_eq!(v["elapsed_ms"], 0);
    assert_eq!(v["machines"], json!([]));
    assert_eq!(v["totals"], json!({}));
    assert_eq!(v["names"], json!({}));
    assert_eq!(v["routes"], json!([]));

    assert_eq!(call_run(0, 50), (1, String::new()));
    assert_eq!(call_run(150, 50), (1, String::new()));
    // step_ms == 0 在模拟层钳制为 1ms。
    assert_eq!(call_run(25, 0), (1, String::new()));
    let v: Value = serde_json::from_str(&call_report().1).unwrap();
    assert_eq!(v["elapsed_ms"], 175);

    // 重新装载新快照后，elapsed_ms 归零。
    load_minimal(12_000);
    let v: Value = serde_json::from_str(&call_report().1).unwrap();
    assert_eq!(v["elapsed_ms"], 0);
}

#[test]
fn run_is_deterministic_across_step_sizes_and_splits() {
    let run_case = |steps: &[(u32, u32)]| -> String {
        load_minimal(1_000);
        for &(ms, step) in steps {
            assert_eq!(call_run(ms, step), (1, String::new()));
        }
        assert_eq!(call_report().0, 1);
        read_output()
    };
    let (fine, coarse, split) = (
        run_case(&[(200, 10)]),
        run_case(&[(200, 50)]),
        run_case(&[(60, 20), (140, 20)]),
    );
    assert_eq!(fine, coarse);
    assert_eq!(fine, split);
    let v: Value = serde_json::from_str(&fine).unwrap();
    assert_eq!(v["elapsed_ms"], 200);
}

#[test]
fn change_rejects_unsupported_and_malformed_payloads() {
    load_minimal(0);
    for bad in [&b"\xFF\xFE"[..], b"", b"not-json"] {
        assert_eq!(call_change(bad), (0, "改动不是 JSON".into()));
    }
    let bad_types = [json!([]), json!({}), json!({"type": 123})];
    for u in bad_types
        .into_iter()
        .chain([json!({"type": "DeleteWorld"})])
    {
        assert_eq!(call_change_json(&u), (0, "预演不支持这种改动".into()));
    }
    let over = u64::from(u32::MAX) + 1;
    for k in [
        json!(""),
        json!("a:b"),
        json!("a b"),
        json!("a-b"),
        json!(9),
    ] {
        let p = json!({"type": "PlaceOrder", "desk": [1, 2, 3], "recipe": k, "qty": 1});
        let t = json!({"type": "SetTarget", "node": [1, 2, 3], "item": k, "keep_at_least": 1});
        assert_eq!(call_change_json(&p), (0, "物品键不合法".into()));
        assert_eq!(call_change_json(&t), (0, "物品键不合法".into()));
    }
    for q in [json!(-1), json!(1.5), json!("4"), json!(over)] {
        let p = json!({"type": "PlaceOrder", "desk": [1, 2, 3], "recipe": "gear", "qty": q});
        let r = json!({"type": "SetRecipe", "at": [1, 2, 3], "recipe": q});
        let t = json!({"type": "SetTarget", "node": [1, 2, 3], "item": "gear", "keep_at_least": q});
        assert_eq!(call_change_json(&p), (0, "数量不合法".into()));
        assert_eq!(call_change_json(&r), (0, "数量不合法".into()));
        assert_eq!(call_change_json(&t), (0, "数量不合法".into()));
    }
    for bad_pos in [
        json!(null),
        json!([1, 2]),
        json!([1, "x", 3]),
        json!([1.5, 2, 3]),
    ] {
        let p = json!({"type": "PlaceOrder", "desk": bad_pos, "recipe": "gear", "qty": 1});
        let r = json!({"type": "SetRecipe", "at": bad_pos, "recipe": null});
        let t = json!({"type": "SetTarget", "node": bad_pos, "item": "gear", "keep_at_least": 1});
        assert_eq!(call_change_json(&p), (0, "缺少坐标".into()));
        assert_eq!(call_change_json(&r), (0, "缺少坐标".into()));
        assert_eq!(call_change_json(&t), (0, "缺少坐标".into()));
    }
}

#[test]
fn change_accepts_valid_shapes_with_64bit_coords_past_json_gate() {
    load_minimal(0);
    let json_errors = [
        "还没有装载快照",
        "改动不是 JSON",
        "预演不支持这种改动",
        "物品键不合法",
        "数量不合法",
        "缺少坐标",
    ];
    let coords = json!([LARGE_POS_X, 0_i64, LARGE_NEG_Z]);
    for payload in [
        json!({"type": "PlaceOrder", "desk": coords, "recipe": "iron_gear_2", "qty": 4}),
        json!({"type": "SetRecipe", "at": coords, "recipe": null}),
        json!({"type": "SetRecipe", "at": coords, "recipe": 0}),
        json!({"type": "SetTarget", "node": coords, "item": "iron_gear_2", "keep_at_least": 8}),
    ] {
        let (ok, out) = call_change_json(&payload);
        if ok == 0 {
            assert!(
                !json_errors.contains(&out.as_str()),
                "合法改动应通过 JSON 校验进入模拟层：{payload} -> {out}"
            );
        } else {
            assert!(out.is_empty(), "改动成功时输出应为空，实际：{out}");
        }
    }
}
