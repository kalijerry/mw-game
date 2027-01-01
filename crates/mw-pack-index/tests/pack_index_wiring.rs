//! `mw-pack-index` integration tests covering main-table fallback, part merging,
//! sorting, formatting, error paths, and deterministic output.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use mw_pack_index::{blocks_json, icons_json};
use serde_json::Value;

struct TempPack(PathBuf);

impl TempPack {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("mw-pack-index-wiring-{}-{tag}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clean stale temp dir");
        }
        fs::create_dir_all(&dir).expect("create temp pack dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, rel: &str, content: &str) {
        let full = self.0.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(&full, content).expect("write fixture file");
    }
}

impl Drop for TempPack {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text).expect("valid json output")
}

#[test]
fn blocks_returns_main_table_verbatim_without_json_parts() {
    let pack = TempPack::new("blocks-verbatim");
    let raw = r#"{"blocks":{"stone":{"solid":true}},"version":1}"#;
    pack.write("blocks.json", raw);
    // Non-json files in parts dir must be ignored and keep verbatim fallback.
    pack.write("blocks/notes.txt", "ignored");
    pack.write("blocks/draft.json.bak", "not json");

    let out = blocks_json(pack.path()).expect("read main blocks");
    assert_eq!(out, raw);
}

#[test]
fn blocks_merges_main_and_parts_preserving_metadata_and_pretty_format() {
    let pack = TempPack::new("blocks-merge");
    pack.write(
        "blocks.json",
        r#"{"meta":"pack-a","blocks":{"alpha":{"tint":1}}}"#,
    );
    pack.write(
        "blocks/02_beta.json",
        r#"{"beta":{"tint":2},"gamma":{"tint":3}}"#,
    );
    pack.write("blocks/01_delta.json", r#"{"delta":{"tint":4}}"#);
    pack.write("blocks/ignore.md", "# ignore");

    let out = blocks_json(pack.path()).expect("merge blocks");
    assert!(out.contains('\n'), "merged output should be pretty-printed");
    let doc = parse_json(&out);
    assert_eq!(doc["meta"], "pack-a");
    let table = doc["blocks"].as_object().expect("blocks object");
    assert_eq!(table.len(), 4);
    assert_eq!(table["alpha"]["tint"], 1);
    assert_eq!(table["beta"]["tint"], 2);
    assert_eq!(table["gamma"]["tint"], 3);
    assert_eq!(table["delta"]["tint"], 4);

    // Repeated calls must be byte-for-byte deterministic.
    assert_eq!(blocks_json(pack.path()).expect("second read"), out);
}

#[test]
fn blocks_works_with_parts_only_and_no_main_table() {
    let pack = TempPack::new("blocks-parts-only");
    pack.write("blocks/first.json", r#"{"ore":{"hard":3}}"#);
    pack.write("blocks/second.json", r#"{"glass":{"hard":1}}"#);

    let doc = parse_json(&blocks_json(pack.path()).expect("parts only blocks"));
    let table = doc["blocks"].as_object().expect("blocks object");
    assert_eq!(table.len(), 2);
    assert_eq!(table["ore"]["hard"], 3);
    assert_eq!(table["glass"]["hard"], 1);
}

#[test]
fn blocks_reports_missing_and_invalid_inputs() {
    let empty = TempPack::new("blocks-empty");
    let err = blocks_json(empty.path()).expect_err("missing main and parts");
    assert_eq!(err.kind(), ErrorKind::NotFound);

    let dup_main = TempPack::new("blocks-dup-main");
    dup_main.write("blocks.json", r#"{"blocks":{"stone":{}}}"#);
    dup_main.write("blocks/stone.json", r#"{"stone":{}}"#);
    let err = blocks_json(dup_main.path()).expect_err("duplicate with main");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("stone 重复登记"));

    let dup_parts = TempPack::new("blocks-dup-parts");
    dup_parts.write("blocks/a.json", r#"{"brick":{}}"#);
    dup_parts.write("blocks/b.json", r#"{"brick":{}}"#);
    let err = blocks_json(dup_parts.path()).expect_err("duplicate between parts");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("brick 重复登记"));

    let bad_part = TempPack::new("blocks-bad-part");
    bad_part.write("blocks/list.json", r#"["not-an-object"]"#);
    let err = blocks_json(bad_part.path()).expect_err("non-object part");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("要写成 {键: 外观}"));

    let bad_table = TempPack::new("blocks-bad-table");
    bad_table.write("blocks.json", r#"{"blocks":[]}"#);
    bad_table.write("blocks/a.json", r#"{"x":{}}"#);
    let err = blocks_json(bad_table.path()).expect_err("non-object blocks field");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("要写成 {键: 外观}"));

    let bad_root = TempPack::new("blocks-bad-root");
    bad_root.write("blocks.json", r#"[1,2,3]"#);
    bad_root.write("blocks/a.json", r#"{"x":{}}"#);
    let err = blocks_json(bad_root.path()).expect_err("non-object root");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("要是对象"));

    let bad_json = TempPack::new("blocks-bad-json");
    bad_json.write("blocks/broken.json", "{not-valid");
    let err = blocks_json(bad_json.path()).expect_err("invalid json part");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("broken.json"));
}

#[test]
fn icons_returns_main_table_verbatim_without_json_parts() {
    let pack = TempPack::new("icons-verbatim");
    let raw = r#"{"cell":16,"icons":[{"key":"iron","texture":"iron.png"}]}"#;
    pack.write("models/icons.json", raw);
    pack.write("models/icons/readme.txt", "ignored");

    assert_eq!(icons_json(pack.path()).expect("verbatim icons"), raw);
}

#[test]
fn icons_merges_sorted_by_key_and_is_order_independent() {
    let pack_a = TempPack::new("icons-order-a");
    pack_a.write("models/icons.json", r#"{"cell":32,"icons":[{"key":"b"}]}"#);
    pack_a.write("models/icons/z.json", r#"{"key":"d","texture":"d.png"}"#);
    pack_a.write("models/icons/a.json", r#"{"key":"a","texture":"a.png"}"#);
    pack_a.write("models/icons/m.json", r#"{"key":"c","texture":"c.png"}"#);

    let pack_b = TempPack::new("icons-order-b");
    pack_b.write("models/icons.json", r#"{"cell":32,"icons":[{"key":"b"}]}"#);
    pack_b.write("models/icons/01.json", r#"{"key":"a","texture":"a.png"}"#);
    pack_b.write("models/icons/02.json", r#"{"key":"c","texture":"c.png"}"#);
    pack_b.write("models/icons/03.json", r#"{"key":"d","texture":"d.png"}"#);

    let out_a = icons_json(pack_a.path()).expect("icons a");
    let out_b = icons_json(pack_b.path()).expect("icons b");
    assert_eq!(out_a, out_b, "output must not depend on part filenames");

    let doc = parse_json(&out_a);
    assert_eq!(doc["cell"], 32);
    let keys: Vec<&str> = doc["icons"]
        .as_array()
        .expect("icons array")
        .iter()
        .map(|entry| entry["key"].as_str().expect("string key"))
        .collect();
    assert_eq!(keys, ["a", "b", "c", "d"]);
    assert!(out_a.contains("\n      \"key\": \"c\""));
}

#[test]
fn icons_works_with_parts_only_and_no_main_table() {
    let pack = TempPack::new("icons-parts-only");
    pack.write("models/icons/two.json", r#"{"key":"wood"}"#);
    pack.write("models/icons/one.json", r#"{"key":"coal"}"#);

    let doc = parse_json(&icons_json(pack.path()).expect("parts only icons"));
    let keys: Vec<&str> = doc["icons"]
        .as_array()
        .expect("icons array")
        .iter()
        .map(|entry| entry["key"].as_str().expect("string key"))
        .collect();
    assert_eq!(keys, ["coal", "wood"]);
}

#[test]
fn icons_reports_missing_and_invalid_inputs() {
    let empty = TempPack::new("icons-empty");
    let err = icons_json(empty.path()).expect_err("missing icons");
    assert_eq!(err.kind(), ErrorKind::NotFound);

    let no_key = TempPack::new("icons-no-key");
    no_key.write("models/icons/nokey.json", r#"{"texture":"x.png"}"#);
    let err = icons_json(no_key.path()).expect_err("missing key field");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("缺少 key"));

    let num_key = TempPack::new("icons-num-key");
    num_key.write("models/icons/num.json", r#"{"key":42}"#);
    let err = icons_json(num_key.path()).expect_err("non-string key");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("缺少 key"));

    let dup_main = TempPack::new("icons-dup-main");
    dup_main.write("models/icons.json", r#"{"icons":[{"key":"lamp"}]}"#);
    dup_main.write("models/icons/lamp.json", r#"{"key":"lamp"}"#);
    let err = icons_json(dup_main.path()).expect_err("duplicate icon with main");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("lamp 重复登记"));

    let dup_parts = TempPack::new("icons-dup-parts");
    dup_parts.write("models/icons/one.json", r#"{"key":"pipe"}"#);
    dup_parts.write("models/icons/two.json", r#"{"key":"pipe"}"#);
    let err = icons_json(dup_parts.path()).expect_err("duplicate icon in parts");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("pipe 重复登记"));

    let bad_icons = TempPack::new("icons-bad-list");
    bad_icons.write("models/icons.json", r#"{"icons":{}}"#);
    bad_icons.write("models/icons/a.json", r#"{"key":"a"}"#);
    let err = icons_json(bad_icons.path()).expect_err("non-array icons field");
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert!(err.to_string().contains("icons 要是数组"));
}

#[test]
fn blocks_and_icons_coexist_without_interference() {
    let pack = TempPack::new("coexist");
    pack.write("blocks.json", r#"{"blocks":{"rail":{"kind":"track"}}}"#);
    pack.write("blocks/signal.json", r#"{"signal":{"kind":"lamp"}}"#);
    pack.write("models/icons.json", r#"{"icons":[{"key":"rail"}]}"#);
    pack.write("models/icons/signal.json", r#"{"key":"signal"}"#);

    let blocks = parse_json(&blocks_json(pack.path()).expect("read blocks"));
    let icons = parse_json(&icons_json(pack.path()).expect("read icons"));

    assert_eq!(blocks["blocks"].as_object().expect("blocks map").len(), 2);
    assert_eq!(icons["icons"].as_array().expect("icons list").len(), 2);
    assert!(blocks.get("icons").is_none());
    assert!(icons.get("blocks").is_none());
}
