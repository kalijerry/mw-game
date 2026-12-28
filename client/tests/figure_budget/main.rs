//! 按实际的人物姿态与网格路径测衣橱开销。设置 MW_DRAPE_REPORT 输出完整采样结果。

mod return_view;

use glam::{DVec3, Mat4, Vec3};
use mw_scene::voxel::figure::{
    Bone, DrapeBudget, DrapeStats, Dresser, FigureBook, FigureDraw, Person, Pose, Walkers,
};
use mw_scene::voxel::vertex::VERTEX_BYTES;
use mw_scene::voxel::{ChunkMesh, Frustum};
use serde_json::json;
use std::fmt::Write;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

const SPRINGS: usize = 8;
const DT: f32 = 1. / 60.;

fn camera(eye: DVec3, forward: Vec3) -> DrapeBudget {
    let projection = Mat4::perspective_rh(1.2, 1.6, 0.05, 200.);
    let view = Mat4::look_to_rh(Vec3::ZERO, forward, Vec3::Y);
    DrapeBudget::Camera {
        eye,
        frustum: Frustum::from_view_proj(projection * view),
    }
}

fn wearing(book: &FigureBook, name: &str, id: u64, feet: DVec3) -> FigureDraw {
    let item = book.outfit(name).unwrap();
    FigureDraw {
        person: Person::standing(id, feet, 0.),
        pose: Pose::default(),
        style: item.style,
        tiles: std::array::from_fn(|i| i as u16 + 1),
        block_light: 0,
        sky_light: 255,
        held_outline: Vec::new(),
        off_outline: Vec::new(),
        model: book.get(item.style),
        outfit: Some(item.clone()),
    }
}

// 同一套人体，背后挂八条布带。每人的长短组合不同，装束标识和资源也独立。
fn crowd(n: usize) -> Vec<FigureDraw> {
    let (mut book, errors) = FigureBook::parse(include_str!(
        "../../../assets/packs/default/models/players.json"
    ));
    assert!(errors.is_empty());
    let mut models = json!({});
    for i in 0..n {
        let mut joints = Vec::new();
        let mut parts = Vec::new();
        for j in 0..SPRINGS {
            let x = j as f32 * 2. - 7.;
            let end = if i & (1 << j) == 0 { 23 } else { 28 };
            let name = format!("strip_{j}");
            joints.push(json!({
                "name":name,"parent":"torso","pivot":[x,53,11],
                "keys":[[0,-8,0,0],[1,-22,0,0],[2,-8,0,0]],
                "spring":{"tip":[x,end,11],"frequency":3,"damping":0.55,"limit":25}
            }));
            parts.push(json!({
                "name":name,"parent":name,"texture":"accent",
                "from":[x-0.9,end,10],"to":[x+0.9,53,12]
            }));
        }
        models[format!("sash_{i}")] = json!({
            "name":format!("飘带 {i}"), "style":"ranger","parts":parts,"joints":joints
        });
    }
    let warnings = book.add_wardrobe(&json!({"models":models}).to_string());
    assert!(warnings.is_empty(), "{warnings:?}");
    (0..n)
        .map(|i| {
            // 前方近、中、远各一组，另一组在镜头后。每组沿纵深排四行。
            let x = (i / 4 % 4) as f64 * 2. - 3.;
            let z: f64 = [-6., -20., -42., 6.][i % 4];
            let feet = DVec3::new(x, 0., z + z.signum() * (i / 16) as f64 * 1.25);
            wearing(&book, &format!("sash_{i}"), i as u64, feet)
        })
        .collect()
}

struct Run {
    name: &'static str,
    draws: Vec<FigureDraw>,
    walkers: Walkers,
    dresser: Dresser,
    samples: Vec<f64>,
    boxes: usize,
    upload: usize,
    mesh_bytes: usize,
}

impl Run {
    fn new(name: &'static str, draws: &[FigureDraw], budget: DrapeBudget) -> Self {
        let mut dresser = Dresser::default();
        dresser.set_budget(budget);
        let mut draws = draws.to_vec();
        if name == "off" {
            for d in &mut draws {
                d.outfit = None;
            }
        }
        Self {
            name,
            draws,
            walkers: Walkers::default(),
            dresser,
            samples: Vec::new(),
            boxes: 0,
            upload: 0,
            mesh_bytes: 0,
        }
    }

    fn step(&mut self, people: &[Person], frame: u64, warmup: u64) {
        let begin = Instant::now();
        let poses = self.walkers.update(DT, people);
        for ((draw, &person), pose) in self.draws.iter_mut().zip(people).zip(poses) {
            draw.person = person;
            draw.pose = pose;
        }
        let meshes = self.dresser.meshes(&self.draws, people.len(), frame, DT).0;
        black_box(&meshes);
        let elapsed = begin.elapsed().as_secs_f64() * 1000.;
        if frame >= warmup {
            if self.samples.is_empty() {
                self.measure(&meshes);
            }
            self.samples.push(elapsed);
        }
    }

    fn measure(&mut self, meshes: &[ChunkMesh]) {
        for mesh in meshes {
            let part = &mesh.opaque;
            assert!(part.is_valid());
            self.boxes += part.vertices.len() / 24;
            self.upload += part.vertices.len() * VERTEX_BYTES + part.indices.len() * 4;
            self.mesh_bytes += part.vertices.capacity() * size_of::<mw_scene::voxel::ChunkVertex>()
                + part.indices.capacity() * size_of::<u32>();
        }
    }

    fn record(&mut self, report: &mut String) {
        let n = self.draws.len();
        let stats = self.dresser.drape_stats();
        let wearers = if self.name == "off" { 0 } else { n };
        assert_eq!(stats.wearers, wearers);
        assert_eq!(stats.joints, wearers * SPRINGS);
        let active = match self.name {
            "full" => n,
            "camera" => (n / 2).max(1),
            _ => 0,
        };
        assert_eq!(stats.springs, active * SPRINGS);
        let body = self.draws[0].model.as_ref().unwrap().parts.len();
        assert_eq!(self.boxes, n * body + stats.parts);
        assert_eq!(self.upload, self.boxes * (24 * VERTEX_BYTES + 36 * 4));
        self.samples.sort_by(f64::total_cmp);
        let rank = |p: usize| self.samples[(p * self.samples.len()).div_ceil(100) - 1];
        writeln!(
            report,
            "{n},{},{},{},{},{:.4},{:.4},{},{},{}",
            self.name,
            self.boxes,
            n * Bone::COUNT + stats.joints,
            stats.springs,
            rank(50),
            rank(95),
            self.upload,
            self.mesh_bytes,
            stats.bytes
        )
        .unwrap();
        self.dresser.meshes(&[], 0, 0, DT);
        assert_eq!(self.dresser.drape_stats(), DrapeStats::default());
    }
}

#[test]
fn wardrobe_crowd() {
    let path = std::env::var_os("MW_DRAPE_REPORT");
    let (warmup, frames) = if path.is_some() { (24, 120) } else { (1, 2) };
    let mut report = String::from(
        "people,mode,parts,joints,springs,p50_ms,p95_ms,upload_bytes,mesh_bytes,state_bytes\n",
    );
    for n in [1, 16, 64] {
        let draws = crowd(n);
        let weak = Arc::downgrade(draws[0].outfit.as_ref().unwrap());
        let view = camera(DVec3::Y, Vec3::NEG_Z);
        let mut runs = [
            Run::new("off", &draws, DrapeBudget::Fixed),
            Run::new("fixed", &draws, DrapeBudget::Fixed),
            Run::new("camera", &draws, view),
            Run::new("full", &draws, DrapeBudget::Full),
        ];
        let mut people: Vec<_> = draws.iter().map(|d| d.person).collect();
        for frame in 0..warmup + frames {
            for (d, p) in draws.iter().zip(&mut people) {
                let t = frame as f64 * f64::from(DT) * 6. + p.id as f64;
                p.feet.x = d.person.feet.x + 0.4 * t.sin();
                p.yaw = t.cos() as f32;
            }
            // 各组交错跑同一帧，轮换首位，避免某一组总是先预热。
            for run in &mut runs {
                run.step(&people, frame, warmup);
            }
            runs.rotate_left(1);
        }
        drop(draws);
        for r in &mut runs {
            r.record(&mut report);
            r.draws.clear();
        }
        assert!(weak.upgrade().is_none());
    }
    if let Some(path) = path {
        std::fs::write(path, report).unwrap();
    }
}
