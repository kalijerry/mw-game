"""提交同盘目录时使用操作系统的禁止替换语义。"""
import os
import sys


def rename_new(source, target):
    if os.name == 'nt':
        source.rename(target)
        return
    if sys.platform != 'linux':
        raise OSError('此平台暂无可用的禁止覆盖目录提交操作')

    from ctypes import CDLL, c_char_p, c_int, c_uint, get_errno

    kernel = CDLL(None, use_errno=True)
    atomic_rename = getattr(kernel, 'renameat2', None)
    if atomic_rename is None:
        raise OSError('此系统没有可用的禁止覆盖目录提交操作')
    atomic_rename.argtypes = (c_int, c_char_p, c_int, c_char_p, c_uint)
    atomic_rename.restype = c_int
    at_current_dir, no_replace = -100, 1
    if atomic_rename(at_current_dir, os.fsencode(source), at_current_dir, os.fsencode(target), no_replace):
        error = get_errno()
        raise OSError(error, os.strerror(error), str(target))
