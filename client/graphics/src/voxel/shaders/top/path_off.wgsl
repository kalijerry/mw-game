struct PathLobe { start: vec3<f32>, alpha: f32, wide: f32, most: f32 }

fn path_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, pixel: vec2<f32>, lobe: PathLobe) -> Traced {
    return Traced(vec3(0.), -1., 0.);
}
