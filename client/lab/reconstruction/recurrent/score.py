"""在独立验证集上逐帧对照自研与通用算法，指标沿用 offline/evaluate.py。"""

import argparse
import json
from pathlib import Path

import torch

from data import load
from evaluate import METHODS, _mean, _picture, metrics
from net import Net, cost
from step import step


@torch.inference_mode()
def run(net, seq, images):
    state, previous = None, {}
    rows = {k: [] for k in METHODS}
    for i in range(len(seq["rgb"])):
        keys = ("rgb", "depth", "motion", "reactive")
        frame = {k: seq[k][i : i + 1].float() for k in keys}
        frame["jitter"], frame["ratio"] = seq["jitter"][i : i + 1], seq["ratio"][i : i + 1]
        out, state = step(net, frame, state)
        clip = seq["clip"]
        reference = clip.target(i)
        panels = [reference, out[0].clamp(0, 1).permute(1, 2, 0).numpy()]
        panels += [clip.target(i, "own"), clip.target(i, "general")]
        for key, panel in zip(METHODS, panels[1:]):
            value, previous[key] = metrics(panel, reference, previous.get(key))
            rows[key].append(value)
        if images and i == len(seq["rgb"]) - 1:
            _picture(images / f"{seq['label']}.png", panels)
    return {k: _mean(v) for k, v in rows.items()}


def main(a):
    torch.set_num_threads(4)
    net = Net()
    saved = torch.load(a.weights, weights_only=True)
    net.load_state_dict(saved["net"])
    net.eval()
    if a.images:
        a.images.mkdir(exist_ok=True)
    rows = []
    for seq in load(a.root, "validation"):
        scores = run(net, seq, a.images)
        rows.append(dict(clip=seq["label"], path=seq["path"], scores=scores))
        print(seq["label"], {k: round(v["psnr_db"], 3) for k, v in scores.items()}, flush=True)
    mean = {k: _mean([r["scores"][k] for r in rows]) for k in METHODS}
    print(json.dumps(mean, indent=1))
    info = dict(step=saved["step"], macs_per_input_pixel=cost(net))
    a.report.write_text(json.dumps(dict(info, mean=mean, sequences=rows), indent=1))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("weights", type=Path)
    p.add_argument("report", type=Path)
    p.add_argument("--images", type=Path)
    main(p.parse_args())
