//! 从 `spawn` 拆出：`check_candidate`、`find_spawn`、`find_spawn_with` 等。

use super::*;

pub fn check_candidate(
    wg: &WorldGen,
    index: usize,
    c: (i64, i64),
    p: &SpawnPreset,
) -> Result<Spawn, Reject> {
    let patches = flat_patches(wg, c, p);
    if patches.is_empty() {
        return Err(Reject::NoFlatPatch);
    }
    let mut cache = Cache {
        wg,
        chunks: HashMap::new(),
    };
    let mut spot = None;
    'outer: for (bx, bz) in patches.iter().take(8) {
        let mid = (bx + p.patch / 2, bz + p.patch / 2);
        let mut cells: Vec<(i64, i64)> = (0..p.patch)
            .flat_map(|z| (0..p.patch).map(move |x| (bx + x, bz + z)))
            .collect();
        cells.sort_by_key(|(x, z)| ((x - mid.0).pow(2) + (z - mid.1).pow(2), *z, *x));
        for (x, z) in cells {
            let y = wg.height.surface(wg.seed, x, z);
            if cache.standable(x, y, z) {
                spot = Some((x, y + 1, z));
                break 'outer;
            }
        }
    }
    let (x, y, z) = spot.ok_or(Reject::NoStandableCell)?;
    let near = |r: i64, px: i64, pz: i64| (px - x).pow(2) + (pz - z).pow(2) <= r * r;
    let r = p.water_radius;
    let water = (z - r..=z + r).any(|pz| {
        (x - r..=x + r).any(|px| near(r, px, pz) && wg.height.surface(wg.seed, px, pz) < SEA_LEVEL)
    });
    if !water {
        return Err(Reject::NoWater);
    }
    let r = p.outcrop_radius;
    let outcrop = wg
        .deposits
        .anchors_in(
            wg.seed,
            &*wg.height,
            x - r - 4,
            z - r - 4,
            x + r + 4,
            z + r + 4,
        )
        .iter()
        .any(|d| {
            d.columns(wg.seed, &*wg.height, wg.deposits.kinds())
                .iter()
                .any(|(ox, oz)| near(r, *ox, *oz))
        });
    if !outcrop {
        return Err(Reject::NoOutcrop);
    }
    Ok(Spawn {
        index,
        candidate: c,
        x,
        y,
        z,
    })
}

pub fn find_spawn(wg: &WorldGen, preset: &SpawnPreset) -> Result<Spawn, SpawnFailure> {
    find_spawn_with(wg, preset, Ok)
}

/// 候选通过三项检查后，再交给 `extra` 追加检查（如保底）。
/// 串行检查，兼容入口；并行请用 [`find_spawn_with_dispatch`]。
pub fn find_spawn_with<T: Send>(
    wg: &WorldGen,
    preset: &SpawnPreset,
    extra: impl Fn(Spawn) -> Result<T, Reject> + Sync,
) -> Result<T, SpawnFailure> {
    find_spawn_with_dispatch(wg, preset, 1, &SerialDispatch, extra)
}

/// 按批通过宿主派发器检查候选，返回序号最小的通过者。
pub fn find_spawn_with_dispatch<T: Send>(
    wg: &WorldGen,
    preset: &SpawnPreset,
    batch_size: usize,
    dispatch: &impl WorkDispatch,
    extra: impl Fn(Spawn) -> Result<T, Reject> + Sync,
) -> Result<T, SpawnFailure> {
    // 落在宜居生态里的候选先查，其余按原顺序兜底；序号仍是原候选序号。
    let mut list: Vec<(usize, (i64, i64))> = candidates(preset).into_iter().enumerate().collect();
    list.sort_by_key(|(_, c)| !wg.climate.biome(wg.seed, c.0, c.1).habitable());
    let step = batch_size.max(1);
    let mut reasons = Vec::new();
    for batch in list.chunks(step) {
        struct Slot<U> {
            idx: usize,
            c: (i64, i64),
            out: Option<Result<U, Reject>>,
        }
        let mut slots: Vec<Slot<T>> = batch
            .iter()
            .map(|&(idx, c)| Slot { idx, c, out: None })
            .collect();
        dispatch.for_each(&mut slots, |slot| {
            slot.out = Some(check_candidate(wg, slot.idx, slot.c, preset).and_then(&extra));
        });
        for slot in slots {
            match slot.out.expect("每个候选都已检查") {
                Ok(s) => return Ok(s),
                Err(e) => reasons.push((slot.idx, e)),
            }
        }
    }
    Err(SpawnFailure {
        candidates: list.len(),
        reasons,
    })
}
