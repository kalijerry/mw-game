"""线程只发布最新进度和最终结果，主线程读取后刷新窗口。"""
from dataclasses import dataclass
from threading import Lock
from time import monotonic


@dataclass(frozen=True)
class Progress:
    text: str
    percent: float
    reported: float | None = None


@dataclass(frozen=True)
class Outcome:
    value: object = None
    error: str | None = None


class Activity:
    def __init__(self, text, percent, *, clock=monotonic):
        self._clock = clock
        self._started = clock()
        self._lock = Lock()
        self._progress = Progress(text, percent)
        self._outcome = None

    def report(self, text, percent):
        with self._lock:
            progress = self._progress
            if self._outcome is None and (progress.text, progress.percent) != (text, percent):
                self._progress = Progress(text, percent, self._clock())

    def run(self, task):
        try:
            outcome = Outcome(value=task(self.report))
        except BaseException as exc:
            outcome = Outcome(error=str(exc) or type(exc).__name__)
        with self._lock:
            self._outcome = outcome

    def snapshot(self):
        with self._lock:
            return self._progress, self._outcome

    def timing(self, progress, active):
        now = self._clock()
        minutes, seconds = divmod(int(now - self._started), 60)
        total = f'{minutes} 分 {seconds} 秒' if minutes else f'{seconds} 秒'
        text = f'已用时 {total}'
        if active:
            if progress.reported is None:
                text += f'  ·  等待首次进度 {int(now - self._started):,} 秒'
            else:
                text += f'  ·  上次进度在 {int(now - progress.reported):,} 秒前'
            text += '  ·  可最小化窗口'
        return text
