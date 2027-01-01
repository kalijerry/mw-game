//! 使用桌面端真实的后台取样、页表复用和磁盘缓存。测试中不建立图形设备或实体区块。

#[path = "../src/far_view/cache.rs"]
mod cache;
#[path = "../src/far_view/cache_codec.rs"]
mod cache_codec;
#[path = "../src/far_view/cache_disk.rs"]
mod cache_disk;
#[path = "../src/far_view/stream.rs"]
mod stream;
#[path = "../src/far_view/tiles.rs"]
mod tiles;

use mw_horizon::{orbit::View, Cell};
use mw_network::authority::datapack::discover;
use mw_play::FarTerrain;
use mw_world::Coord;
use std::sync::Arc;
use std::time::{Duration, Instant};

// 仅替换用户存储根目录。
mod storage {
    use std::path::PathBuf;
    pub(super) static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    pub(crate) fn directory() -> Result<PathBuf, String> {
        Ok(ROOT.get().unwrap().clone())
    }
}

fn terrain(delta: Coord) -> Arc<FarTerrain> {
    let root = tempfile::tempdir().unwrap();
    let mut definition = discover(&root.path().join("packs")).unwrap().remove(0);
    definition.sea += delta;
    Arc::new(FarTerrain::mountains(42, 1, &definition).unwrap())
}

#[test]
fn switching_profiles_does_not_reuse_previous_sea_floor() {
    let root = tempfile::tempdir().unwrap();
    storage::ROOT.set(root.path().to_owned()).unwrap();
    let read = |far: &FarTerrain, miss: bool| {
        let key = cache_disk::Key::new((42, 1, false), 99).with_definition(far.definition_digest());
        let mut cells = cache::Cache::open(key).unwrap();
        assert!(cells.recenter([-2048, -2048], || false));
        let rebuilt = std::cell::Cell::new(false);
        let cell = cells.sample(-1638, 2, || {
            rebuilt.set(true);
            Cell {
                top: far.column(-1638, 2).0 as f32,
                color: [0; 3],
                tree: None,
                water: None,
            }
        });
        assert_eq!(rebuilt.get(), miss);
        assert_eq!(cell.top, far.sea() as f32);
        cells.save();
    };
    let first = terrain(0);
    let other = terrain(3);
    read(&first, true);
    read(&first, false);
    read(&other, true);
    read(&other, false);
    read(&first, false);
}

fn frame(stream: &mut stream::Stream, center: [Coord; 2], height: f32) {
    let view = View {
        center,
        height: tiles::projected_height(height),
        forward: [0., -1., 0.],
        size: if std::env::var_os("MW_CONTINENT_BENCH").is_some() {
            [1280, 720]
        } else {
            [160, 90]
        },
        fov_y: 70_f32.to_radians(),
        pixels: 2.,
    };
    let mut times = Vec::new();
    let start = Instant::now();
    let mut uploads = 0;
    let visible = loop {
        let mut pending = None;
        let now = Instant::now();
        assert!(stream.update(view, &mut pending, false));
        times.push(now.elapsed());
        if let Some(p) = pending {
            assert!(p.tiles.len() <= 128);
            uploads += p.tiles.len();
            if p.links.iter().all(|link| link & 65535 != 0) {
                break p.links.len();
            }
        }
        assert!(start.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(2));
    };
    times.sort_unstable();
    let p99 = times[(times.len() - 1) * 99 / 100];
    eprintln!("机位 {center:?} 海拔差 {height} 帧提交 P99 {p99:?} 后台交付 {:?} 驻留命中 {}/{} 上传 {} 张",
        start.elapsed(),visible-uploads,visible,uploads);
    assert!(visible <= tiles::LIMIT);
}

// 下降到低地后改用近地滑窗。高度场中心对应四格片中心，最后逐格对齐落脚点。
fn landing(far: &FarTerrain) {
    use mw_horizon::{Bed, Field, SIZE};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let samples = AtomicUsize::new(0);
    let started = Instant::now();
    let mut sampler = Field::sampler();
    let sample = |x, z| {
        samples.fetch_add(1, Ordering::Relaxed);
        let c = far.land_sample(x, z, 1).unwrap();
        Cell {
            top: c.level as f32 + if c.water { 0.7 } else { 1.0 },
            color: [0; 3],
            tree: None,
            water: c.water.then(|| Bed {
                depth: (c.level - c.bed).min(255) as u8,
                color: [0; 3],
                tone: 0,
            }),
        }
    };
    let origin = Field::origin_around([0, 0]);
    let field = sampler.recenter(origin, sample);
    let ground = far.column(2, 2).0;
    assert!(ground < 180);
    let center = SIZE / 2 * (SIZE + 1);
    assert_eq!(field.ground[center][0], ((ground + 1 + 512) * 32) as u16);
    assert_eq!(samples.load(Ordering::Relaxed), SIZE * SIZE);
    eprintln!(
        "低空 y=180 生成近地高度场 {:?}，落脚高度 {}",
        started.elapsed(),
        ground + 1
    );
    drop(field);
    samples.store(0, Ordering::Relaxed);
    let moved = Field::origin_around([4, 0]);
    assert!(sampler.recenter_until(moved, || true, sample).is_none());
    let start = Instant::now();
    let _field = sampler.recenter(moved, sample);
    assert_eq!(samples.load(Ordering::Relaxed), SIZE);
    eprintln!(
        "移一列 {:?}，缓存复用 {}/{}",
        start.elapsed(),
        SIZE * (SIZE - 1),
        SIZE * SIZE
    );
}

#[test]
fn fly_across_the_sea_descend_and_reopen_with_new_definition() {
    let old = terrain(0);
    let mut stream = stream::Stream::start(old.clone()).unwrap();
    for (center, h) in [
        ([1188, 966], 100_000.),
        ([-1638, 0], 32_000.),
        ([-7039, -609], 8192.),
        ([-7039, -609], 4096.),
    ] {
        frame(&mut stream, center, h);
    }
    drop(stream);
    for step in [64, 16, 8, 1] {
        let c = old.land_sample(-7039, -609, step).unwrap();
        assert_eq!(c.cover, "base:snow");
        if step == 1 {
            assert_eq!(c.level, old.column(-7039, -609).0);
        }
    }
    landing(&old);
    assert!(old.cached_regions() <= 16);
    let next = terrain(3);
    let mut stream = stream::Stream::start(next.clone()).unwrap();
    frame(&mut stream, [-7039, -609], 4096.);
    assert_eq!(next.column(-7039, -609).0, old.column(-7039, -609).0 + 3);
}
