//! 阴影、云雾、水面和材质细节单独升降：只改自己那一项，恢复后逐像素相同，来回切换不涨显存。
//! 没有能离屏渲染的设备时自动跳过。设 `MW_SCENE_OUT=目录` 会把每张截图和各通道耗时留下来，
//! `MW_SCENE_SIZE=宽x高` 改画面大小。
use glam::Vec3;
use mw_graphics::caps::{Item, Level, Request};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::scene_quality::ITEMS;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use std::path::{Path, PathBuf};

mod world;

fn size() -> [u32; 2] {
    let asked = std::env::var("MW_SCENE_SIZE").ok();
    let parsed = asked.as_deref().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some([w.parse().ok()?, h.parse().ok()?])
    });
    parsed.unwrap_or([320, 180])
}

struct Bench {
    r: Renderer,
    tier: Tier,
    out: Option<PathBuf>,
}

impl Bench {
    /// 没有离屏设备时为 `None`。着色器编译失败会退回基础档，这里直接算失败。
    fn new(tier: Tier) -> Option<Self> {
        let mut r = match Renderer::offscreen(size(), false) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("跳过：{e}");
                return None;
            }
        };
        let pack = ShaderPack::builtin_for(tier);
        r.enable_voxels(&world::tiles(), &pack).unwrap();
        r.time_of_day = 0.42;
        let (v, device) = r.voxels().unwrap();
        assert_eq!((v.tier(), v.fallback()), (tier, None));
        v.upload(device, &world::chunks());
        let out = std::env::var_os("MW_SCENE_OUT").map(PathBuf::from);
        Some(Self { r, tier, out })
    }

    /// 换成请求的样子，回答有没有真的换。
    fn ask(&mut self, request: Request) -> bool {
        self.r.set_quality_request(Some(request));
        self.r.apply_scene_quality().unwrap()
    }

    fn shot(&mut self, name: &str) -> Vec<u8> {
        let kept = format!("mw-scene-{}-{:?}-{name}.png", std::process::id(), self.tier);
        let path = match &self.out {
            Some(dir) => dir.join(format!("{:?}-{name}.png", self.tier)),
            None => std::env::temp_dir().join(kept),
        };
        let eye = Vec3::new(14., 13., -4.);
        let frame = Frame {
            eye: eye.into(),
            forward: (Vec3::new(26., 7., 24.) - eye).normalize(),
            up: Vec3::Y,
            seconds: 1.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        // 多画几帧，让倒影和波纹稳下来。
        for _ in 0..3 {
            let ctx = egui::Context::default();
            let output = ctx.run_ui(Default::default(), |_| {});
            self.r.draw(&frame, &ctx, output, Some(&path)).unwrap();
        }
        let pixels = read(&path);
        if self.out.is_none() {
            let _ = std::fs::remove_file(path);
        } else {
            self.note(name);
        }
        pixels
    }

    /// 打出这一次的资源规格和各通道耗时。
    fn note(&mut self, name: &str) {
        let scene = self.r.voxels().unwrap().0.scene();
        let (detail, shadow) = (scene.detail(), scene.shadow_map());
        let used = self.r.gpu_memory().map(|m| m.used >> 20);
        println!(
            "{:?} {name}: 阴影图 {shadow:?} 云图 1/{} 倒影 {} 显存 {used:?} MiB",
            self.tier, detail.cloud_shrink, detail.planar
        );
        let passes = self.r.gpu_passes().iter();
        let row: Vec<_> = passes.map(|p| format!("{} {:.1}", p.name, p.ms)).collect();
        println!("  {}", row.join(" · "));
    }

    fn redraws(&self) -> u64 {
        self.r.voxel_stats().unwrap().shadow_redraws
    }

    fn memory(&mut self) -> Option<u64> {
        self.r.wait_idle().unwrap();
        self.r.gpu_memory().map(|m| m.used)
    }
}

fn read(path: &Path) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).unwrap();
    data
}

#[test]
fn each_item_moves_alone_comes_back_and_leaks_nothing() {
    // 每换一次要重编管线。平时只在高档切低，留截图时高和最高两档都跑，也切高。
    let full = std::env::var_os("MW_SCENE_OUT").is_some();
    let tiers: &[Tier] = if full {
        &[Tier::High, Tier::Top]
    } else {
        &[Tier::High]
    };
    for tier in tiers {
        let Some(b) = Bench::new(*tier) else {
            return;
        };
        check(b, full);
    }
}

fn check(mut b: Bench, full: bool) {
    let plain = Request::preset(b.tier);
    let first = b.shot("preset");
    assert!(!b.ask(plain), "没有覆盖时不换任何东西");
    for item in ITEMS {
        let own = plain.level(item);
        let raised = Some(Level::Top).filter(|top| full && *top != own);
        for level in std::iter::once(Level::Low).chain(raised) {
            assert!(b.ask(plain.with(item, level)));
            let name = format!("{}-{}", item.key(), level.key());
            assert!(b.shot(&name) != first, "{name} 看不出变化");
            let report = b.r.quality_report();
            for one in ITEMS {
                let want = if one == item { level } else { plain.level(one) };
                assert_eq!(report.get(one).used, Some(want), "{name} {one:?}");
            }
            let reflection = report.get(Item::VoxelReflection);
            assert_eq!(reflection.effective, plain.level(Item::VoxelReflection));
        }
    }
    let off = ITEMS.into_iter().fold(plain, |r, i| r.with(i, Level::Off));
    let mut seen = Vec::new();
    for _ in 0..2 {
        b.ask(off);
        b.shot("all-off");
        let report = b.r.quality_report();
        for item in ITEMS {
            let r = report.get(item);
            assert_eq!((r.used, r.reason), (Some(Level::Off), None), "{item:?}");
        }
        let low = b.memory();
        b.ask(plain);
        assert!(b.shot("restored") == first, "恢复后要逐像素相同");
        seen.push(low.zip(b.memory()));
    }
    println!("关、开之后的显存：{seen:?}");
    if let [Some((_, before)), Some((low, back))] = seen[..] {
        // 分配器对齐会差几个字节。
        assert!(back.abs_diff(before) < 64 << 10, "来回切换不能一直涨");
        assert!(low < back, "关掉要还掉显存");
    }
}

/// 轻量画法：阴影、云、水面各自关、低、中都能画，换了看得出来，恢复后逐像素相同。
#[test]
fn lite_items_switch_on_low_and_medium() {
    for tier in [Tier::Low, Tier::Medium] {
        let Some(mut b) = Bench::new(tier) else {
            return;
        };
        let plain = Request::preset(tier);
        let first = b.shot("preset");
        assert!(!b.ask(plain), "没有覆盖时不换任何东西");
        for item in [Item::Shadows, Item::CloudsFog, Item::Water] {
            let own = plain.level(item);
            for level in [Level::Off, Level::Low, Level::Medium] {
                if level == own {
                    continue;
                }
                let before = b.memory();
                assert!(b.ask(plain.with(item, level)));
                let name = format!("{}-{}", item.key(), level.key());
                assert!(b.shot(&name) != first, "{tier:?} {name} 看不出变化");
                let report = b.r.quality_report();
                assert_eq!(report.get(item).used, Some(level), "{tier:?} {name}");
                if level == Level::Off {
                    // 阴影图和云图还掉了；没有阴影时太阳怎么动都不再重画阴影图。
                    if item != Item::Water {
                        let less = before.zip(b.memory()).is_none_or(|(a, b)| b < a);
                        assert!(less, "{tier:?} {name} 没还显存");
                    }
                    if item == Item::Shadows {
                        let drawn = b.redraws();
                        b.r.time_of_day = 0.3;
                        b.shot("later");
                        assert!(b.redraws() <= drawn + 1, "关掉阴影还在画");
                        b.r.time_of_day = 0.42;
                    }
                }
                assert!(b.ask(plain));
                assert!(b.shot("restored") == first, "{tier:?} {name} 没还原");
            }
        }
        let report = b.r.quality_report();
        let material = report.get(Item::MaterialDetail);
        assert_eq!(material.effective, Level::Off);
        assert!(material.reason.is_some());
        // 开光晕时场景写线性亮度，水面换一条路读它。
        let off = plain.with(Item::Water, Level::Off);
        b.r.set_glow(true).unwrap();
        let glowing = b.shot("glow");
        b.ask(off);
        assert!(b.shot("glow-dry") != glowing);
    }
}
