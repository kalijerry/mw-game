//! 数据包重载事务与远程运维管理协议集成契约测试。

use std::collections::{BTreeMap, BTreeSet};

use mw_cheats::datapack::tx::{
    ConflictPolicy as Pol, PackChangeKind, PackDigest, PackSummary, ReloadAction,
    ReloadTransaction as Tx, ReloadTxError as TxErr, ReloadTxState as TxSt,
};
use mw_cheats::datapack::{
    DataPack, DataPackEntry, DataPackManifest, PackOrder, ReloadableRegistry, ResourceCategory,
    CURRENT_PACK_FORMAT as FMT,
};
use mw_cheats::server_ops::{
    authenticate_and_validate as auth, decode_request as dec_req, decode_response as dec_resp,
    encode_request as enc_req, encode_response as enc_resp, AdminAction as Act, AdminError as ErrK,
    AdminRequest, AdminResponse, AdminResponseStatus as St, AdminToken, ADMIN_CODEC_VERSION as VER,
    MAX_ADMIN_TOKEN_LEN, MAX_BACKUP_LABEL_BYTES, MAX_BROADCAST_BYTES, MAX_DETAIL_BYTES,
    MAX_PLAYER_ID_BYTES, MAX_REASON_BYTES, MIN_ADMIN_TOKEN_LEN,
};

type SumMap = BTreeMap<String, PackSummary>;
type Reg = ReloadableRegistry<String>;

fn pack(id: &str, enabled: bool, items: &[(&str, ResourceCategory, &str)]) -> DataPack {
    let categories = items.iter().map(|(_, c, _)| *c).collect::<BTreeSet<_>>();
    let entries = items.iter().map(|(e, c, p)| entry(*c, e, p)).collect();
    let description = id.into();
    let manifest = DataPackManifest {
        id: id.into(),
        format_version: FMT,
        description,
        enabled,
        categories,
    };
    DataPack { manifest, entries }
}
fn entry(category: ResourceCategory, id: &str, payload: &str) -> DataPackEntry {
    DataPackEntry {
        category,
        id: id.into(),
        payload: payload.into(),
    }
}

fn ord(ids: &[&str]) -> PackOrder {
    PackOrder::new(ids.iter().map(|s| (*s).into()).collect())
}

fn parse(_c: ResourceCategory, _id: &str, p: &str) -> Result<String, String> {
    if p.starts_with("ERR:") {
        Err(p.into())
    } else {
        Ok(p.into())
    }
}

fn sbytes(s: &[u8]) -> Vec<u8> {
    [&(s.len() as u32).to_be_bytes()[..], s].concat()
}

fn req_f(id: u64, tick: u64, op: u8, rest: &[u8]) -> Vec<u8> {
    [
        &[VER][..],
        &id.to_be_bytes(),
        &tick.to_be_bytes(),
        &[op],
        rest,
    ]
    .concat()
}

#[test]
fn tx_rollback_double_finalize_and_noop_idempotency() {
    let (r, o, empty) = (ResourceCategory::Recipes, ord(&["core"]), SumMap::new());
    let v1 = vec![pack("core", true, &[("core:bolt", r, "v1")])];
    let mut reg = Reg::new(FMT);
    let mut tx1 = Tx::plan(&reg, &empty, &o, &v1, Pol::AllowOverride).unwrap();
    assert_eq!(tx1.state(), TxSt::Planned);
    assert_eq!(tx1.commit(&mut reg, &o, &v1, parse).unwrap().generation, 1);
    let fin_c = Err(TxErr::AlreadyFinalized(TxSt::Committed));
    assert_eq!(tx1.commit(&mut reg, &o, &v1, parse), fin_c);

    let v1_sum = tx1.new_summaries().clone();
    let noop = Tx::plan(&reg, &v1_sum, &o, &v1, Pol::RejectConflicts).unwrap();
    assert!(!noop.plan_info().has_changes());
    assert_eq!(
        noop.plan_info().summary_digest,
        tx1.plan_info().summary_digest
    );
    let keep = ReloadAction::Keep {
        pack_id: "core".into(),
    };
    assert_eq!(noop.plan_info().actions, vec![keep]);

    let v2 = vec![pack("core", true, &[("core:bolt", r, "v2")])];
    let mut tx2 = Tx::plan(&reg, &v1_sum, &o, &v2, Pol::AllowOverride).unwrap();
    assert!(tx2.plan_info().has_changes());
    let snap = tx2.rollback().unwrap();
    assert_eq!((snap.saved_at_generation, &snap.summaries), (1, &v1_sum));
    assert_eq!((reg.generation(), tx2.state()), (1, TxSt::RolledBack));
    assert!(tx2.rollback().is_err());
    let fin_r = Err(TxErr::AlreadyFinalized(TxSt::RolledBack));
    assert_eq!(tx2.commit(&mut reg, &o, &v2, parse), fin_r);
}

#[test]
fn tx_digest_invariance_priority_and_disabled_exclusion() {
    let (r, t) = (ResourceCategory::Recipes, ResourceCategory::Tags);
    let base = pack("base", true, &[("core:plate", r, "iron")]);
    let patch = pack("patch", true, &[("core:plate", r, "steel")]);
    let off = pack("off_pack", false, &[("core:plate", r, "unused")]);
    let (reg, empty, allow) = (Reg::new(FMT), SumMap::new(), Pol::AllowOverride);
    let (o_ab, o_ba) = (
        ord(&["base", "patch", "off_pack"]),
        ord(&["patch", "base", "off_pack"]),
    );
    let (fwd, rev) = (
        vec![base.clone(), patch.clone(), off.clone()],
        vec![off, patch, base],
    );

    let tx_f = Tx::plan(&reg, &empty, &o_ab, &fwd, allow).unwrap();
    let tx_r = Tx::plan(&reg, &empty, &o_ab, &rev, allow).unwrap();
    assert_eq!(tx_f.plan_info(), tx_r.plan_info());
    assert_eq!(tx_f.plan_info().ordered_packs, vec!["base", "patch"]);
    assert_eq!(tx_f.plan_info().conflicts[0].winner, "patch");
    let tx_flip = Tx::plan(&reg, &empty, &o_ba, &fwd, allow).unwrap();
    assert_eq!(tx_flip.plan_info().conflicts[0].winner, "base");
    assert_ne!(
        tx_f.plan_info().summary_digest,
        tx_flip.plan_info().summary_digest
    );

    let one_on = vec![
        pack("base", true, &[("core:plate", r, "iron")]),
        pack("off", false, &[("core:plate", r, "other")]),
    ];
    let ok = Tx::plan(
        &reg,
        &empty,
        &ord(&["base", "off"]),
        &one_on,
        Pol::RejectConflicts,
    )
    .unwrap();
    assert!(!ok.plan_info().has_conflicts());

    let e = |c, id: &str, p: &str| DataPackEntry {
        category: c,
        id: id.into(),
        payload: p.into(),
    };
    let e1 = e(r, "a:b", "x");
    for x in [e(t, "a:b", "x"), e(r, "a:c", "x"), e(r, "a:b", "y")] {
        assert_ne!(PackDigest::of_entry(&e1), PackDigest::of_entry(&x));
    }
}

#[test]
fn tx_atomic_rollback_and_invalid_plan_rejection() {
    let (r, o, allow) = (
        ResourceCategory::Recipes,
        ord(&["base", "ext"]),
        Pol::AllowOverride,
    );
    let init = vec![pack("base", true, &[("core:gear", r, "ok_v1")])];
    let mut reg = Reg::new(FMT);
    reg.reload(&o, &init, parse).unwrap();
    let old_sum: SumMap = init
        .iter()
        .map(|p| (p.manifest.id.clone(), PackSummary::from_pack(p)))
        .collect();
    let old_snap = reg.snapshot().clone();

    let mut undecl = pack("ext", true, &[("core:rod", r, "ok")]);
    undecl.manifest.categories.clear();
    let trav = pack("ext", true, &[("core:../bad", r, "ok")]);
    let mut bad_ver = pack("ext", true, &[("core:rod", r, "ok")]);
    bad_ver.manifest.format_version = FMT + 1;
    for bad in [undecl, trav, bad_ver] {
        assert!(Tx::plan(&reg, &old_sum, &o, &[bad], allow).is_err());
    }
    assert_eq!(reg.generation(), 1);

    let partial = vec![
        pack("base", true, &[("core:gear", r, "ok_v2")]),
        pack("ext", true, &[("core:rod", r, "ERR:boom")]),
    ];
    let mut tx_f = Tx::plan(&reg, &old_sum, &o, &partial, allow).unwrap();
    assert_eq!(tx_f.plan_info().diffs[0].kind, PackChangeKind::Modified);
    assert!(matches!(
        tx_f.commit(&mut reg, &o, &partial, parse),
        Err(TxErr::DataPack(_))
    ));
    assert_eq!(
        (tx_f.state(), reg.generation(), reg.snapshot()),
        (TxSt::RolledBack, 1, &old_snap)
    );

    let fixed = vec![
        pack("base", true, &[("core:gear", r, "ok_v2")]),
        pack("ext", true, &[("core:rod", r, "ok_ext")]),
    ];
    let mut tx_ok = Tx::plan(&reg, &old_sum, &o, &fixed, allow).unwrap();
    assert_eq!(
        tx_ok
            .commit(&mut reg, &o, &fixed, parse)
            .unwrap()
            .generation,
        2
    );
}

#[test]
fn admin_codec_auth_boundaries_and_corrupt_frames() {
    assert!(AdminToken::new(&"a".repeat(MIN_ADMIN_TOKEN_LEN)).is_ok());
    assert!(AdminToken::new(&"z".repeat(MAX_ADMIN_TOKEN_LEN)).is_ok());
    let del_tok = format!("{}!\x7f", "a".repeat(MIN_ADMIN_TOKEN_LEN - 2));
    assert_eq!(AdminToken::new(&del_tok), Err(ErrK::InvalidToken));

    let secret = "ops_tok_contract_0123456789";
    let (tok, r_cat) = (AdminToken::new(secret).unwrap(), ResourceCategory::Recipes);
    let (p, empty, o) = (
        pack("base", true, &[("core:g", r_cat, "v1")]),
        SumMap::new(),
        ord(&["base"]),
    );
    let tx = Tx::plan(&Reg::new(FMT), &empty, &o, &[p], Pol::RejectConflicts).unwrap();
    let hex = tx.plan_info().summary_digest.to_hex();

    let message = format!("digest={hex}");
    let e2e = AdminRequest {
        request_id: 88,
        issued_tick: 4200,
        action: Act::Broadcast { message },
    };
    assert_eq!(auth(&tok, "", &e2e), Err(ErrK::Unauthorized));
    assert_eq!(auth(&tok, &secret[..20], &e2e), Err(ErrK::Unauthorized));
    assert_eq!(auth(&tok, secret, &e2e), Ok(()));
    assert_eq!(
        auth(&tok, secret, &dec_req(&enc_req(&e2e).unwrap()).unwrap()),
        Ok(())
    );

    let message = "m".repeat(MAX_BROADCAST_BYTES);
    let player_id = "p".repeat(MAX_PLAYER_ID_BYTES);
    let reason = "r".repeat(MAX_REASON_BYTES);
    let label = "b".repeat(MAX_BACKUP_LABEL_BYTES);
    let kick = Act::Kick { player_id, reason };
    for (id, tick, action) in [
        (u64::MAX, 0, Act::Broadcast { message }),
        (2, u64::MAX, kick),
        (3, 10, Act::TriggerBackup { label }),
    ] {
        let r = AdminRequest {
            request_id: id,
            issued_tick: tick,
            action,
        };
        let b1 = enc_req(&r).unwrap();
        assert_eq!(b1, enc_req(&r).unwrap());
        let d = dec_req(&b1).unwrap();
        assert_eq!((&d, enc_req(&d).unwrap()), (&r, b1));
    }

    let ban = req_f(1, 2, 5, &[sbytes(b"p1"), sbytes(b""), vec![2]].concat());
    let zero_v = req_f(1, 2, 3, &0u32.to_be_bytes());
    let ctrl_msg = req_f(1, 2, 2, &sbytes(b"a\nb"));
    assert_eq!(dec_req(&ban), Err(ErrK::CodecError("invalid duration tag")));
    assert_eq!(dec_req(&zero_v), Err(ErrK::InvalidVersion));
    assert_eq!(dec_req(&ctrl_msg), Err(ErrK::ControlChar("message")));

    assert!(dec_resp(&[]).is_err());
    let rf = |st, body: &[u8]| [&[VER][..], &9u64.to_be_bytes(), &[st], body].concat();
    let bad_st = Err(ErrK::CodecError("unknown response status"));
    let bad_ctrl = Err(ErrK::ControlChar("detail"));
    assert_eq!(dec_resp(&rf(99, &sbytes(b""))), bad_st);
    assert_eq!(dec_resp(&rf(1, &sbytes(b"a\x7fb"))), bad_ctrl);

    let detail = "d".repeat(MAX_DETAIL_BYTES);
    let max_resp = AdminResponse {
        request_id: 7,
        status: St::Ok,
        detail,
    };
    let mut rb = enc_resp(&max_resp).unwrap();
    assert_eq!(dec_resp(&rb).unwrap(), max_resp);
    rb.push(0x01);
    assert_eq!(dec_resp(&rb), Err(ErrK::CodecError("trailing bytes")));
}
