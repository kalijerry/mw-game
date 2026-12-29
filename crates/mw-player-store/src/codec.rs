//! 玩家分片的版本化小端编码。版本 8 起仅保存一份统一背包（`inv`）；
//! 读入旧版版本 1..=7（含 `survival` 与 `creative` 两份）时交由 `codec_legacy` 迁移，
//! **以生存那份为准**，创造那份放不下/多余物品丢弃。服内物品号、网络身份和权限都不写入。

use crate::{armor_wire, bound_wire, grid_wire, inventory, Mode, PlayerState, Respawn};
use mw_coord::Coord;
use mw_items::{BoundChest, ItemRegistry, PlayerProgress};
use mw_save::{Reader, Writer};
use mw_session::PlayerId;

pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
pub(super) const MAX_DIET: usize = 64 * 1024;
pub(super) const MAX_STATS: usize = 512 * 1024;
pub(super) const MAX_ADVANCEMENTS: usize = 256 * 1024;
/// 主维度标识，版本 1 的分片没有维度字段时读作它。
pub(crate) const MAIN_DIMENSION: &str = "base:overworld";
const MAX_DIM_NAME: usize = 128;
/// 记住位置的维度数上限。
pub(crate) const MAX_AT: usize = 64;
/// 单份统一背包的分片版本号。
pub(crate) const CURRENT_VERSION: u32 = 9;
/// 这个版本起只存一份统一背包，更早的双背包分片走迁移。
const SINGLE_INV_VERSION: u32 = 8;

pub(super) fn validate(state: &PlayerState) -> Result<(), String> {
    let valid = |pos: [f64; 3]| {
        pos.into_iter()
            .all(|v| (Coord::MIN as f64..=Coord::MAX as f64).contains(&v))
    };
    if !valid(state.position)
        || !state.yaw.is_finite()
        || !state.pitch.is_finite()
        || state.pitch.abs() > std::f32::consts::FRAC_PI_2
        || state.respawn.as_ref().is_some_and(|r| !valid(r.position))
    {
        return Err("玩家位姿或重生点无效".into());
    }
    if state.diet.len() > MAX_DIET {
        return Err("玩家饮食记录超限".into());
    }
    if state.stats.len() > MAX_STATS {
        return Err("玩家统计账本超限".into());
    }
    if state.advancements.len() > MAX_ADVANCEMENTS {
        return Err("玩家进度账本超限".into());
    }
    if state.dimension.is_empty()
        || state.dimension.len() > MAX_DIM_NAME
        || state.dimension.chars().any(char::is_control)
    {
        return Err("玩家所在维度标识无效".into());
    }
    let sorted = state.at.windows(2).all(|w| w[0].0 < w[1].0);
    if state.at.len() > MAX_AT
        || !sorted
        || state.at.iter().any(|(name, pos)| {
            name.is_empty()
                || name.len() > MAX_DIM_NAME
                || name.chars().any(char::is_control)
                || !valid(*pos)
        })
    {
        return Err("玩家各维度的上次位置无效".into());
    }
    Ok(())
}

fn write_pos(w: &mut Writer, pos: [f64; 3]) {
    for v in pos {
        w.u64(v.to_bits());
    }
}

pub(super) fn read_pos(r: &mut Reader<'_>) -> Result<[f64; 3], String> {
    Ok([r.u64()?, r.u64()?, r.u64()?].map(f64::from_bits))
}

pub(crate) fn encode(
    reg: &ItemRegistry,
    generation: u64,
    state: &PlayerState,
) -> Result<Vec<u8>, String> {
    validate(state)?;
    let mut out = Writer::new();
    out.str("MWPL")
        .u32(CURRENT_VERSION)
        .u64(generation)
        .u64(state.player.0)
        .u64(state.revision);
    write_pos(&mut out, state.position);
    out.u32(state.yaw.to_bits()).u32(state.pitch.to_bits());
    if let Some(respawn) = &state.respawn {
        out.u8(if respawn.bed.is_some() { 2 } else { 1 });
        write_pos(&mut out, respawn.position);
        if let Some(bed) = respawn.bed {
            out.coords(bed);
        }
    } else {
        out.u8(0);
    }
    out.u32(state.health).u32(state.air_ms).bytes(&state.diet);
    out.u8(match state.mode {
        Mode::Survival => 0,
        Mode::Creative => 1,
        Mode::Adventure => 2,
        Mode::Spectator => 3,
    });
    // 先逐项约束可变长物品数据，再对含固定槽位头的整份快照计费。
    let mut remaining = MAX_BYTES;
    inventory::write(&mut out, reg, &state.inv, &mut remaining)?;
    out.str(&state.dimension);
    out.u32(state.at.len() as u32);
    for (name, pos) in &state.at {
        out.str(name);
        write_pos(&mut out, *pos);
    }
    if grid_wire::is_empty(&state.inv) {
        out.u8(0);
    } else {
        out.u8(1);
        grid_wire::write(&mut out, reg, &state.inv, &mut remaining)?;
    }
    if armor_wire::is_empty(&state.inv) {
        out.u8(0);
    } else {
        out.u8(1);
        armor_wire::write(&mut out, reg, &state.inv, &mut remaining)?;
    }
    if state.progress.is_default() {
        out.u8(0);
    } else {
        let p = state.progress;
        out.u8(1).u64(p.xp).u64(p.total_xp_earned).u64(p.ench_nonce);
    }
    out.u64(state.journal_rev.unwrap_or(state.revision))
        .bytes(&state.stats)
        .bytes(&state.advancements);
    if bound_wire::is_empty(&state.bound_chest) {
        out.u8(0);
    } else {
        out.u8(1);
        bound_wire::write(&mut out, reg, &state.bound_chest, &mut remaining)?;
    }
    let bytes = out.finish();
    if bytes.len() > MAX_BYTES {
        return Err("玩家分片过大".into());
    }
    Ok(bytes)
}

pub(crate) fn decode(
    reg: &ItemRegistry,
    generation: u64,
    bytes: &[u8],
) -> Result<PlayerState, String> {
    let mut r = Reader::new(bytes);
    if bytes.len() > MAX_BYTES || r.str()? != "MWPL" {
        return Err("玩家分片长度、格式或世界代不符".into());
    }
    let version = r.u32()?;
    if !matches!(version, 1..=CURRENT_VERSION) || r.u64()? != generation {
        return Err("玩家分片长度、格式或世界代不符".into());
    }
    let player = PlayerId(r.u64()?);
    let revision = r.u64()?;
    let position = read_pos(&mut r)?;
    let yaw = f32::from_bits(r.u32()?);
    let pitch = f32::from_bits(r.u32()?);
    let respawn = match r.u8()? {
        0 => None,
        tag @ (1 | 2) => Some(Respawn {
            position: read_pos(&mut r)?,
            bed: if tag == 2 { Some(r.coords()?) } else { None },
        }),
        _ => return Err("玩家重生点类型无效".into()),
    };
    let health = r.u32()?;
    let air_ms = r.u32()?;
    let diet = r.bytes()?.to_owned();
    if diet.len() > MAX_DIET {
        return Err("玩家饮食记录超限".into());
    }
    let mode = match r.u8()? {
        0 => Mode::Survival,
        1 => Mode::Creative,
        2 => Mode::Adventure,
        3 => Mode::Spectator,
        _ => return Err("玩家模式无效".into()),
    };
    if version < SINGLE_INV_VERSION {
        return super::codec_legacy::decode_legacy(
            &mut r, reg, version, player, revision, position, yaw, pitch, respawn, health, air_ms,
            diet, mode,
        );
    }
    let mut inv = inventory::read(&mut r, reg)?;
    let dimension = r.str()?.to_owned();
    let n = r.u32()? as usize;
    if n > MAX_AT {
        return Err("玩家各维度的上次位置超限".into());
    }
    let mut at = Vec::with_capacity(n.min(8));
    for _ in 0..n {
        let name = r.str()?.to_owned();
        at.push((name, read_pos(&mut r)?));
    }
    match r.u8()? {
        0 => {}
        1 => grid_wire::read(&mut r, reg, &mut inv)?,
        _ => return Err("合成格标记无效".into()),
    }
    match r.u8()? {
        0 => {}
        1 => armor_wire::read(&mut r, reg, &mut inv)?,
        _ => return Err("护甲标记无效".into()),
    }
    let progress = match r.u8()? {
        0 => PlayerProgress::default(),
        1 => PlayerProgress {
            xp: r.u64()?,
            total_xp_earned: r.u64()?,
            ench_nonce: r.u64()?,
        },
        _ => return Err("进度标记无效".into()),
    };
    let jr = r.u64()?;
    if jr == 0 || jr > revision {
        return Err("玩家日志修订无效".into());
    }
    let stats = r.bytes()?;
    if stats.len() > MAX_STATS {
        return Err("玩家统计账本超限".into());
    }
    let advancements = r.bytes()?;
    if advancements.len() > MAX_ADVANCEMENTS {
        return Err("玩家进度账本超限".into());
    }
    let mut bound_chest = BoundChest::default();
    if version >= 9 {
        match r.u8()? {
            0 => {}
            1 => bound_wire::read(&mut r, reg, &mut bound_chest)?,
            _ => return Err("个人绑定箱标记无效".into()),
        }
    }
    if !r.is_empty() {
        return Err("玩家分片含多余字节".into());
    }
    let state = PlayerState {
        player,
        revision,
        position,
        yaw,
        pitch,
        respawn,
        mode,
        inv,
        health,
        air_ms,
        diet,
        dimension,
        at,
        progress,
        stats: stats.to_owned(),
        advancements: advancements.to_owned(),
        journal_rev: (jr != revision).then_some(jr),
        bound_chest,
    };
    validate(&state)?;
    Ok(state)
}
