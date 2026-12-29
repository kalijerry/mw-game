//! 维度门限时加载票与受总配额封顶基础加载器测试。

use super::loader::{BaseChunkLoaders, BaseLoaderConfig};
use super::portal::{PortalTicketConfig, PORTAL_TICKET_OWNER};
use super::TicketHost;
use mw_coord::coord;
use mw_world::{BlockPos, ChunkPos};

#[test]
fn portal_tickets_renew_expire_and_enforce_sub_quota() {
    let mut host = TicketHost::default();
    let cfg = PortalTicketConfig {
        ttl_ms: 10_000,
        radius_h: 1,
        radius_v: 0,
        max_world_chunks: 18,
    };
    let a = ChunkPos::new(coord(100), coord(0), coord(100));
    let t1 = host.grant_portal_ticket(a, 1_000, cfg).unwrap().unwrap();
    assert_eq!(t1.owner, PORTAL_TICKET_OWNER);
    assert_eq!(t1.expires_at_ms, Some(11_000));
    assert_eq!(host.world_chunk_count(), 9);

    // 同中心再次穿过只续期不新增重复票据。
    let t2 = host.grant_portal_ticket(a, 5_000, cfg).unwrap().unwrap();
    assert_eq!(t2.id, t1.id);
    assert_eq!(t2.expires_at_ms, Some(15_000));
    assert_eq!(host.list().len(), 1);

    // 第二个门（9 块）恰好达到 18 块子配额。
    let b = ChunkPos::new(coord(200), coord(0), coord(200));
    assert!(host.grant_portal_ticket(b, 5_000, cfg).unwrap().is_some());
    assert_eq!(host.world_chunk_count(), 18);

    // 第三个门超过子配额，必须被拒绝且不扩张。
    let c = ChunkPos::new(coord(300), coord(0), coord(300));
    assert!(host.grant_portal_ticket(c, 5_000, cfg).unwrap().is_none());
    assert_eq!(host.world_chunk_count(), 18);

    // 到期按整数游戏毫秒精准回收，随后新门可重新申请。
    assert!(host.expire(14_999).is_empty());
    assert_eq!(host.expire(15_000).len(), 2);
    assert_eq!(host.world_chunk_count(), 0);
    assert!(host.grant_portal_ticket(c, 15_000, cfg).unwrap().is_some());
}

#[test]
fn base_chunk_loaders_enforce_quotas_and_round_trip_64bit_coords() {
    let mut tickets = TicketHost::default();
    let cfg = BaseLoaderConfig {
        radius_h: 1,
        radius_v: 0,
        max_world_chunks: 18,
        max_player_chunks: 9,
    };
    let mut loaders = BaseChunkLoaders::with_config(cfg);
    let far_p1 = BlockPos::new(coord(1) << 40, coord(64), -(coord(1) << 40));
    let e1 = loaders.place(far_p1, 10, 0, true, &mut tickets).unwrap();
    assert!(e1.ticket_id.is_some());
    assert_eq!(tickets.world_chunk_count(), 9);

    // 同一玩家再放第 2 台超出单玩家上限 9 块，拒绝且不留脏状态。
    let other_p1 = BlockPos::new(coord(500), coord(64), coord(500));
    assert!(loaders.place(other_p1, 10, 0, true, &mut tickets).is_err());
    assert_eq!(tickets.world_chunk_count(), 9);

    // 另一名玩家可占用剩余 9 块。
    let p2 = BlockPos::new(coord(900), coord(64), coord(900));
    assert!(loaders.place(p2, 20, 0, true, &mut tickets).is_ok());
    assert_eq!(tickets.world_chunk_count(), 18);

    // 第三名玩家超出世界子上限 18 块，拒绝。
    let p3 = BlockPos::new(coord(1_500), coord(64), coord(1_500));
    assert!(loaders.place(p3, 30, 0, true, &mut tickets).is_err());

    // 编解码往返保留 64 位坐标与关联票据编号。
    let bytes = loaders.encode();
    let restored = BaseChunkLoaders::decode(&bytes, cfg).unwrap();
    assert_eq!(restored, loaders);

    // 关闭与移除立即撤销加载票。
    loaders
        .set_active(far_p1, false, 100, &mut tickets)
        .unwrap();
    assert_eq!(tickets.world_chunk_count(), 9);
    loaders.remove(p2, &mut tickets);
    assert_eq!(tickets.world_chunk_count(), 0);
}
