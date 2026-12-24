//! 从 `traced_reflection` 拆出：`pixels`、`brightness`、`a_dark_floor_shows_no_sky_until_its_chunk_is_written` 等。

use super::*;

/// 画面的像素和每行多少字节。
pub(super) fn pixels(png: &[u8]) -> (Vec<u8>, usize) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .expect("PNG");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("像素");
    pixels.truncate(info.buffer_size());
    (pixels, info.line_size)
}

/// 画面平均有多亮，0 到 255。
pub(super) fn brightness(png: &[u8]) -> f64 {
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
