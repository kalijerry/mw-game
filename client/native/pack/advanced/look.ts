// 美术参数可在运行中重编译。0 关闭对应贡献，1 表示原始强度，最大值 2。
// 调整样本、步数和触发距离使用 quality.ts 中的预算表。
export const look = {
    cloudAmount: 1, cloudSpeed: 1, fogDensity: 1, shafts: 1,
    stars: 1, nebula: 1, aurora: 1, rainbow: 1,
    waveSlope: 1, caustics: 1, puddles: 1, rain: 1,
    bounce: 1, reflection: 1, emission: 1, lampHaze: 1,
    bloom: 1, glare: 0.58, vignette: 0.12, saturation: 1.02,
    sharpen: 0.11, contrast: 1, sun: 1, moon: 1,
    wind: 1, particles: 1, underwater: 0.32, grain: 0,
    // 单目摄影。焦点为零时读取画面中心的深度，非零时每单位对应十格。
    aperture: 0, focus: 0, shutter: 0, aberration: 0,
    // 原材质没有单独高度通道，近景视差使用凹陷或亮度估计，默认关闭。
    relief: 0.56, normal: 1, parallax: 0, anisotropy: 1,
    foam: 1, waterFog: 1, waveSpeed: 1, ripples: 1,
    ambient: 1, contact: 1, flicker: 0.38, handLight: 1,
    cloudShadow: 1, caveFog: 1, silver: 1, nightShafts: 1
} as const

export const controls = [
    look.cloudAmount, look.cloudSpeed, look.fogDensity, look.shafts,
    look.stars, look.nebula, look.aurora, look.rainbow,
    look.waveSlope, look.caustics, look.puddles, look.rain,
    look.bounce, look.reflection, look.emission, look.lampHaze,
    look.bloom, look.glare, look.vignette, look.saturation,
    look.sharpen, look.contrast, look.sun, look.moon,
    look.wind, look.particles, look.underwater, look.grain,
    look.aperture, look.focus, look.shutter, look.aberration,
    look.relief, look.normal, look.parallax, look.anisotropy,
    look.foam, look.waterFog, look.waveSpeed, look.ripples,
    look.ambient, look.contact, look.flicker, look.handLight,
    look.cloudShadow, look.caveFog, look.silver, look.nightShafts
]
