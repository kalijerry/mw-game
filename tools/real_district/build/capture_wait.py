"""等待离屏子进程，只有已写出完整末尾块的图片才计入进度。"""
from pathlib import Path
import subprocess
from time import monotonic

if __package__:
    from .progress import active, status
else:
    from progress import active, status

END = b'\0\0\0\0IEND\xaeB\x60\x82'


def finished(path):
    try:
        with Path(path).open('rb') as image:
            image.seek(-len(END), 2)
            return image.read() == END
    except OSError:
        return False


def capture(command, paths, timeout, **options):
    if not active():
        subprocess.run(command, timeout=timeout, check=True, **options)
        return
    start = monotonic()
    done = -1
    with subprocess.Popen(command, **options) as child:
        try:
            while True:
                count = sum(map(finished, paths))
                if count != done:
                    done = count
                    status(f'离屏渲染 · 已出图 {count} / {len(paths)}', 68 + 18*count//len(paths))
                remaining = 1 if timeout is None else timeout - (monotonic()-start)
                if remaining <= 0:
                    raise subprocess.TimeoutExpired(command, timeout)
                try:
                    code = child.wait(timeout=min(.5, remaining))
                except subprocess.TimeoutExpired:
                    continue
                if code:
                    raise subprocess.CalledProcessError(code, command)
                break
        except BaseException:
            if child.poll() is None:
                child.kill()
            raise
    if done < len(paths) and all(map(finished, paths)):
        status(f'离屏渲染 · 已出图 {len(paths)} / {len(paths)}', 86)
