//! 便携无线终端分档与绑定测试：校验绑定、距离/维度权限分档、常驻协作、去重与存档往返。

use std::collections::{BTreeMap, BTreeSet};

use mw_coord::Coord;
use mw_vault::access::{Acl, Perm};
use mw_vault::card::{Amount, Card, CardBook, CardKind};
use mw_vault::engine::Engine;
use mw_vault::job::State;
use mw_vault::media::{Medium, Store};
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::processor::Processor;
use mw_vault::vault::Vault;
use mw_vault::wireless::{AccessPoint, Area, CrossDimRelay, BPS_SCALE};
use mw_vault::wireless_config::{cell_chunk, TerminalTier, WirelessRules};
use mw_vault::wireless_terminal::{TerminalCtx, TerminalError, WirelessTerminal};
use mw_world::load_tickets::{LoadTickets, TicketSource};

const INGOT: u32 = 1;

fn ap(net: u32, area: Area, at: [Coord; 3], boosters: u8, online: bool) -> AccessPoint {
    AccessPoint {
        net,
        area,
        at,
        boosters,
        online,
    }
}

fn tickets_with(area: Area, at: [Coord; 3]) -> BTreeMap<Area, LoadTickets> {
    let mut t = LoadTickets::default();
    t.add(TicketSource::Internal, 0, cell_chunk(at), 1, 1, None, 0)
        .unwrap();
    BTreeMap::from([(area, t)])
}

fn vault_with(items: &[(u32, u64)]) -> Vault {
    let mut v = Vault::new();
    let mut disk = Store::disk(Medium::Item, 2).unwrap();
    for &(k, n) in items {
        disk.insert(k, n);
    }
    v.add_disk(1, disk);
    v
}

#[test]
fn terminal_binding_validation_and_tier_distance_dimension_gates() {
    let rules = WirelessRules::default();
    let mut acl = Acl::new(1);
    acl.set(1, 2, Perm::VIEW.or(Perm::EXTRACT));
    let pts = [ap(1, 0, [0, 64, 0], 4, true)];
    let empty_tickets: BTreeMap<Area, LoadTickets> = BTreeMap::new();
    let base_tickets = tickets_with(0, [0, 64, 0]);
    let mut wt = WirelessTerminal::new(TerminalTier::Local, rules);

    let ctx_home = |holder, area, pos| TerminalCtx {
        holder,
        area,
        pos,
        acl: &acl,
        points: &pts,
        relays: &[],
        residency: &base_tickets,
        rules,
    };
    assert_eq!(
        wt.open(&ctx_home(1, 0, [0, 64, 0])),
        Err(TerminalError::Unbound)
    );
    assert_eq!(
        wt.bind_core(1, 0, [0, 64, 0], 99, &acl, &pts),
        Err(TerminalError::Permission)
    );
    assert_eq!(
        wt.bind_core(1, 0, [200, 64, 0], 1, &acl, &pts),
        Err(TerminalError::CoreOffline)
    );
    wt.bind_core(1, 0, [0, 64, 0], 1, &acl, &pts).unwrap();

    // Local 档：16 格内可用，17 格及跨维均拒绝。
    assert!(wt.open(&ctx_home(1, 0, [16, 64, 0])).is_ok());
    assert_eq!(
        wt.open(&ctx_home(1, 0, [17, 64, 0])),
        Err(TerminalError::OutOfRange)
    );
    assert_eq!(
        wt.open(&ctx_home(1, 2, [0, 64, 0])),
        Err(TerminalError::CrossDimLocked)
    );

    // Base 档：随接入点增程至 48 格，仍禁跨维；降档调用被忽略。
    wt.upgrade_tier(TerminalTier::Base);
    wt.upgrade_tier(TerminalTier::Local);
    assert_eq!(wt.tier(), TerminalTier::Base);
    assert!(wt.open(&ctx_home(1, 0, [48, 64, 0])).is_ok());
    assert_eq!(
        wt.open(&ctx_home(1, 0, [49, 64, 0])),
        Err(TerminalError::OutOfRange)
    );
    assert_eq!(
        wt.open(&ctx_home(1, 2, [50_000, 64, -50_000])),
        Err(TerminalError::CrossDimLocked)
    );

    // CrossDim 档：核心未常驻时拒绝；常驻后跨维可用且按直连损耗计费。
    wt.upgrade_tier(TerminalTier::CrossDim);
    let unloaded_ctx = TerminalCtx {
        holder: 1,
        area: 2,
        pos: [50_000, 64, -50_000],
        acl: &acl,
        points: &pts,
        relays: &[],
        residency: &empty_tickets,
        rules,
    };
    assert_eq!(wt.open(&unloaded_ctx), Err(TerminalError::CoreUnloaded));
    let mut stock = vault_with(&[(INGOT, 20)]);
    let before = wt.battery();
    let q = wt
        .query(
            10,
            100,
            &ctx_home(1, 2, [50_000, 64, -50_000]),
            &stock,
            Medium::Item,
            INGOT,
        )
        .unwrap();
    assert_eq!(q, 20);
    // 直连 cross_dim_loss_bps = 5000 => op_cost 2 * 1.5 = 3。
    assert_eq!(before - wt.battery(), 3);
    assert_eq!(
        wt.query(
            10,
            100,
            &ctx_home(1, 2, [50_000, 64, -50_000]),
            &stock,
            Medium::Item,
            INGOT
        ),
        Ok(20)
    );
    assert_eq!(before - wt.battery(), 3);
    assert_eq!(
        wt.query(
            10,
            101,
            &ctx_home(1, 2, [50_000, 64, -50_000]),
            &stock,
            Medium::Item,
            INGOT
        ),
        Err(TerminalError::Mismatch)
    );
    assert_eq!(
        wt.put(
            11,
            110,
            &ctx_home(2, 2, [50_000, 64, -50_000]),
            &mut stock,
            Medium::Item,
            INGOT,
            1
        ),
        Err(TerminalError::Permission)
    );
    let raw = wt.encode();
    let dec = WirelessTerminal::decode(&raw).unwrap();
    assert_eq!(dec.battery(), wt.battery());
    assert_eq!(dec.tier(), TerminalTier::CrossDim);
    assert!(WirelessTerminal::decode(&[0xFF]).is_err());

    // 配对跨维中继覆盖时采用较低损耗。
    let xrelays = [
        CrossDimRelay {
            net: 1,
            from_area: 0,
            to_area: 2,
            from_at: [0, 64, 0],
            to_at: [50_000, 64, -50_000],
            boosters: 0,
            loss_bps: 1_000,
            authorized: BTreeSet::from([1]),
            online: true,
        },
        CrossDimRelay {
            net: 1,
            from_area: 2,
            to_area: 0,
            from_at: [50_000, 64, -50_000],
            to_at: [0, 64, 0],
            boosters: 0,
            loss_bps: 1_000,
            authorized: BTreeSet::from([1]),
            online: true,
        },
    ];
    let access = wt
        .check_access(
            &TerminalCtx {
                holder: 1,
                area: 2,
                pos: [50_000, 64, -50_000],
                acl: &acl,
                points: &pts,
                relays: &xrelays,
                residency: &base_tickets,
                rules,
            },
            Perm::CRAFT,
        )
        .unwrap();
    assert!(access.via_relay && access.loss_bps == 1_000 && access.loss_bps < BPS_SCALE);
}

#[test]
fn cross_dim_order_and_retrieval() {
    const GEAR: u32 = 2;
    let rules = WirelessRules::default();
    let tickets = tickets_with(0, [0, 64, 0]);
    let mut book = CardBook::new();
    book.add(Card {
        id: 1,
        kind: CardKind::Assembly,
        priority: 0,
        inputs: vec![Amount::item(INGOT, 2)],
        outputs: vec![Amount::item(GEAR, 1)],
        duration_ms: 1_000,
        machine: None,
        maybe: vec![],
    });
    let mut eng = Engine::new(book);
    let mut stock = vault_with(&[(INGOT, 10)]);
    let acl = Acl::new(1);
    let pts = [ap(1, 0, [0, 64, 0], 0, true)];
    let mut wt = WirelessTerminal::new(TerminalTier::CrossDim, rules);
    wt.bind_core(1, 0, [0, 64, 0], 1, &acl, &pts).unwrap();
    let ctx = TerminalCtx {
        holder: 1,
        area: 2,
        pos: [10_000, 64, -10_000],
        acl: &acl,
        points: &pts,
        relays: &[],
        residency: &tickets,
        rules,
    };
    let job = wt
        .submit_order(
            77,
            770,
            &ctx,
            &mut eng,
            &mut stock,
            &[Request {
                medium: Medium::Item,
                key: GEAR,
                qty: 3,
            }],
            &FirstMaker,
            Processor::from_tiers(&[1], &[1]),
        )
        .unwrap();
    assert_eq!(stock.total(Medium::Item, INGOT), 4);
    eng.advance(3_000, &mut stock);
    assert_eq!(eng.job(job).unwrap().state, State::Done);
    assert_eq!(
        wt.take(78, 780, &ctx, &mut stock, Medium::Item, GEAR, 3),
        Ok(3)
    );
    assert_eq!(stock.total(Medium::Item, GEAR), 0);
}
