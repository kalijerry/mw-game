// 拍照辅助。只取场景，手持物和界面不会进入统计。固定 64×32，每格半挡。
@group(0) @binding(0) var source_image: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> heights: array<f32,32>;
var<workgroup> counts: array<atomic<u32>,32>;

override encoded: bool = false;
@compute @workgroup_size(64)
fn meter(@builtin(local_invocation_index) x: u32) {
    let size = textureDimensions(source_image);
    for (var y=0u; y<32u; y++) {
        let p = ((vec2(x, y) * 2u + 1u) * size) / vec2(128u, 64u);
        let rgb = max(textureLoad(source_image, p, 0).rgb, vec3(0.));
        var light = dot(rgb, vec3(0.2126,0.7152,0.0722));
        if encoded { light = pow(light, 2.2); }
        let slot = u32(clamp((log2(max(light, 0.00024414)) + 12.) * 2., 0.,31.));
        atomicAdd(&counts[slot], 1u);
    }
    workgroupBarrier();
    if x<32u {
        heights[x] = log2(1. + f32(atomicLoad(&counts[x]))) / 11.;
    }
}

struct Bar {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec2<f32>,
    @location(1) height: f32,
    @location(2) shade: f32,
}

@vertex fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) bin: u32, @location(0) h: f32) -> Bar {
    let corner = array(vec2(0.,0.),vec2(1.,0.),vec2(1.,1.),vec2(0.,0.),vec2(1.,1.),vec2(0.,1.))[i];
    let x = (f32(bin) + corner.x) / 32.;
    return Bar(vec4(2.*x-1.,2.*corner.y-1.,0.,1.),corner,h,f32(bin)/31.);
}

@fragment fn fs(b: Bar) -> @location(0) vec4<f32> {
    let rule = step(0.96,fract(b.p.y * 4.));
    let bg = vec4(0.035,0.048,0.075,0.8) + rule * vec4(0.08,0.08,0.08,0.);
    let ink = mix(vec3(0.32,0.65,0.96),vec3(1.,0.87,0.52),b.shade);
    return select(bg, vec4(ink,1.), b.p.x < 0.88 && b.p.y <= b.height);
}
