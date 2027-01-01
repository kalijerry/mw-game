//! 中心大陆用完整的流向图判定断流。窗口内岸线检查总是查询一步之内的真实相邻格。
use super::{paint, Biome, Coord, Options, Sample, Water};
use mw_worldgen::massif::{Atlas, FlowNode};
use std::{collections::BTreeMap, fs, io};

const SIDE: usize = 97;
const CROSS: [(Coord, Coord); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Default)]
pub struct Stats {
    peak: Option<(Coord, Coord, Coord)>,
    ocean: usize,
    rivers: usize,
    lakes: usize,
    snow: usize,
    ice: usize,
    edges: usize,
    broken: usize,
    lonely: usize,
    banks: usize,
    leaks: usize,
    curtains: usize,
    biomes: BTreeMap<Biome, usize>,
    vegetation: u64,
}

impl Stats {
    pub fn inspect(nodes: &[FlowNode], sea: Coord) -> Self {
        let mut r = Self::default();
        for (i, n) in nodes.iter().enumerate() {
            if n.spill <= sea || n.rain < 1000 {
                continue;
            }
            r.edges += 1;
            if nodes.get(n.next).is_none_or(|d| {
                (i % SIDE).abs_diff(n.next % SIDE) > 1
                    || (i / SIDE).abs_diff(n.next / SIDE) > 1
                    || d.spill > n.spill
                    || d.head >= n.head
                    || d.rain < n.rain
            }) {
                r.broken += 1;
            }
        }
        r
    }

    pub fn measure(&mut self, c: &Sample, atlas: &Atlas, x: Coord, z: Coord) {
        if self.peak.is_none_or(|(h, _, _)| h < c.bed) {
            self.peak = Some((c.bed, x, z));
        }
        if c.bed > atlas.probe(x, z).raw_bed {
            self.banks += 1;
        }
        match c.water {
            Water::Sea => self.ocean += 1,
            Water::Lake => {
                self.lakes += 1;
                let level = atlas.column(x, z).water.unwrap();
                for (dx, dz) in CROSS {
                    let n = atlas.column(x + dx, z + dz);
                    if n.water.is_none() && n.bed < level {
                        self.leaks += 1;
                    }
                    if n.water.is_some_and(|y| y + 1 < level) {
                        self.curtains += 1;
                    }
                }
            }
            Water::River => {
                self.rivers += 1;
                if !CROSS
                    .iter()
                    .any(|(dx, dz)| atlas.column(x + dx, z + dz).water.is_some())
                {
                    self.lonely += 1;
                }
            }
            Water::Dry => {
                *self.biomes.entry(c.biome).or_default() += 1;
                self.vegetation += u64::from(c.vegetation);
            }
        }
        self.snow += usize::from(c.snow);
        self.ice += usize::from(c.ice);
    }

    pub fn export(&self, opt: &Options) -> io::Result<()> {
        let total = opt.side * opt.side;
        let pct = |n: usize| 100. * n as f64 / total as f64;
        let wet = pct(self.ocean + self.lakes + self.rivers);
        let (peak, x, z) = self.peak.expect("非空图幅");
        let csv = format!(
            "seed,center_x,center_z,side,step,digest,peak,x,z,water_pct,ocean,lake,river,\
            snow,ice,vegetation_sum,links,broken,isolated,raised_banks,leaks,curtains\n\
            {},{},{},{},{},{:016x},{peak},{x},{z},{wet:.6},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            opt.seed,
            opt.x,
            opt.z,
            opt.side,
            opt.step,
            opt.def.digest(),
            self.ocean,
            self.lakes,
            self.rivers,
            self.snow,
            self.ice,
            self.vegetation,
            self.edges,
            self.broken,
            self.lonely,
            self.banks,
            self.leaks,
            self.curtains
        );
        let mut legend = String::new();
        for (b, count) in &self.biomes {
            let [r, g, blue] = paint::biome(*b);
            legend += &format!(
                "<span><i style='background:rgb({r},{g},{blue})'></i>{} {:.2}%</span>",
                b.name_zh(),
                pct(*count)
            );
        }
        fs::write(opt.out.join("summary.csv"), csv)?;
        let mut cards = String::new();
        for (layer, file, title) in paint::LAYERS {
            let note = match layer {
                paint::Layer::Height => format!(
                    "最高基底 {peak} 格，位于 ({x}, {z})。海平面 {} 格，海水越深，颜色越深。",
                    opt.def.sea
                ),
                paint::Layer::Waterways => format!(
                    "<span><i style='background:#0647b1'></i>河流 {:.2}%</span>\
                     <span><i style='background:#00a6b3'></i>湖泊 {:.2}%</span>\
                     <span><i style='background:#21445c'></i>海洋 {:.2}%</span>",
                    pct(self.rivers),
                    pct(self.lakes),
                    pct(self.ocean)
                ),
                paint::Layer::Biomes => legend.clone(),
                paint::Layer::Snow => format!(
                    "白色为积雪 {:.2}%，浅青为水面冰层 {:.2}%。雪线按各大陆配方取值。",
                    pct(self.snow),
                    pct(self.ice)
                ),
            };
            cards += &format!(
                "<figure><h2>{title}</h2><a href='{file}'><img alt='{title}' src='{file}'></a>\
                 <figcaption>{note}</figcaption></figure>"
            );
        }
        let summary = format!(
            "最高峰 {peak} ({x}, {z}) · 水体 {wet:.2}% · 断流 {}/{} · 孤立河格 {} · \
             抬高堤岸 {} · 漏湖边 {} · 水帘边 {}",
            self.broken, self.edges, self.lonely, self.banks, self.leaks, self.curtains
        );
        let html = format!(
            r#"<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>山海大陆 · 种子 {seed}</title>
<style>
body{{background:#f7f6f0;color:#213e40;font:15px/1.65 system-ui;max-width:1350px;margin:auto;padding:2vw}}
h1,h2{{font-family:serif;letter-spacing:.1em;margin:0}}
h1{{font-size:2.3em}}h2{{font-size:1.4em;margin-bottom:8px}}a{{color:#196b72}}
header{{border-top:4px solid #24484b;padding:20px 0 8px}}aside{{padding:12px;background:#e0ece6}}
main{{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:20px}}
@media(max-width:800px){{main{{grid-template-columns:1fr}}}}
figure{{margin:0}}img{{width:100%;height:auto;display:block}}figcaption{{padding:8px 0 16px}}
span{{display:inline-block;margin-right:16px}}i{{display:inline-block;width:.84em;height:.84em;border:1px solid #0002;margin-right:6px}}
</style>
<header><h1>山海大陆</h1>种子 {seed}　中心 ({cx}, {cz})　每像素 {step} 格　{side} × {side} 像素　向右 +X，向下 +Z</header>
<aside>{summary}</aside><p>断流按中心大陆的主支流边统计。其余指标来自图内采样点，细河可能落在两点之间。点击图层查看原图。</p>
<main>{cards}</main>
<footer>{id}　配方摘要 {digest:016x}　<a href="definition.json">展开的地形定义</a>　<a href="summary.csv">统计表</a></footer></html>"#,
            id = opt.def.id,
            seed = opt.seed,
            cx = opt.x,
            cz = opt.z,
            step = opt.step,
            side = opt.side,
            digest = opt.def.digest()
        );
        let path = opt.out.join("index.html");
        fs::write(&path, html)?;
        println!("{summary}\n{}", path.display());
        Ok(())
    }
}
