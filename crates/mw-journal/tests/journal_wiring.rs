//! Cross-module wiring integration tests for `mw-journal`.
//!
//! Covers empty-journal invariants, on-disk header/frame/CRC32 layout,
//! record decode rejection, unsupported headers, non-EOF corruption,
//! valid-CRC bad-body/seq rejection, deterministic segment output,
//! oversize rollover, and multi-round prune/metrics lifecycle.

mod common;
use common::{rec, Scratch};
use mw_journal::{
    crc32, Config, DomainStage, Handoff, Journal, JournalError, Kind, PruneReport, Record,
    HEADER_LEN, MAGIC, MAX_BODY, VERSION,
};
use std::fs;
use std::path::Path;

const SMALL_CFG: Config = Config { segment_cap: 320 };

fn rec_seq(seq: u64, op: u64, payload: usize) -> Record {
    Record {
        seq,
        ..rec(op, payload)
    }
}

fn build_frame(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(body).to_le_bytes());
    out.extend_from_slice(body);
    out
}

fn build_segment(instance: u64, frames: &[Vec<u8>]) -> Vec<u8> {
    let cap = HEADER_LEN + frames.iter().map(Vec::len).sum::<usize>();
    let mut out = Vec::with_capacity(cap);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&instance.to_le_bytes());
    frames.iter().for_each(|f| out.extend_from_slice(f));
    out
}

fn assert_corrupt_at(dir: &Path, seg: &Path, data: &[u8], expected_offset: u64) -> String {
    fs::write(seg, data).unwrap();
    match Journal::open(dir, 1) {
        Err(JournalError::Corrupt { offset, .. }) if offset == expected_offset => {
            Journal::open(dir, 1).unwrap_err().to_string()
        }
        other => panic!("expected Corrupt at {expected_offset}, got {other:?}"),
    }
}

fn assert_decode_err(buf: &[u8]) {
    assert!(matches!(Record::decode(buf), Err(JournalError::Decode(_))));
}

#[test]
fn empty_journal_invariants_and_idempotent_ops() {
    let dir = Scratch::new();
    let mut j = Journal::open(dir.path(), 77).unwrap();

    assert_eq!((j.instance(), j.next_seq(), j.last_seq()), (77, 1, 0));
    assert_eq!(*j.recovery(), Default::default());
    assert!(j.segments().is_empty() && j.scan(0).next().is_none());
    assert!(j.prunable(u64::MAX).is_empty());
    assert_eq!(j.prune_upto(u64::MAX).unwrap(), PruneReport::default());
    j.prune(&[]).unwrap();
    j.sync().unwrap();
    assert!(dir.segments().is_empty());

    let m = j.metrics();
    assert_eq!(
        (m.sealed_segments, m.active_bytes, m.total_bytes),
        (0, 0, 0)
    );
    assert_eq!((m.pruned_segments, m.pruned_bytes), (0, 0));
    assert_eq!((m.oldest_seq, m.next_seq), (None, 1));
}

#[test]
fn on_disk_header_frame_and_crc32_match_public_constants() {
    let dir = Scratch::new();
    let instance = 0x0102_0304_0506_0708;
    let mut j = Journal::open(dir.path(), instance).unwrap();

    let input = Record {
        seq: 999,
        handoff: Handoff::Unbox,
        ..rec(5, 12)
    };
    assert_eq!(j.append(&input).unwrap(), 1, "caller seq must be ignored");
    j.sync().unwrap();

    let raw = fs::read(&dir.segments()[0]).unwrap();
    assert_eq!(&raw[0..4], MAGIC);
    assert_eq!(&raw[4..8], &VERSION.to_le_bytes());
    assert_eq!(&raw[8..16], &instance.to_le_bytes());

    let body_len = u32::from_le_bytes(raw[16..20].try_into().unwrap()) as usize;
    let stored_crc = u32::from_le_bytes(raw[20..24].try_into().unwrap());
    let body = &raw[24..24 + body_len];
    assert_eq!(raw.len(), HEADER_LEN + 8 + body_len);
    assert_eq!(stored_crc, crc32(body));

    let expected = Record { seq: 1, ..input };
    assert_eq!(Record::decode(body).unwrap(), expected);
    assert_eq!(j.scan(0).next().unwrap().unwrap(), expected);
}

#[test]
fn decode_rejects_bad_tags_oversized_counts_and_invalid_utf8() {
    let base = rec(1, 4).encode().unwrap();
    for bad_kind in [0u8, 5, 255] {
        let mut buf = base.clone();
        buf[0] = bad_kind;
        assert_decode_err(&buf);
    }
    for bad_handoff in [5u8, 255] {
        let mut buf = base.clone();
        buf[33] = bad_handoff;
        assert_decode_err(&buf);
    }

    let mut bad_pre = base;
    bad_pre[34..38].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_decode_err(&bad_pre);

    let empty = Record {
        pre: vec![],
        domains: vec![],
        output: vec![],
        ..rec(1, 0)
    };
    let mut bad_dom = empty.encode().unwrap();
    bad_dom[38..42].copy_from_slice(&999u32.to_le_bytes());
    assert_decode_err(&bad_dom);

    let mut bad_utf8 = Record {
        pre: vec![("aa".into(), 1)],
        ..empty.clone()
    }
    .encode()
    .unwrap();
    bad_utf8[42..44].copy_from_slice(&[0xFF, 0xFE]);
    assert_decode_err(&bad_utf8);

    let stage = DomainStage {
        name: "bb".into(),
        post_rev: 2,
        stage: vec![9],
    };
    let mut bad_stage = Record {
        domains: vec![stage],
        ..empty
    }
    .encode()
    .unwrap();
    bad_stage[46..48].copy_from_slice(&[0xC3, 0x28]);
    assert_decode_err(&bad_stage);
}

#[test]
fn open_rejects_bad_version_short_non_prefix_header_and_ignores_foreign_files() {
    let dir = Scratch::new();
    let jdir = dir.path().join("journal");
    fs::create_dir_all(&jdir).unwrap();
    let seg = jdir.join("j-0000000000000001.mwj");

    let mut bad_ver = build_segment(1, &[]);
    bad_ver[4..8].copy_from_slice(&(VERSION + 1).to_le_bytes());
    let msg = assert_corrupt_at(dir.path(), &seg, &bad_ver, 4);
    assert!(msg.contains("offset 4"));
    assert_eq!(fs::read(&seg).unwrap(), bad_ver);

    // Short non-prefix file must be rejected without deletion.
    assert_corrupt_at(dir.path(), &seg, b"NOPE", 0);
    assert!(seg.exists());

    // Foreign filenames are ignored by directory listing.
    let r1 = rec_seq(1, 1, 6);
    fs::write(
        &seg,
        build_segment(1, &[build_frame(&r1.encode().unwrap())]),
    )
    .unwrap();
    for name in ["notes.txt", "j-short.mwj", "j-zzzzzzzzzzzzzzzz.mwj"] {
        fs::write(jdir.join(name), b"ignored").unwrap();
    }
    let j = Journal::open(dir.path(), 1).unwrap();
    assert_eq!(j.last_seq(), 1);
    assert_eq!(j.scan(0).next().unwrap().unwrap(), r1);
}

#[test]
fn open_rejects_oversized_frame_bad_body_wrong_seq_and_non_eof_crc_error() {
    let dir = Scratch::new();
    let jdir = dir.path().join("journal");
    fs::create_dir_all(&jdir).unwrap();
    let seg = jdir.join("j-0000000000000001.mwj");

    let mut huge = ((MAX_BODY + 1) as u32).to_le_bytes().to_vec();
    huge.extend_from_slice(&0u32.to_le_bytes());
    assert_corrupt_at(dir.path(), &seg, &build_segment(1, &[huge]), 16);

    let mut bad_body = rec(1, 2).encode().unwrap();
    bad_body[0] = 99;
    let frame = build_frame(&bad_body);
    assert_corrupt_at(dir.path(), &seg, &build_segment(1, &[frame]), 16);

    let wrong_seq = build_frame(&rec_seq(42, 1, 2).encode().unwrap());
    assert_corrupt_at(dir.path(), &seg, &build_segment(1, &[wrong_seq]), 16);

    // Non-EOF CRC mismatch must not be tolerated as a torn tail.
    let mut f1 = build_frame(&rec_seq(1, 1, 4).encode().unwrap());
    let f2 = build_frame(&rec_seq(2, 2, 4).encode().unwrap());
    f1[10] ^= 0xAA;
    assert_corrupt_at(dir.path(), &seg, &build_segment(1, &[f1, f2]), 16);
}

fn sample_entries() -> Vec<Record> {
    let mk = |kind, handoff, op, n| Record {
        kind,
        handoff,
        ..rec(op, n)
    };
    vec![
        mk(Kind::Applied, Handoff::Pickup, 1, 16),
        Record {
            pre: vec![("域:地形".into(), 10)],
            domains: vec![],
            output: vec![7, 8],
            ..mk(Kind::Sealed, Handoff::Unbox, 2, 0)
        },
        mk(Kind::Fault, Handoff::Transfer, 3, 180),
        Record {
            pre: vec![],
            domains: vec![],
            output: vec![],
            ..mk(Kind::Tick, Handoff::None, 4, 0)
        },
        mk(Kind::Applied, Handoff::Relic, 5, 16),
    ]
}

#[test]
fn deterministic_output_oversize_rollover_and_prune_metrics_lifecycle() {
    let entries = sample_entries();

    let (d1, d2) = (Scratch::new(), Scratch::new());
    let mut j1 = Journal::open_with(d1.path(), 11, SMALL_CFG).unwrap();
    let mut j2 = Journal::open_with(d2.path(), 11, SMALL_CFG).unwrap();
    for r in &entries {
        assert_eq!(j1.append(r).unwrap(), j2.append(r).unwrap());
    }
    j1.sync().unwrap();
    j2.sync().unwrap();

    let (s1, s2) = (d1.segments(), d2.segments());
    assert!(s1.len() >= 3 && s1.len() == s2.len());
    for (p1, p2) in s1.iter().zip(s2.iter()) {
        assert_eq!(p1.file_name(), p2.file_name());
        assert_eq!(fs::read(p1).unwrap(), fs::read(p2).unwrap());
    }

    let got: Vec<Record> = j1.scan(0).collect::<Result<_, _>>().unwrap();
    assert_eq!(got.len(), entries.len());
    for (i, (orig, replayed)) in entries.iter().zip(got.iter()).enumerate() {
        let exp = Record {
            seq: i as u64 + 1,
            ..orig.clone()
        };
        assert_eq!(replayed, &exp);
        assert_eq!(replayed.encode().unwrap(), exp.encode().unwrap());
    }

    let cut1 = j1.segments()[0].last_seq.unwrap();
    let r1 = j1.prune_upto(cut1).unwrap();
    let cut2 = j1.segments()[0].last_seq.unwrap();
    let r2 = j1.prune_upto(cut2).unwrap();
    let m = j1.metrics();
    assert_eq!(
        m.pruned_segments,
        (r1.removed_segments + r2.removed_segments) as u64
    );
    assert_eq!(m.pruned_bytes, r1.removed_bytes + r2.removed_bytes);
    assert_eq!(m.oldest_seq, Some(cut2 + 1));
    assert!(j1.scan(0).map(|r| r.unwrap().seq).eq(cut2 + 1..=5));
    drop(j1);

    let mr = Journal::open_with(d1.path(), 11, SMALL_CFG)
        .unwrap()
        .metrics();
    assert_eq!((mr.pruned_segments, mr.pruned_bytes), (0, 0));
    assert_eq!((mr.oldest_seq, mr.next_seq), (Some(cut2 + 1), 6));
}
