//! 光滑的地面要映出画面外的方块。没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::grid::{
    cell, links, LampLook, LampPart, Material, ShapeBox, Tracing, CELLS, LAMP_ONLY, LEAFY, SHAPED,
};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::glow::Glow;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::sync::atomic::{AtomicU32, Ordering};

// 贴图槽位：地面、挡在画面上方之外的方块、全透明的方块、黑方块。
const FLOOR: u8 = 1;
const WALL: u8 = 2;
const HOLES: u8 = 3;
const BLACK: u8 = 4;

/// 地面的光滑度，0 到 255；磨砂的要把射线散开。
const POLISHED: u8 = 235;
const BRUSHED: u8 = 175;

fn tiles(smooth: u8) -> TileSet {
    let mut set = TileSet::placeholder(5);
    let texels = (set.size * set.size) as usize;
    set.layers[usize::from(WALL)] = [255, 20, 0, 255].repeat(texels);
    set.layers[usize::from(HOLES)] = [255, 20, 0, 0].repeat(texels);
    set.layers[usize::from(BLACK)] = [0, 0, 0, 255].repeat(texels);
    let map = [smooth, 255, 0, 128].repeat(texels);
    let metal = Surface::new(Some(map), 1, 1, Glow::default());
    set.surfaces = vec![Surface::default(), metal];
    set
}

/// 高 1 的一块光滑地面，`sky_light` 是照到它的天光。
fn floor(sky_light: u8) -> ChunkMesh {
    let corners = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)];
    let vertex = |(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        tile: FLOOR.into(),
        sky_light,
        u: 0,
        v: 0,
        block_light: 0,
        ao: 0,
        flags: 0,
    };
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: MeshPart {
            vertices: corners.map(vertex).to_vec(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn renderer(sky_light: u8) -> Option<Renderer> {
    paved(sky_light, POLISHED)
}

fn paved(sky_light: u8, smooth: u8) -> Option<Renderer> {
    let mut r = Renderer::offscreen([240, 160], false).ok()?;
    r.enable_voxels(&tiles(smooth), &ShaderPack::builtin_top())
        .expect("着色器包");
    r.time_of_day = 0.42;
    let (v, device) = r.voxels().expect("区块");
    assert_eq!(v.tier(), Tier::Top);
    v.upload(device, &[floor(sky_light)]);
    Some(r)
}

/// 网格里只放一道横梁，画面本身看不见它。`flags` 是格编码里的标志位。
fn beam(r: &mut Renderer, tile: u8, flags: u32) {
    let block = Material {
        tiles: [tile.into(); 6],
        ..Default::default()
    };
    beam_of(r, block, flags);
}

/// 只占格子中间一小块的灯。
fn small_lamp(glow: bool) -> Material {
    let part = LampPart {
        min: [8; 3],
        max: [24; 3],
        glow,
    };
    Material {
        emission: 14,
        lamp: Some(LampLook {
            parts: [Some(part), None],
            color: [255, 220, 160],
        }),
        ..Default::default()
    }
}

fn beam_of(r: &mut Renderer, block: Material, flags: u32) {
    let mut grid = r.grid_writer().expect("最高档要网格");
    grid.set_materials(vec![Material::default(), block]);
    let mut cells = [cell(0, 15, 0); CELLS];
    for (x, y) in (0..16).flat_map(|x| (8..13).map(move |y| (x, y))) {
        cells[x + 14 * 16 + y * 256] = cell(1, 0, 0) | flags;
    }
    grid.set([0; 3], &cells);
}

fn shot(r: &mut Renderer) -> Vec<u8> {
    // 几个测试同时跑，各存各的。
    static SHOTS: AtomicU32 = AtomicU32::new(0);
    let shot = SHOTS.fetch_add(1, Ordering::Relaxed);
    let name = format!("mw-traced-{}-{shot}.png", std::process::id());
    let path = std::env::temp_dir().join(name);
    let frame = Frame {
        eye: Vec3::new(8., 4., 0.).into(),
        forward: Vec3::new(0., -0.7, 0.7),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 50.,
        far: 0.,
    };
    for _ in 0..3 {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    }
    let data = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    data
}

#[test]
fn a_shiny_floor_shows_blocks_outside_the_picture() {
    let Some(mut r) = renderer(255) else { return };
    r.set_tracing(Tracing::OFF);
    assert!(r.grid_writer().is_none(), "不找倒影就不占网格的显存");
    let plain = shot(&mut r);
    r.set_tracing(Tracing::default());
    beam(&mut r, WALL, 0);
    assert!(plain != shot(&mut r), "画面外的方块没有倒影");
    // 贴图全透明，射线直接穿过去。
    beam(&mut r, HOLES, LEAFY);
    let through = shot(&mut r);
    let mut lamp = |glow| {
        beam_of(&mut r, small_lamp(glow), LAMP_ONLY);
        shot(&mut r)
    };
    let (lit, dark) = (lamp(true), lamp(false));
    assert!(through != lit, "小灯没有倒影");
    assert!(lit != dark, "灯座和灯芯一样亮");
    beam(&mut r, WALL, LEAFY);
    assert!(through != shot(&mut r), "树叶没有倒影");
}

/// 半块高的横梁，另有一截朝 +Y 的臂，连上了才有。
#[test]
fn reflections_show_the_real_shape_and_only_linked_arms() {
    let Some(mut r) = renderer(255) else { return };
    let part = |min, max, arm| ShapeBox {
        min,
        max,
        tiles: [WALL.into(); 6],
        arm,
    };
    let shape = vec![
        part([0; 3], [32, 16, 32], None),
        part([12, 16, 12], [20, 32, 20], Some(2)),
    ];
    let mut shaped = |shape: &[ShapeBox], mask| {
        let block = Material {
            shape: Some(0),
            ..Default::default()
        };
        let mut grid = r.grid_writer().expect("最高档要网格");
        grid.set_shaped_materials(vec![Material::default(), block], vec![shape.to_vec()]);
        let mut cells = [cell(0, 15, 0); CELLS];
        for (x, y) in (0..16).flat_map(|x| (8..13).map(move |y| (x, y))) {
            cells[x + 14 * 16 + y * 256] = cell(1, 15, 0) | SHAPED | links(mask);
        }
        grid.set([0; 3], &cells);
        shot(&mut r)
    };
    let empty = shaped(&[], 0);
    let half = shaped(&shape, 0);
    let other = shaped(&shape, 1 << 3);
    let linked = shaped(&shape, 1 << 2);
    let whole = shaped(&[part([0; 3], [32; 3], None)], 0);
    assert!(empty != half, "盒子没有倒影");
    assert!(half != whole, "半块当成了整格");
    assert!(half == other, "没连上的臂也画了出来");
    assert!(half != linked, "连上的臂没有画出来");
}

/// 画面的像素和每行多少字节。
fn pixels(png: &[u8]) -> (Vec<u8>, usize) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .expect("PNG");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("像素");
    pixels.truncate(info.buffer_size());
    (pixels, info.line_size)
}

/// 画面平均有多亮，0 到 255。
fn brightness(png: &[u8]) -> f64 {
    let (used, _) = pixels(png);
    used.iter().map(|&v| f64::from(v)).sum::<f64>() / used.len() as f64
}

#[test]
fn a_dark_floor_shows_no_sky_until_its_chunk_is_written() {
    let Some(mut r) = renderer(0) else { return };
    r.set_tracing(Tracing::OFF);
    let plain = brightness(&shot(&mut r));
    r.set_tracing(Tracing::default());
    r.grid_writer().expect("网格").expect([0; 3]);
    let waiting = brightness(&shot(&mut r));
    let air = [cell(0, 0, 0); CELLS];
    r.grid_writer().expect("网格").set([0; 3], &air);
    let open = brightness(&shot(&mut r));
    // 改过的区块在等新内容时，旧内容接着用。
    r.grid_writer().expect("网格").expect([0; 3]);
    let again = brightness(&shot(&mut r));
    let all = [plain, waiting, open, again];
    assert!(open > plain + 8., "写进来是空的，就该映出天空：{all:?}");
    // 雾也读这份网格，所以不会分毫不差。
    let near = (waiting - plain).abs() < (open - plain) * 0.1;
    assert!(near, "还没写进来的区块被当成了露天：{all:?}");
    let kept = (again - open).abs() < 0.5;
    assert!(kept, "已有内容的区块被当成了没写：{all:?}");
}

#[test]
fn new_tiles_start_a_new_grid() {
    let Some(mut r) = renderer(255) else { return };
    let was = r.grid_writer().expect("网格").serial();
    r.enable_voxels(&tiles(POLISHED), &ShaderPack::builtin_top())
        .expect("着色器包");
    let now = r.grid_writer().expect("网格").serial();
    assert!(was != now, "换了贴图，材质表里的层号要重写");
}

/// 没有时域累积时，2×2 个像素合用一组射线：同一组里几乎一样亮，颗粒只剩组与组之间的那点差别。
#[test]
fn neighbours_share_scattered_rays_without_history() {
    let Some(mut r) = paved(255, BRUSHED) else {
        return;
    };
    beam(&mut r, WALL, 0);
    let (used, line) = pixels(&shot(&mut r));
    let bytes = line / 240;
    // 横向相邻两个像素差多少：从偶数列起是同一组，从奇数列起跨了组。
    let apart = |first: usize| {
        let rows = used.chunks_exact(line);
        let pairs = rows.flat_map(|row| {
            let columns = (first..238).step_by(2);
            columns.map(|x| row[x * bytes].abs_diff(row[(x + 1) * bytes]))
        });
        pairs.map(f64::from).sum::<f64>()
    };
    let (within, across) = (apart(0), apart(1));
    assert!(across > 0., "没有倒影可比");
    // 画面本身的渐变和输出抖动两边都有，所以组内不是零：平均后约 0.58 倍，不平均约 1.1 倍。
    assert!(within < across * 0.75, "组内 {within}，组间 {across}");
}

/// 磨砂金属正对着黑方块的那片不能压成黑块。
#[test]
fn brushed_metal_facing_a_black_block_is_not_black() {
    let Some(mut r) = paved(255, BRUSHED) else {
        return;
    };
    beam(&mut r, BLACK, 0);
    let (used, _) = pixels(&shot(&mut r));
    let mut all: Vec<_> = used
        .chunks_exact(used.len() / (240 * 160))
        .map(|p| p[1])
        .collect();
    all.sort_unstable();
    let (dark, bright) = (all[all.len() / 50], all[all.len() * 49 / 50]);
    assert!(
        f64::from(dark) > f64::from(bright) * 0.15,
        "最暗 {dark}，最亮 {bright}"
    );
}
