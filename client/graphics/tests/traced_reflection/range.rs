//! 只在远距体素中摆墙，主画面没有这道墙的三角形。
use super::*;
use mw_graphics::caps::{Item, Level};
use pixels_ops::pixels;

fn wall(r: &mut Renderer, insert: bool) -> mw_graphics::grid::UploadStats {
    let mut grid = r.grid_writer().unwrap();
    let cells = [cell(1, 15, 0); CELLS];
    grid.batch(|grid| {
        for x in -2..=2 {
            for y in 4..=10 {
                let key = [x, y, 10];
                if insert {
                    grid.set_distant(key, &cells);
                } else {
                    grid.remove(key);
                }
            }
        }
    })
    .1
}

#[test]
fn distant_grid_changes_the_reflection_and_unload_removes_it() {
    let Some(mut r) = paved(255, 255) else { return };
    r.set_quality_request(Some(
        r.quality_request().with(Item::VoxelRange, Level::Cinema),
    ));
    let limit = r
        .voxels()
        .unwrap()
        .1
        .limits()
        .max_storage_buffer_binding_size;
    let mut grid = r.grid_writer().unwrap();
    let range = grid.range();
    if limit >= 128 << 20 {
        assert_eq!((range.fine, range.outer), ([16; 3], 64));
    }
    if range.outer < 32 {
        return;
    }
    grid.set_materials(vec![
        Material::default(),
        Material {
            albedo: [255, 20, 0],
            emission: 15,
            tiles: [WALL.into(); 6],
            ..Default::default()
        },
    ]);
    let open = pixels(&shot(&mut r)).0;
    let first = wall(&mut r, true);
    assert!(first.bytes <= 35 * (192 + 32));
    assert_eq!(wall(&mut r, true).writes, 0);
    let seen = pixels(&shot(&mut r)).0;
    let changed = |before: &[u8], after: &[u8]| {
        before
            .iter()
            .zip(after)
            .filter(|(a, b)| a.abs_diff(**b) > 16)
            .count()
    };
    let effect = changed(&open, &seen);
    assert!(effect > 100, "远墙对倒影影响太小 {effect}");
    // 细节尚未写入时仍能读到粗砖。交接后释放细节，粗砖仍在。
    let change = |r: &mut Renderer, ready: bool| {
        let mut grid = r.grid_writer().unwrap();
        let cells = [cell(1, 15, 0); CELLS];
        grid.batch(|grid| {
            for x in -2..=2 {
                for y in 4..=10 {
                    let key = [x, y, 10];
                    if ready {
                        grid.set(key, &cells);
                        grid.release_fine(key);
                    } else {
                        grid.expect(key);
                    }
                }
            }
        });
    };
    change(&mut r, false);
    assert!(
        changed(&seen, &pixels(&shot(&mut r)).0) < effect / 2,
        "近景重填时遮挡消失"
    );
    change(&mut r, true);
    assert!(
        changed(&seen, &pixels(&shot(&mut r)).0) < effect / 2,
        "释放近景后遮挡消失"
    );
    wall(&mut r, false);
    let cleared = pixels(&shot(&mut r)).0;
    assert!(changed(&open, &cleared) < effect / 2, "卸载后仍有旧遮挡");
    let reload = wall(&mut r, true);
    assert!(reload.bytes <= 35 * 32, "重填只需恢复槽位记录");
    assert!(changed(&seen, &pixels(&shot(&mut r)).0) < effect / 2);
}
