"""城市高程分片采样，共用量化范围，滤波重叠区不写入邻片。"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

from ..build.progress import counted


def rectangles(width, depth, size):
    for top in range(0, depth, size):
        for left in range(0, width, size):
            yield left, top, min(width, left+size), min(depth, top+size)


def sample(mosaic, box, dimensions, margin, path, *, size=1536):
    width, depth = dimensions
    full_w = width + 2*margin
    full_h = depth + 2*margin
    left, top, right, bottom = box
    dx, dz = (right-left)/full_w, (bottom-top)/full_h

    def piece(x, z, w, h):
        crop = (left+x*dx, top+z*dz, min(right, left+(x+w)*dx), min(bottom, top+(z+h)*dz))
        return np.asarray(mosaic.resize((w,h), Image.Resampling.BILINEAR, box=crop))

    def parts(w,h,label):
        total = ((w+size-1)//size)*((h+size-1)//size)
        return counted(rectangles(w,h,size), total, label, 28, 28)

    # 先扫描完整范围，包括采样外缘，避免按片独立量化导致相邻片跳高。
    low, high = float('inf'), float('-inf')
    for x, z, end_x, end_z in parts(full_w, full_h, '扫描城市高程'):
        block = piece(x,z,end_x-x,end_z-z)
        low, high = min(low, float(block.min())), max(high, float(block.max()))
    step = max(.1, (high-low)/254)
    # 单个制作临时目录独占此文件。异常时也关闭映射，允许清理或重试。
    target = Path(path)
    grid = np.memmap(target, mode='w+', dtype='f', shape=(depth,width))
    try:
        for x, z, end_x, end_z in parts(width,depth,'平滑高程并裁掉重叠边缘'):
            w, h = end_x-x, end_z-z
            raw = piece(x,z,w+2*margin,h+2*margin)
            encoded = Image.fromarray(np.rint((raw-low)/step).astype('uint8'))
            blurred = np.asarray(encoded.filter(ImageFilter.GaussianBlur(32)), dtype='f')
            grid[z:end_z,x:end_x] = blurred[margin:margin+h, margin:margin+w]*step+low
        grid.flush()
    finally:
        grid._mmap.close()
    return np.memmap(target, mode='r', dtype='f', shape=(depth,width))
