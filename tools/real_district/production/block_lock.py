"""对同一版城市分块缓存只允许一个写入者，进程退出自动释放。"""
from contextlib import contextmanager
import os


@contextmanager
def writer(folder):
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / 'blocks.lock'
    if path.is_symlink():
        raise ValueError('分块锁不能是链接')
    with path.open('a+b') as lock:
        try:
            if os.name == 'nt':
                import msvcrt
                lock.seek(0)
                msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
            else:
                import fcntl
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as exc:
            raise ValueError('当前版本的城市分块目录无法独占，请检查是否已有制作任务') from exc
        yield
