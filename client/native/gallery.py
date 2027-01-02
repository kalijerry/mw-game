"""从项目景观离屏生成逐项对照。视频由明确指定的本地编码器封装真实连续帧。"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
TRAVEL = {
    "underwater": "-Travel 0,3.3,0 -Tilt -50",
    "stereo": "-Travel 1.15,0,-1.3 -Turn -6",
}
# 场景、标识、标题、说明、主图参数、对照参数和图注、连续帧参数
VIEWS = [
    ("canopy", "晨光", "林隙之间", "清晨低角度的阳光穿过树冠。沿着左侧树干看草坡上明暗相间的光束。",
     "", "-Look shafts=0", "关闭光束", "体积光", "-Turn 6 -Until 7.42"),
    ("morning-woods", "晨光", "雾中的影子", "把表面颜色拿掉，观察树叶和枝干遮住的散射光。雾层在近景轮廓处停止。",
     "", "-ViewMode 13", "仅散射光", "合成画面", None),
    ("misty-river", "晨光", "河谷薄雾", "远岸逐渐融入天色。河道的波峰映出天空与山脊。",
     "", "-Look fogDensity=0", "仅视距雾", "高度雾与体积雾", None),
    ("sunlit-trees", "晨光", "枝叶与天光", "这组机位对照重建方式。观察树冠轮廓、草叶边缘和光束。每侧都保留光照降噪。",
     "-Scale 67", "", "原生分辨率与 TAA", "缩放重建", None),
    ("day-cycle", "晨光", "河谷的一天", "从同一机位看日出前后和入夜。动态画面加速了天文时间，波浪和风仍按每帧的时间走。",
     "-Hours 6.36", "-Hours 18.65", "日落后", "清晨", "-Until 20.4"),
    ("midday", "水岸", "浅滩正午", "焦散沿折射光路落在河床上，岸边阴影内逐渐变弱。留意画面下沿的网状亮纹。",
     "", "-Look caustics=0", "关闭焦散", "水底焦散", None),
    ("lantern-pond", "水岸", "花与灯影", "灯沿和花瓣的倒影被水波拉伸。比较近岸交点和画面外物体的反射。",
     "", "-NoRayQuery", "屏幕空间", "硬件查询", "-Turn 4"),
    ("near-lantern", "水岸", "近岸对焦", "焦点落在灯和花这一排。留意近处波纹与远处云团的虚化，双目会停用这种镜头效果。",
     "-Look aperture=0.81,focus=0.44", "", "关闭景深", "浅景深", None),
    ("underwater", "水岸", "从水下仰望", "折射窗口里能看到岸上的花、灯和云。视角越过临界角后，水面转为反射水下景物。",
     "", "-Look waveSlope=0,underwater=0", "平静界面", "波面折射", "-Turn -7"),
    ("rain-woods", "风雨", "草径骤雨", "对照同一片草地的晴雨变化。湿地压暗，低洼处映出暮色，树冠下的积水较少。",
     "", "-Weather clear", "晴天", "降雨", "-Turn 3"),
    ("wet-path", "风雨", "雨停之后", "雨停后，地表仍然湿润。对照图把积水标成红色，明水标成绿色。",
     "", "-ViewMode 14", "水面分布", "雨后反光", None),
    ("pool-rain", "风雨", "低洼水镜", "近处小片积水照出床脚和草叶，水膜边缘仍有地表纹理。对照只取消积水，保留湿润和降雨。",
     "", "-Look puddles=0", "仅湿润", "积水反射", None),
    ("wind-pond", "风雨", "落水成环", "靠近灯的雨丝会染上暖色。细小水花与波纹沿落点扩散，对照时保留湿度和风浪。",
     "", "-Look rain=0", "停用雨滴", "雨滴与涟漪", ""),
    ("thunder", "风雨", "低压云层", "比较谷地的晴空和风暴云层。降雨会降低日照，增加湿雾。",
     "", "-Weather clear", "晴天", "雷雨天气", None),
    ("after-rain", "风雨", "雨过天晴", "薄雾中的主虹以背向阳光的方向为中心。更靠外的副虹颜色顺序相反。",
     "", "-Look rainbow=0", "关闭彩虹", "彩虹与副虹", None),
    ("red-headland", "暮色", "临海晚霞", "低角度的斜阳照亮花坡，沿海面形成暖色雾带。云量视图中白色表示透射较少。",
     "", "-ViewMode 21", "云层不透明度", "黄昏", "-Until 18.46 -Turn 3"),
    ("golden-village", "暮色", "檐下余晖", "用柔和的接触阴影压住远近物体的交界。左侧显示未经空间与时间滤波的采样。",
     "", "-NoDenoise -NoTaa", "关闭降噪和抗锯齿", "降噪与抗锯齿", None),
    ("lamp-room", "灯火", "门内的暖光", "观察木墙和门框的暗面。一次漫反射采样把附近受光表面的颜色带回室内。",
     "", "-Look bounce=0", "关闭间接光查询", "一跳间接光", None),
    ("night-lamp", "灯火", "入夜亮灯", "观察灯芯周围的微光和门外的夜色。两级泛光与空气散射分别计算。",
     "", "-Look bloom=0,lampHaze=0", "关闭泛光与灯雾", "泛光与灯雾", None),
    ("moon-cove", "灯火", "月上水湾", "月相改变月面的受光面积和夜间的照明。镜面反射在水上连成细碎光带。",
     "", "-Look stars=0,nebula=0", "关闭星空", "星空与月色", None),
    ("northern-lights", "灯火", "北天光幕", "微弱月光下，光幕从明亮的黄绿色下缘过渡到青蓝色。细丝只给上部添光，低处保留连续的亮带。",
     "", "-Look aurora=0", "关闭极光", "极光", "-Turn 3"),
    ("stereo", "双目", "两眼看雨", "两眼投影同一场雨。诊断图用红、绿、蓝区分近、中、远雨滴，用白色标出水花。",
     "-Stereo", "-Stereo -ViewMode 22", "雨滴深度", "逐眼合成", "-Turn -3"),
]


def command(args, key, opts, movie):
    scene = "rain-woods" if key == "stereo" else key
    w = args.width if not movie else min(args.width, 1280)
    size = f"{w * (2 if key == 'stereo' else 1)}x{w * 9 // 16}"
    params = ["-Quality", str(args.quality), "-Scene", scene, "-Size", size, "-Warmup", "24"]
    if args.pure:
        params.append("-Pure")
    if movie:
        params += ["-Frames", str(args.frames), "-Fps", "30"]
    return params + opts.split()


def render(args, key, options, suffix="", movie=False):
    params = command(args, key, options, movie)
    result = args.out / (key + suffix + (".mp4" if movie else ".png"))
    launcher = ["pwsh", "-NoProfile", "-File", HERE / "launch.ps1", *params, "-Telemetry"]
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("MW_")}
    env.update(PYTHONUTF8="1", MW_PACK_SIZE="16")
    print(result.name, flush=True)
    with TemporaryDirectory(dir=args.out, prefix="frames-") as tmp:
        sequence = Path(tmp) / "frames"
        target = ["-Sequence", sequence] if movie else ["-Snapshot", result]
        run = subprocess.run(launcher + target, cwd=HERE.parents[1], env=env, text=True,
                             stdout=subprocess.PIPE, encoding="utf8", errors="replace")
        if run.returncode:
            raise RuntimeError(run.stdout)
        # 逐帧回执只用于标明实际采用的变体。截图和视频都不用于帧时评估。
        paths = re.findall(r"本次输出 (.+)", run.stdout)
        if not paths:
            raise RuntimeError(f"没有收到离屏工作目录 {run.stdout}")
        detail = (Path(paths[-1].strip()) / "detail.jsonl").read_text(encoding="utf8")
        last = json.loads(detail.splitlines()[-1])
        if movie:
            if len(list(sequence.glob("*.png"))) != args.frames:
                raise RuntimeError("导出的连续帧数量不符")
            subprocess.run([args.ffmpeg, "-loglevel", "error", "-nostdin", "-n", "-framerate", "30",
                            "-i", sequence / "%05d.png", "-an", "-c:v", "libx264", "-crf", "15", "-threads", "4",
                            "-pix_fmt", "yuv420p", "-movflags", "+faststart", result], check=True)
    command_line = "pwsh -NoProfile -File client/native/launch.ps1 " + " ".join(f"'{p}'" if "," in p else p for p in params)
    if movie:
        command_line += " -Sequence " + key + suffix + "-frames"
    info = {k: last[k] for k in ("query", "sr", "taa", "denoise", "quality", "internal", "output", "tiles",
                                  "look", "debug", "hdr")}
    if "-SuperResolution" in params and not info["sr"]:
        raise RuntimeError("超分没有启用。省略 --sr 可生成内置缩放对照。")
    if "-NoRayQuery" in params and info["query"]:
        raise RuntimeError("光栅对照仍在使用查询")
    if "-Stereo" in params and not all(info["tiles"]):
        raise RuntimeError("双目画面缺少一眼的分块")
    if not result.is_file() or not result.stat().st_size:
        raise RuntimeError(f"缺少输出 {result}")
    return dict(src=result.name, command=command_line, active=info)


def write_album(args, rows):
    data = json.dumps(rows, ensure_ascii=False, indent=2)
    template = (HERE / "gallery.html").read_text(encoding="utf8")
    (args.out / "index.html").write_text(template.replace("/*SHOTS*/[]", data), encoding="utf8")
    (args.out / "scenes.json").write_text(data + "\n", encoding="utf8")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--quality", choices=[3, 4, 5], default=4, type=int)
    p.add_argument("--width", choices=[960, 1280, 1600, 1920, 2560], default=1600, type=int)
    p.add_argument("--only", nargs="+", choices=[r[0] for r in VIEWS])
    p.add_argument("--ffmpeg", type=Path, help="另存动态画面时提供本机编码器路径")
    p.add_argument("--frames", type=int, default=96)
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--pure", action="store_true")
    mode.add_argument("--sr", action="store_true", help="用外部超分对照原生分辨率")
    args = p.parse_args()
    if args.ffmpeg:
        args.ffmpeg = args.ffmpeg.resolve(strict=True)
        if not 2 <= args.frames <= 10000:
            p.error("连续帧数量需要在 2 到 10000 之间")
    args.out = args.out.resolve()
    args.out.mkdir(parents=True)
    rows = []
    for key, group, title, note, main, alt, left, right, motion in VIEWS:
        if args.only and key not in args.only:
            continue
        if key == "sunlit-trees" and args.sr:
            main, right = "-SuperResolution", "超分重建"
        primary = render(args, key, main)
        if not primary["active"]["query"] and key == "lantern-pond":
            alt, left, right = "-Look reflection=0", "关闭反射", "屏幕空间"
        compare = render(args, key, alt, "-compare")
        rows.append(dict(key=key, group=group, title=title, note=note, left=left, right=right,
                         primary=primary, compare=compare))
        write_album(args, rows)
        if args.ffmpeg and motion is not None:
            rows[-1]["movie"] = render(args, key, main + " " + motion, movie=True)
            if key in TRAVEL:
                rows[-1]["route"] = render(args, key, main + " " + TRAVEL[key], "-travel", movie=True)
            write_album(args, rows)
    if args.ffmpeg:
        movies = [row["movie"]["src"] for row in rows if row.get("movie") and row["key"] != "stereo"]
        if len(movies) > 1:
            with TemporaryDirectory(dir=args.out) as tmp:
                concat = Path(tmp) / "list.txt"
                concat.write_text("".join(f"file '../{m}'\n" for m in movies), encoding="utf8")
                subprocess.run([args.ffmpeg, "-loglevel", "error", "-nostdin", "-n", "-f", "concat",
                                "-safe", "0", "-i", concat, "-c", "copy", "-movflags", "+faststart",
                                args.out / "preview.mp4"], check=True)
    print(args.out / "index.html")


if __name__ == "__main__":
    main()
