//! 后台生成完整高度场，旧请求失效时中止取样。
use super::*;

/// 远景里的一棵树。树干偏在哪边由位置定，免得一排排对齐。
fn shape(tree: Canopy, color: [u8; 3], [x, z]: [Coord; 2]) -> Tree {
    let mixed = (x.wrapping_mul(0x1f35_1f35) ^ z.wrapping_mul(0x5f35_6495)) >> 9;
    Tree {
        rise: tree.rise.clamp(1, 63) as u8,
        thick: tree.thick.clamp(1, 15) as u8,
        pointed: tree.pointed,
        nudge: [mixed & 1 == 1, mixed & 2 == 2],
        color,
    }
}

/// 后台线程：收中心点，算好一张远景发回来。发送端丢掉后自己退出。
pub(super) fn worker(
    terrain: Arc<FarTerrain>,
    colors: Arc<BlockColors>,
    skyline: Option<std::path::PathBuf>,
) -> Result<(Requests, Ready), String> {
    let (ask, asked) = channel::<Request>();
    let (done, ready) = sync_channel(1);
    std::thread::Builder::new()
        .name("horizon".into())
        .spawn(move || {
            // 取样图和生成器、颜色表、回传通道同寿命，换世界时一并丢弃。
            let mut city = skyline.and_then(|path| {
                city::City::open(&path, &colors)
                    .map_err(|e| eprintln!("城市远景不可用：{e}"))
                    .ok()
            });
            let mut sampler = Field::sampler();
            let mut saved = None;
            while let Ok(mut request) = asked.recv() {
                while let Ok(newer) = asked.try_recv() {
                    request = newer;
                }
                let (center, token, key, builds) = request;
                let expired = || token.strong_count() == 0;
                if expired() {
                    continue;
                }
                let origin = Field::origin_around(center);
                let cache = saved.get_or_insert_with(|| key.and_then(cache::Cache::open));
                if let Some(cache) = cache.as_mut() {
                    if !cache.recenter(origin, expired) {
                        continue;
                    }
                }
                let span = (REACH * 2.) as Coord;
                // 整平索引包含边缘外的小村，树冠查询只依赖当前格的世界坐标。
                let hamlets =
                    terrain.hamlet_clearings(origin, [origin[0] + span, origin[1] + span]);
                let window = city.as_mut().and_then(|reader| {
                    reader
                        .window(origin, expired)
                        .map_err(|e| eprintln!("城市远景读取失败：{e}"))
                        .ok()
                });
                let sample = |x, z| {
                    if let Some(cell) = window.as_ref().and_then(|w| w.sample(x, z)) {
                        return cell;
                    }
                    let paint = |name: &str, shade: u16| {
                        let color = colors.get(name).unwrap_or(FALLBACK_COLOR);
                        color.map(|v| (u16::from(v) * shade / 100) as u8)
                    };
                    // 小村的平地上没有树。
                    if let Some(y) = hamlets.ground_at(x, z) {
                        return Spot {
                            top: (y + 1) as f32,
                            color: paint("base:grass", 100),
                            water: None,
                            tree: None,
                        };
                    }
                    let size = Coord::from(CELL);
                    let tree = (!hamlets.touches(x, z, size))
                        .then(|| terrain.far_tree(x, z, size))
                        .flatten()
                        // 树叶贴图镂空，远看比平均色暗一些。
                        .map(|(tree, leaves)| shape(tree, paint(leaves, 92), [x, z]));
                    let (y, name) = terrain.column(x, z);
                    let water = name.ends_with("water").then(|| {
                        let (bed, name, tone) = terrain.under_water(x, z);
                        Bed {
                            depth: (y - bed).clamp(0, 255) as u8,
                            color: paint(name, 100),
                            tone,
                        }
                    });
                    // 水面比真的略低，和近处重叠的一圈由真水盖住。
                    let above = if water.is_some() { 0.7 } else { 1. };
                    Spot {
                        top: y as f32 + above,
                        color: paint(name, 100),
                        water,
                        tree,
                    }
                };
                let Some(mut field) = sampler.recenter_until(origin, expired, |x, z| {
                    let build = || sample(x, z);
                    match cache.as_ref() {
                        Some(cache) => cache.sample(x, z, build),
                        None => build(),
                    }
                }) else {
                    continue;
                };
                builds.field(&mut field);
                if !expired() && done.send((token, field)).is_err() {
                    break;
                }
                if let Some(cache) = cache {
                    cache.save();
                }
            }
        })
        .map_err(|e| format!("远景线程起不来：{e}"))?;
    Ok((
        Requests {
            send: ask,
            current: Arc::new(()),
            key: None,
            builds: Arc::default(),
        },
        ready,
    ))
}
