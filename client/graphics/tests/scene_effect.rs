//! 附加通道：主通道前备料，打光前提供间接光，天空前画进场景并写深度，场景画完后叠加。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::effect::{FrameInputs, GeometryInputs, SceneEffect, SceneInputs};
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::{Renderer, DEPTH};
use mw_scene::scene::Frame;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use std::cell::RefCell;
use std::rc::Rc;
use wgpu::*;

const SIZE: [u32; 2] = [160, 120];

/// 铺满画面的一片红，深度刚好在天空之前。
const SOURCE: &str = "
@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0.999999, 1.);
}
@fragment fn fs() -> @location(0) vec4<f32> { return vec4(1., 0., 0., 1.); }";

#[derive(Default)]
struct Backdrop {
    pipeline: Option<RenderPipeline>,
    calls: Rc<RefCell<Vec<&'static str>>>,
}

impl SceneEffect for Backdrop {
    fn prepare(&mut self, d: &Device, _: &Queue, _: &mut CommandEncoder, frame: &FrameInputs) {
        self.calls.borrow_mut().push("prepare");
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        self.pipeline = Some(d.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: frame.samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(frame.format.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        }));
    }

    fn draw(&self, pass: &mut RenderPass<'_>) {
        self.calls.borrow_mut().push("draw");
        pass.set_pipeline(self.pipeline.as_ref().expect("先备料"));
        pass.draw(0..3, 0..1);
    }

    fn light(&mut self, _: &Device, _: &Queue, _: &mut CommandEncoder, g: &GeometryInputs<'_>) {
        assert_eq!((g.frame.samples, g.frame.size), (1, SIZE));
        self.calls.borrow_mut().push("light");
    }

    fn record(&mut self, _: &Device, _: &Queue, _: &mut CommandEncoder, _: &SceneInputs<'_>) {
        self.calls.borrow_mut().push("record");
    }
}

fn ground() -> ChunkMesh {
    let vertices = [(0., 0.), (0., 16.), (16., 16.), (16., 0.)].map(|(x, z)| ChunkVertex {
        pos: [x, 1., z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    });
    ChunkMesh {
        key: [0; 3],
        revision: 1,
        opaque: MeshPart {
            vertices: vertices.into(),
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn shot(r: &mut Renderer, name: &str) -> Vec<u8> {
    let path = std::env::temp_dir().join(format!("mw-hook-{}-{name}.png", std::process::id()));
    r.time_of_day = 0.42;
    let frame = Frame {
        eye: Vec3::new(8., 4., -3.).into(),
        forward: Vec3::new(0., -0.2, 1.).normalize(),
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 80.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut picture = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut picture).expect("截图");
    let _ = std::fs::remove_file(path);
    picture
}

fn pixel(picture: &[u8], (x, y): (usize, usize)) -> [u8; 4] {
    let at = (y * SIZE[0] as usize + x) * 4;
    picture[at..at + 4].try_into().expect("RGBA")
}

#[test]
fn far_scenery_hides_the_sky_but_not_the_ground() {
    let packs = [
        ShaderPack::builtin(),
        ShaderPack::builtin_medium(),
        ShaderPack::builtin_high(),
        ShaderPack::builtin_top(),
        ShaderPack::builtin_cinema(),
    ];
    for (i, pack) in packs.iter().enumerate() {
        for compat in [false, true] {
            let Ok(mut r) = Renderer::offscreen(SIZE, compat) else {
                return;
            };
            r.enable_voxels(&TileSet::placeholder(4), pack)
                .expect("着色器包");
            let (v, device) = r.voxels().expect("区块");
            assert_eq!(v.tier(), pack.tier, "兼容模式 {compat}，{:?}", v.fallback());
            v.upload(device, &[ground()]);
            // 雾会盖住远景，自动曝光会让地面跟着远景变明暗；这里只比遮挡。
            v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
                .into_iter()
                .fold(Effects::ALL, Effects::without);
            let name = format!("{i}-{compat}");
            let before = shot(&mut r, &name);
            let calls = Rc::new(RefCell::default());
            let seen = Rc::clone(&calls);
            r.set_scene_effect("backdrop", |_| {
                Box::new(Backdrop {
                    calls,
                    ..Default::default()
                })
            })
            .expect("装上");
            let after = shot(&mut r, &name);
            let expected: &[_] = match pack.tier {
                Tier::High | Tier::Top | Tier::Cinema => &["prepare", "light", "draw", "record"],
                _ => &["prepare", "draw", "record"],
            };
            assert_eq!(*seen.borrow(), expected);
            let (sky, floor) = ((80, 4), (80, 90));
            let red = pixel(&after, sky);
            assert!(red[0] > 180 && red[2] < 60, "天空该被盖住：{red:?}");
            assert_ne!(red, pixel(&before, sky));
            assert_eq!(
                pixel(&after, floor),
                pixel(&before, floor),
                "近处地面不该变"
            );
        }
    }
}

/// 只有第二帧有间接光。贴图和缺省贴图同样大，地面在视线前方约五格。
#[derive(Default)]
struct Flash {
    frame: usize,
    map: Option<TextureView>,
}

impl SceneEffect for Flash {
    fn light(&mut self, d: &Device, _: &Queue, enc: &mut CommandEncoder, _: &GeometryInputs<'_>) {
        self.frame += 1;
        self.map = None;
        if self.frame != 2 {
            return;
        }
        let texture = d.create_texture(&TextureDescriptor {
            label: Some("indirect flash"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let red = Color {
            r: 4.,
            a: 5.,
            ..Color::BLACK
        };
        let target = RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(red),
                store: StoreOp::Store,
            },
        };
        enc.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(target)],
            ..Default::default()
        });
        self.map = Some(view);
    }

    fn indirect(&self) -> Option<&TextureView> {
        self.map.as_ref()
    }
}

#[test]
fn single_pixel_indirect_light_only_affects_the_frame_that_provides_it() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin_high())
        .expect("高档");
    let (v, device) = r.voxels().expect("区块");
    assert_eq!(v.tier(), Tier::High);
    let mut dark = ground();
    for vertex in &mut dark.opaque.vertices {
        vertex.sky_light = 0;
    }
    v.upload(device, &[dark]);
    v.effects = [Effects::EXPOSURE, Effects::BLOOM, Effects::SHAFTS]
        .into_iter()
        .fold(Effects::ALL, Effects::without);
    r.set_scene_effect("flash", |_| Box::<Flash>::default())
        .expect("装上");
    let floor = |r: &mut Renderer| pixel(&shot(r, "flash"), (80, 90));
    let before = floor(&mut r);
    let lit = floor(&mut r);
    let after = floor(&mut r);
    assert!(
        lit[0] > before[0] && lit[0] > lit[2],
        "{before:?} → {lit:?}"
    );
    assert_eq!(after, before, "间接光撤掉的当帧，地面应恢复");
}
