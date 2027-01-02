import {controls} from './look.js'

// 距离以世界格计。选择行与每项开关分离，设备不支持查询时整张图没有加速结构。
// 预设只调整采样和效果。分辨率与超分倍率由显示设置单独给出。
export const presetNames = ['土豆', '低', '中', '高', '超高', '影视'] as const
export const diffuseBounces = [0, 0, 0, 1, 1, 3] as const
export const presets = [
    // 太阳样本、反射距离、漫反射距离、云层步数、雾采样组数（每组 3 步）、滤波半径、历史上限、辉光强度
    [0,  0,  0,  0, 0, 0,  4, 0.00],
    [0,  0,  0,  4, 0, 1,  6, 0.05],
    [1, 32,  0,  6, 3, 1,  8, 0.08],
    [1, 64,  8, 10, 5, 1, 12, 0.10],
    [2, 96, 16, 16, 8, 2, 16, 0.12],
    [4,160, 28, 24,12, 2, 24, 0.14]
] as const
export const quality = Array.from(new Uint32Array(new Float32Array([...presets.flat(), ...controls, ...diffuseBounces, 0, 0]).buffer))
