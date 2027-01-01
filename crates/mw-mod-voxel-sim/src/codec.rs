//! 状态域 `base:voxel_sim` v1 的编码。
//!
//! 布局（小端）：`u64 现时毫秒`、`u64 流体步数`、`u64 下落步数`；
//! `u32 流体条数`＋各条 `u64 到期流体刻, i32 x, i32 y, i32 z`，按（到期刻, x, y, z）严格升序；
//! `u32 重力条数`＋各条 `i32 x, i32 y, i32 z`，再是同样格式的支撑条目，均按（y, x, z）严格升序。
//! 有待灌的水时末尾再接一段，见 `flood.rs`；没有则不写。
//! 坐标按 `mw_coord` 的格式写：默认是 `i32`，开 `wide` 是 64 位。
//! 欠时不单独存：流体欠时为现时毫秒减 50 倍流体步数，下落欠时同理。

use crate::cave_sim_codec::CAVE_TAG;
use crate::cells::Pos;
use crate::composter::COMPOSTER_TAG;
use crate::fall::{key_of, pos_of};
use crate::flood::Flood;
use crate::leaves_codec::{LEAVES_TAG, PLACED_TAG};
use crate::random_tick::RANDOM_TICK_TAG;
use crate::waiting::Waiting;
use crate::{PhysicsState, FALL_STEP_MS, FLUID_STEP_MS};
use mw_runtime::{Reader, Writer};

/// 状态域版本号。
pub const STATE_VERSION: u32 = 1;

fn put(w: &mut Writer, p: Pos) {
    w.coords(p);
}

fn get(r: &mut Reader) -> Result<Pos, String> {
    r.coords()
}

/// 编码为 v1 字节，同一状态编码结果相同。
pub fn encode_v1(s: &PhysicsState) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(s.now_ms).u64(s.fluid_steps).u64(s.fall_steps);
    w.u32(s.fluid.due.len() as u32);
    for (t, p) in &s.fluid.due {
        w.u64(*t);
        put(&mut w, *p);
    }
    for set in [&s.fall.gravity, &s.fall.support] {
        let keys = set.sorted();
        w.u32(keys.len() as u32);
        for k in keys {
            put(&mut w, pos_of(k));
        }
    }
    s.flood.encode(&mut w);
    s.leaves.encode(&mut w);
    s.cave.encode(&mut w);
    s.random.encode(&mut w);
    s.composters.encode(&mut w);
    if let Some(state) = &s.structural {
        state.encode(&mut w);
    }
    w.finish()
}

fn read_keys(r: &mut Reader) -> Result<Waiting, String> {
    let n = r.u32()?;
    let mut out = Waiting::default();
    let mut prev = None;
    for _ in 0..n {
        let k = key_of(get(r)?);
        if prev.is_some_and(|q| q >= k) {
            return Err("待查格未严格升序".into());
        }
        prev = Some(k);
        out.insert(k);
    }
    Ok(out)
}

/// 从 v1 字节还原。步数超过现时毫秒、顺序不严格、多余字节都返回说明。
pub fn decode_v1(bytes: &[u8]) -> Result<PhysicsState, String> {
    let mut r = Reader::new(bytes);
    let mut s = PhysicsState {
        now_ms: r.u64()?,
        fluid_steps: r.u64()?,
        fall_steps: r.u64()?,
        ..PhysicsState::default()
    };
    if s.fluid_steps > s.now_ms / FLUID_STEP_MS || s.fall_steps > s.now_ms / FALL_STEP_MS {
        return Err("物理步数超过现时毫秒".into());
    }
    let n = r.u32()?;
    let mut prev = None;
    for _ in 0..n {
        let entry = (r.u64()?, get(&mut r)?);
        if prev.is_some_and(|q| q >= entry) {
            return Err("流体待更新项未严格升序".into());
        }
        prev = Some(entry);
        s.fluid.due.insert(entry);
    }
    s.fall.gravity = read_keys(&mut r)?;
    s.fall.support = read_keys(&mut r)?;
    // 灌水段在前（首字节是流体类别），后面是树叶、随机刻与堆肥桶的可选段。
    let mut first = true;
    let mut seen_random = false;
    let mut seen_composter = false;
    while !r.is_empty() {
        let tag = r.u8()?;
        match tag {
            LEAVES_TAG | PLACED_TAG => s.leaves.decode_section(tag, &mut r)?,
            CAVE_TAG => s.cave.decode_section(&mut r)?,
            RANDOM_TICK_TAG if !seen_random => {
                seen_random = true;
                s.random.decode_section(&mut r)?;
            }
            COMPOSTER_TAG if !seen_composter => {
                seen_composter = true;
                s.composters.decode_section(&mut r)?;
            }
            crate::structural::TAG if s.structural.is_none() => {
                s.structural = Some(crate::structural::Structural::decode(&mut r)?);
            }
            _ if first => s.flood = Flood::decode_with_kind(tag, &mut r)?,
            _ => return Err("物理存档存在多余字节".into()),
        }
        first = false;
    }
    Ok(s)
}
