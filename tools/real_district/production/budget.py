"""按实际工作目录和当前可用资源估算大图制作开销。"""
from dataclasses import dataclass
import os
from shutil import disk_usage

from ..regions.extent import city_scale, field


@dataclass(frozen=True)
class Budget:
    columns: int
    memory: int
    disk: int


def workers(extent):
    if not city_scale(extent):
        return 1
    # 预留一个逻辑核心给工坊与系统。按最少分块数限制小任务的进程数。
    w, h = extent
    return min(4, max(1, (os.cpu_count() or 2)-1), ((w+767)//768)*((h+767)//768))


def budget(extent):
    width, depth = field(extent)
    columns = 4*((width+31)//32)*((depth+31)//32)
    # 以对齐后的平方米计费，包含轮廓、道路、入口和原生索引。
    # 体素柱仅保留热缓存。磁盘还需放置自动底图、加工副本和离屏场景。
    area = columns*256
    if city_scale(extent):
        # 分块进程各自保留热柱和局部轮廓。全局索引、矢量与存档摘要仍随范围增长。
        # 工作盘另含高程、道路、材质、归属层与可复用压缩块。
        return Budget(columns, (768 + workers(extent)*384)*2**20 + area*32,
                      512*2**20 + area*192)
    return Budget(columns, 384*2**20 + area*224, 384*2**20 + area*160)


def available_memory():
    if os.name == 'nt':
        import ctypes
        # MEMORYSTATUSEX 的前两个字段是 DWORD，随后是七个 DWORDLONG。
        class Status(ctypes.Structure):
            _fields_ = [('length', ctypes.c_uint32), ('load', ctypes.c_uint32),
                        ('total', ctypes.c_uint64), ('available', ctypes.c_uint64),
                        ('remaining', ctypes.c_uint64*5)]

        status = Status()
        status.length = ctypes.sizeof(status)
        if ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return status.available
    else:
        try:
            pages = os.sysconf('SC_AVPHYS_PAGES')
            size = os.sysconf('SC_PAGE_SIZE')
            if pages > 0 and size > 0:
                return pages*size
        except (ValueError, OSError, AttributeError):
            pass
    return None


def check_resources(folder, extent):
    required = budget(extent)
    if required.columns <= 16384:
        return
    memory = available_memory()
    free = disk_usage(folder).free
    for label, have, need in [('制作盘剩余空间', free, required.disk),
                              ('可用内存', memory, required.memory)]:
        if have is not None and have < need:
            raise ValueError(f'{label}约 {have/2**30:.2f} GiB，制作预计需要 {need/2**30:.2f} GiB。'
                             '请缩小选框或释放资源后重试。')
