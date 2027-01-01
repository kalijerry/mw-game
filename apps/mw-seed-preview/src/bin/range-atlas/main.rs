//! 山海大陆的本地预览只读取世界生成器，不启动客户端，不访问存档。
mod options;
mod paint;
mod png;
mod report;

use mw_world::{Coord, Registry};
use mw_worldgen::{climate::Biome, mountains::Mountains, Palette, WorldGen};
use options::Options;
use std::{fs, process::ExitCode};

#[derive(Clone, Copy, PartialEq)]
enum Water {
    Dry,
    Sea,
    River,
    Lake,
}

struct Sample {
    bed: Coord,
    water: Water,
    biome: Biome,
    snow: bool,
    ice: bool,
    vegetation: u8,
}

fn draw(opt: &Options, map: &Mountains, palette: &Palette) -> std::io::Result<()> {
    let atlas = map.atlas();
    let nodes = atlas.drainage(opt.x, opt.z);
    let mut report = report::Stats::inspect(&nodes, map.sea);
    // 先取一小片连续区域再换列，避免短大陆和大步长组合逐行重复淘汰格网。
    let tile = (1024 / opt.step) as usize;
    let mut cells: Vec<Option<Sample>> = (0..opt.side * opt.side).map(|_| None).collect();
    let mut visit = |i: usize| {
        let (x, z) = opt.point(i);
        let c = atlas.column(x, z);
        let surface = map.sample(x, z);
        let water = match c.water {
            None => Water::Dry,
            Some(_) if c.lake => Water::Lake,
            Some(_) if c.river => Water::River,
            Some(_) => Water::Sea,
        };
        let sample = Sample {
            bed: c.bed,
            water,
            biome: surface.biome,
            snow: surface.cover == palette.snow,
            vegetation: surface.vegetation,
            ice: surface.cover == palette.decor.ice,
        };
        report.measure(&sample, atlas, x, z);
        cells[i] = Some(sample);
    };
    for top in (0..opt.side).step_by(tile) {
        for left in (0..opt.side).step_by(tile) {
            for row in top..(top + tile).min(opt.side) {
                for col in left..(left + tile).min(opt.side) {
                    visit(row * opt.side + col);
                }
            }
        }
    }
    let cells: Vec<_> = cells
        .into_iter()
        .map(|v| v.expect("图幅内已采样"))
        .collect();
    fs::create_dir_all(&opt.out)?;
    for (layer, file, _) in paint::LAYERS {
        let writer = fs::File::create(opt.out.join(file))?;
        png::write(writer, opt.side, |i| paint::pixel(opt, &cells, layer, i))?;
    }
    fs::write(opt.out.join("definition.json"), opt.def.encode())?;
    report.export(opt)
}

fn run() -> Result<(), String> {
    let Some(opt) = Options::parse()? else {
        return Ok(());
    };
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry)?.with_loose_layers(&mut registry)?;
    let world = WorldGen::mountains(opt.seed, palette.clone(), &opt.def)?;
    let map = world.height.mountains().expect("山海大陆");
    draw(&opt, map, &palette).map_err(|e| format!("导出 {} 失败，{e}", opt.out.display()))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
