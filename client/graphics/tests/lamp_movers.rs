//! 灯影里会动的东西：掉落物和玩家、生物、机器部件挡得住灯，走开后不留痕迹，没动时不重画。
//! 投射体尽量只投影子不露面，画面里的变化就全是影子。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::caps::{Item, Level};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::herd::{CreatureFrame, Herd};
use mw_scene::voxel::creature::{CreatureBook, CreatureSkin};
use mw_scene::voxel::lamps::Lamp;
use mw_scene::voxel::parts::{PartFrame, PartInstance, PartRun};
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};

const LAMP: [f32; 3] = [7.5, 6.5, 7.5];

fn quad(part: &mut MeshPart, corners: [[f32; 3]; 4], normal: u8) {
    let base = part.vertices.len() as u32;
    for pos in corners {
        part.vertices.push(ChunkVertex {
            pos,
            normal,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 150,
            sky_light: 0,
            ao: 0,
            flags: 0,
        });
    }
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// 中心在 `at` 的水平方板，`half` 是半边长。
fn plate([x, y, z]: [f32; 3], half: f32) -> MeshPart {
    let mut part = MeshPart::default();
    let (a, b, c, d) = (x - half, z - half, x + half, z + half);
    quad(&mut part, [[a, y, b], [a, y, d], [c, y, d], [c, y, b]], 2);
    part
}

/// 把 `at` 整个包住的立方体外壳。
fn shell([x, y, z]: [f32; 3], h: f32) -> MeshPart {
    let mut part = MeshPart::default();
    for axis in 0..3 {
        for side in [-h, h] {
            let corner = |u: f32, v: f32| {
                let mut p = [x, y, z];
                p[axis] += side;
                p[(axis + 1) % 3] += u;
                p[(axis + 2) % 3] += v;
                p
            };
            let ring = [corner(-h, -h), corner(-h, h), corner(h, h), corner(h, -h)];
            quad(&mut part, ring, (axis * 2) as u8);
        }
    }
    part
}

fn mesh(revision: u64, opaque: MeshPart, lamps: Vec<Lamp>) -> ChunkMesh {
    ChunkMesh {
        key: [0; 3],
        revision,
        opaque,
        lamps,
        ..Default::default()
    }
}

/// 夜里的地面和上方一盏灯。
fn land(r: &mut Renderer, revision: u64, extra: Option<[f32; 3]>) {
    let mut ground = plate([8., 1., 8.], 8.);
    if let Some(at) = extra {
        let more = plate(at, 0.7);
        let base = ground.vertices.len() as u32;
        ground.vertices.extend(more.vertices);
        ground.indices.extend(more.indices.iter().map(|i| i + base));
    }
    let lamp = Lamp {
        panel: [0; 2],
        at: LAMP,
        color: [255; 3],
        level: 14,
        side: [0; 3],
    };
    let (v, device) = r.voxels().expect("区块");
    v.upload(device, &[mesh(revision, ground, vec![lamp])]);
}

fn renderer(tier: Tier) -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], false).ok()?;
    r.enable_voxels(&TileSet::placeholder(9), &ShaderPack::builtin_for(tier))
        .expect("着色器包");
    assert_eq!(r.voxels().expect("区块").0.tier(), tier);
    r.time_of_day = 0.;
    land(&mut r, 1, None);
    Some(r)
}

fn shot(r: &mut Renderer) -> Vec<u8> {
    let frame = Frame {
        up: Vec3::Y,
        eye: Vec3::new(8., 10., -5.).into(),
        forward: Vec3::new(0., -0.7, 0.8).normalize(),
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mw-lamp-movers-{}-{n}.png", std::process::id()));
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut data).expect("PNG");
    let _ = std::fs::remove_file(path);
    data
}

fn darker(before: &[u8], after: &[u8]) -> usize {
    let sum = |p: &[u8]| p[..3].iter().map(|&v| i32::from(v)).sum::<i32>();
    let pairs = before.chunks_exact(4).zip(after.chunks_exact(4));
    pairs.filter(|(a, b)| sum(a) > sum(b) + 60).count()
}

fn faces(r: &mut Renderer) -> u32 {
    r.voxels().expect("区块").0.lamp_mover_faces()
}

fn switch(r: &mut Renderer, on: bool) {
    let level = if on { Level::Top } else { Level::Off };
    r.set_quality_request(Some(r.quality_request().with(Item::ActorShadows, level)));
}

/// 灯和地面之间一块只投影子的板，在 `x` 处。
fn model(r: &mut Renderer, revision: u64, at: [f32; 3]) {
    let (v, device) = r.voxels().expect("区块");
    v.set_unseen(device, &[mesh(revision, plate(at, 0.7), vec![])]);
}

#[test]
fn a_model_shades_the_floor_until_it_leaves() {
    let Some(mut r) = renderer(Tier::Top) else {
        return;
    };
    let never = shot(&mut r);
    assert_eq!(faces(&mut r), 0);
    model(&mut r, 1, [7.5, 4., 7.5]);
    let there = shot(&mut r);
    assert!(faces(&mut r) > 0);
    assert!(darker(&never, &there) > 200, "地面上没有影子");
    // 没动：不重画，影子还在。
    model(&mut r, 2, [7.5, 4., 7.5]);
    assert_eq!(shot(&mut r), there);
    assert_eq!(faces(&mut r), 0, "没动也重画了");
    switch(&mut r, false);
    assert_eq!(shot(&mut r), never, "关掉以后还留着影子");
    switch(&mut r, true);
    assert_eq!(shot(&mut r), there);
    // 静止区块重画过，影子仍在；板撤掉后也不该带进静止图。
    land(&mut r, 2, Some([3., 3., 7.]));
    let rebuilt = shot(&mut r);
    model(&mut r, 3, [11., 4., 7.5]);
    assert_ne!(shot(&mut r), rebuilt, "挪了位置影子没跟着走");
    let (v, device) = r.voxels().expect("区块");
    v.set_unseen(device, &[]);
    let gone = shot(&mut r);
    assert!(faces(&mut r) > 0);
    shot(&mut r);
    assert_eq!(faces(&mut r), 0);
    land(&mut r, 3, None);
    assert_eq!(shot(&mut r), never, "走开后留了残影");
    assert_ne!(gone, never);
}

#[test]
fn lower_tiers_leave_movers_out_unless_asked() {
    let Some(mut r) = renderer(Tier::Medium) else {
        return;
    };
    let never = shot(&mut r);
    model(&mut r, 1, [7.5, 4., 7.5]);
    let preset = shot(&mut r);
    assert_eq!(faces(&mut r), 0);
    assert_eq!(darker(&never, &preset), 0);
    switch(&mut r, true);
    let asked = shot(&mut r);
    assert!(faces(&mut r) > 0);
    assert!(darker(&never, &asked) > 200, "地面上没有影子");
    switch(&mut r, false);
    assert_eq!(shot(&mut r), preset);
}

/// 只投影子的一个机器部件。
fn part(r: &mut Renderer, shape: MeshPart, at: [f64; 3]) {
    let (v, device) = r.voxels().expect("区块");
    v.set_part_shapes(device, &[shape]);
    let row = |k: usize| std::array::from_fn(|j| f64::from(u8::from(j == k)));
    let mut rows: [[f64; 4]; 3] = std::array::from_fn(row);
    for k in 0..3 {
        rows[k][3] = at[k];
    }
    let frame = PartFrame {
        instances: vec![PartInstance {
            rows,
            light: [0; 2],
        }],
        runs: vec![PartRun {
            shape: 0,
            first: 0,
            hidden: 1,
            casts: 1,
            count: 1,
        }],
        order: 1,
    };
    v.set_parts(device, &frame);
}

#[test]
fn a_machine_part_casts_but_never_smothers_its_own_lamp() {
    let Some(mut r) = renderer(Tier::Top) else {
        return;
    };
    let never = shot(&mut r);
    part(&mut r, plate([0.; 3], 0.7), [7.5, 4., 7.5]);
    assert!(darker(&never, &shot(&mut r)) > 200, "部件没有投下影子");
    shot(&mut r);
    assert_eq!(faces(&mut r), 0, "停着的部件不该重画");
    part(&mut r, shell([0.; 3], 1.), LAMP.map(f64::from));
    assert_eq!(shot(&mut r), never, "灯被包着自己的部件闷住了");
}

#[test]
fn a_creature_shades_the_floor_until_it_leaves() {
    let Some(mut r) = renderer(Tier::Top) else {
        return;
    };
    let never = shot(&mut r);
    let book = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/models/creatures.json"
    );
    let (book, _) = CreatureBook::parse(&std::fs::read_to_string(book).expect("造型表"));
    let kind_name = "base:fauna_elephant";
    let species = book.species_of(kind_name).expect("种类");
    let draw = ActorDraw {
        actor: ActorRenderInstance {
            id: 1,
            kind_name: kind_name.to_owned(),
            pos: [7.5, 2., 7.5],
            yaw: 0.,
            tilt: [0.; 2],
            half_width: 0.5,
            height: 1.,
        },
        tile: 0,
        eye_tile: 0,
        skin: None,
        creature: Some(CreatureSkin {
            species,
            tiles: [1; 6],
            down: false,
            model: book.get(species),
        }),
        arrow: None,
        tip: Tip::default(),
        anim: Default::default(),
        block_light: 150,
        sky_light: 0,
        hurt: 0.,
    };
    let (mut herd, mut frame) = (Herd::default(), CreatureFrame::default());
    let rest = herd.pose(std::slice::from_ref(&draw), None, &[], 1, &mut frame);
    assert!(rest.is_empty());
    let (v, device) = r.voxels().expect("区块");
    v.set_creatures(device, &herd, &frame);
    let with = shot(&mut r);
    switch(&mut r, false);
    let without = shot(&mut r);
    // 两张里生物本身一样，差别只在地上的影子。
    assert!(darker(&without, &with) > 100, "生物没有投下影子");
    switch(&mut r, true);
    assert_eq!(shot(&mut r), with);
    r.voxels().expect("区块").0.clear_creatures();
    assert_eq!(shot(&mut r), never, "走开后留了残影");
}
