//! 选着色器包，以及随之而来的场景写法：线性亮度还是显示颜色，多重采样还是单采样。
use crate::pipeline::Output;
use crate::stage::Mode;
use crate::voxel::pack::{Caps, ShaderPack};
use crate::voxel::{textures::TileSet, VoxelRenderer};
use crate::Renderer;
use mw_scene::voxel::daylight::AirModel;

/// 这个包在当前设置下怎么写场景。分层画法固定单采样、写线性亮度；轻量画法单采样，开光晕时才写线性亮度。
fn mode(caps: Caps, glow: bool) -> Mode {
    Mode {
        linear: caps.deferred || glow && caps.linear,
        single: caps.single,
    }
}

/// 建区块渲染器的另一半：读贴图之后的上传和管线编译要几秒，不能占着窗口线程。
/// 设备和队列可以跨线程用，建好的 [`BuiltVoxels`] 拿回窗口线程装上。
pub struct VoxelBuilder {
    device: wgpu::Device,
    queue: wgpu::Queue,
    mdi: bool,
    glow: bool,
    size: [u32; 2],
    /// 单采样线性亮度的场景写法，和直接写窗口的写法。
    linear: Output,
    window: Output,
}

/// 建好还没装上的区块渲染器。
pub struct BuiltVoxels {
    v: Box<VoxelRenderer>,
    glow: bool,
    source: Option<u64>,
}

impl BuiltVoxels {
    /// 记下它是用什么建的，下次同样的东西可以 [`Renderer::reuse_voxels`]。
    /// `source` 要盖住贴图和方块表的全部来源。
    pub fn from_source(mut self, source: u64) -> Self {
        self.source = Some(source);
        self
    }
}

impl VoxelBuilder {
    fn output(&self, mode: Mode) -> Output {
        Output {
            format: if mode.linear {
                self.linear.format
            } else {
                self.window.format
            },
            samples: if mode.single { 1 } else { self.window.samples },
        }
    }

    /// 上传贴图并编译管线。
    pub fn build(&self, tiles: &TileSet, pack: &ShaderPack) -> Result<BuiltVoxels, String> {
        let wanted = mode(pack.caps(), self.glow);
        let output = self.output(wanted);
        let mut v = VoxelRenderer::new(&self.device, &self.queue, output, self.mdi, tiles, pack)?;
        let kept = mode(v.caps(), self.glow);
        if kept != wanted {
            // 想用的档位不可用，退回了基础档：它只会直接输出显示颜色。
            v.set_output(&self.device, self.output(kept))?;
        }
        Ok(BuiltVoxels {
            v: Box::new(v),
            glow: self.glow,
            source: None,
        })
    }

    /// 同 [`Renderer::room_for_tiles`]。
    pub fn room_for_tiles(&self, side: u32, layers: usize) -> Result<(), String> {
        crate::room::tiles_fit(&self.device, self.size, side, layers)
    }
}

/// 景深虚哪些东西。对焦在画面中间。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DepthBlur {
    #[default]
    Off,
    /// 只虚焦点后面的，手边的东西始终清楚。玩的时候用。
    Background,
    /// 前后都虚，像相机。摆好机位拍照用：平视远处时，一格外的花草会糊成一片。
    Photo,
}

impl Renderer {
    /// Turns on the chunk renderer. `pack` selects the shader set; unusable
    /// packs fall back to the built-in baseline. Returns the pack in use.
    pub fn enable_voxels(&mut self, tiles: &TileSet, pack: &ShaderPack) -> Result<String, String> {
        let built = self.voxel_builder().build(tiles, pack)?;
        self.install_voxels(built)
    }

    /// 取走建区块渲染器要用的东西，可以带到别的线程上建，见 [`VoxelBuilder`]。
    pub fn voxel_builder(&self) -> VoxelBuilder {
        let s = &self.screen;
        VoxelBuilder {
            device: s.device.clone(),
            queue: s.queue.clone(),
            mdi: s.mdi,
            glow: self.glow,
            size: s.size,
            linear: self.stage.base_output(Mode {
                linear: true,
                single: true,
            }),
            window: self.stage.base_output(Mode {
                linear: false,
                single: false,
            }),
        }
    }

    /// 换上 [`VoxelBuilder::build`] 建好的区块渲染器。返回用上的着色器包。
    pub fn install_voxels(&mut self, built: BuiltVoxels) -> Result<String, String> {
        let BuiltVoxels {
            mut v,
            glow,
            source,
        } = built;
        let s = &self.screen;
        // 建的时候到现在设置可能改过，按现在的写法对一次。
        let kept = mode(v.caps(), self.glow);
        if kept != mode(v.caps(), glow) {
            v.set_output(&s.device, self.stage.base_output(kept))?;
        }
        let passes = &self.pipelines.layouts;
        self.stage.set_mode(&s.device, &s.queue, kept, passes)?;
        let origin = v.pack_origin.clone();
        v.rebase(self.origin);
        v.set_air_model(&s.device, self.air_model);
        v.set_layered_sky(self.layered_sky);
        v.set_polarizer(self.lens.settings.basic.camera.cpl_uniform());
        self.voxel = Some(*v);
        self.voxel_source = source;
        self.begin_voxel_world();
        Ok(origin)
    }

    /// 现在装着的区块渲染器正是用 `source` 建的话，清掉上一个世界接着用：
    /// 贴图不重读、不重传，管线不重编。
    pub fn reuse_voxels(&mut self, source: u64) -> bool {
        if self.voxel_source != Some(source) {
            return false;
        }
        let Some(v) = self.voxel.as_mut().filter(|v| v.fallback().is_none()) else {
            return false;
        };
        v.forget_world(&self.screen.device);
        v.rebase(self.origin);
        self.begin_voxel_world();
        true
    }

    /// 新装和复用渲染器都要清掉上一世界的历史。只重建超分管线时保留曝光和焦点。
    fn begin_voxel_world(&mut self) {
        self.lens.tape.restart();
        // 网格的材质表记着旧贴图的层号，下次要用时重建。
        self.grid = None;
        self.stage.restart();
        if let Some(post) = &mut self.stage.post {
            post.begin_world(&self.screen.queue);
        }
    }

    /// 游戏中换着色器包，世界和贴图不重传。失败时返回原因，画面继续用原来那套。
    pub fn set_shader_pack(&mut self, pack: &ShaderPack) -> Result<(), String> {
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            let wanted = mode(pack.caps(), self.glow);
            let old_mode = self.stage.mode();
            let old_pack = v.recipe().1;
            v.set_pack(&s.device, self.stage.base_output(wanted), pack)?;
            let passes = &self.pipelines.layouts;
            if let Err(e) = self.stage.set_mode(&s.device, &s.queue, wanted, passes) {
                let _ = v.set_pack(&s.device, self.stage.base_output(old_mode), &old_pack);
                return Err(e);
            }
            self.stage.restart();
        }
        Ok(())
    }

    /// 低档以上光影的光晕与自动曝光，默认关；其他档位和资源包自带的着色器不受影响。
    /// 高档会重编管线，画面停一下。失败时返回原因，继续用原来的。
    pub fn set_glow(&mut self, on: bool) -> Result<(), String> {
        if self.glow == on {
            return Ok(());
        }
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            let (was, wanted) = (mode(v.caps(), self.glow), mode(v.caps(), on));
            if was != wanted {
                v.set_output(&s.device, self.stage.base_output(wanted))?;
                let passes = &self.pipelines.layouts;
                if let Err(e) = self.stage.set_mode(&s.device, &s.queue, wanted, passes) {
                    let _ = v.set_output(&s.device, self.stage.base_output(was));
                    return Err(e);
                }
            }
        }
        self.glow = on;
        Ok(())
    }

    /// 最高档的天空和主光用哪套空气，默认按散射算的那套；其他档位不受影响。
    pub fn set_air_model(&mut self, model: AirModel) {
        self.air_model = model;
        if let Some(v) = &mut self.voxel {
            v.set_air_model(&self.screen.device, model);
        }
    }

    /// 最高档画不画分层的云，默认画；其他档位不受影响。
    pub fn set_layered_sky(&mut self, on: bool) {
        self.layered_sky = on;
        if let Some(v) = &mut self.voxel {
            v.set_layered_sky(on);
        }
    }

    /// 分层画法（高和最高档）的景深，见 [`DepthBlur`]。默认关，其他档位不受影响。
    pub fn set_depth_blur(&mut self, blur: DepthBlur) {
        self.depth_blur = blur;
    }
}
