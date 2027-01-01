//! 分图和原有合图同目录共存。验证实际装包、缩放、材质图和法线图。
use mw_graphics::voxel::{
    pack_load::{load_dir, load_sized, PackStack},
    surface::mips,
};
use std::{fs, path::Path};

fn png(path: &Path, name: &str, pixel: [u8; 4]) {
    let path = path.join(format!("{name}.png"));
    let mut make = png::Encoder::new(fs::File::create(path).unwrap(), 16, 16);
    make.set_color(png::ColorType::Rgba);
    make.set_depth(png::BitDepth::Eight);
    make.write_header()
        .unwrap()
        .write_image_data(&pixel.repeat(256))
        .unwrap();
}

#[test]
fn physical_maps_follow_owner_and_replace_only_their_channels() {
    let dir = std::env::temp_dir().join(format!("mw-material-channels-{}", std::process::id()));
    let folder = dir.join("textures/block");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        dir.join("pack.json"),
        r#"{"format_version":1,"name":"矿石","id":"ore","tile_size":16}"#,
    )
    .unwrap();
    png(&folder, "ore", [170, 180, 190, 255]);
    png(&folder, "ore_m", [11, 42, 0, 231]);
    png(&folder, "ore_normal", [203, 128, 230, 255]);
    png(&folder, "ore_roughness", [83, 0, 0, 255]);
    png(&folder, "ore_metallic", [202, 0, 0, 255]);
    png(&folder, "ore_height", [0, 0, 0, 255]);
    png(&folder, "ore_emissive", [255, 0, 0, 255]);

    png(&folder, "iron_rail", [170, 180, 190, 255]);
    png(&folder, "iron_rail_m", [11, 42, 9, 231]);
    png(&folder, "iron_rail_roughness", [33, 0, 0, 255]);
    let stack = PackStack::new(vec![load_dir(&dir).unwrap()]);
    let names = [(0, "ore".to_owned()), (1, "iron_rail".to_owned())];
    let (set, log) = stack.build_tiles_named(&[], &names, (0., 0.));
    assert!(log.is_empty());
    assert_eq!(&set.surfaces[1].map[..4], &[222, 42, 9, 231]);
    let s = &set.surfaces[0];
    assert_eq!(&s.map[..4], &[172, 202, 255, 1]);
    let m = mips(s, &[255; 256], 16);
    assert_eq!(&m.material[0][..4], &[83, 202, 32, 1]);
    assert!(m.detail[0][0] > 196);
    assert_eq!(m.detail[0][1], 128);
    assert_eq!(m.detail.last().unwrap()[0], m.detail[0][0]);

    let upper = dir.join("sizes/32/textures/block");
    fs::create_dir_all(&upper).unwrap();
    png(&upper, "ore", [200, 210, 220, 255]);
    let over = PackStack::new(vec![load_sized(&dir, 32).unwrap()]);
    let (set, _) = over.build_tiles_named(&[], &names, (0., 0.));
    assert!(set.surfaces[0].normals.is_empty());
    assert!(set.surfaces[0].map.is_empty());
    fs::remove_dir_all(dir).unwrap();
}
