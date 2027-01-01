"""按工作线程上报实际完成量。批处理没有订阅者时保持静默。"""
from contextlib import contextmanager
from contextvars import ContextVar
from time import monotonic

_sink = ContextVar('district_progress', default=None)


@contextmanager
def tracking(update):
    token = _sink.set(update)
    try:
        yield
    finally:
        _sink.reset(token)


def active():
    return _sink.get() is not None


def status(text, percent):
    send = _sink.get()
    if send is not None:
        send(text, percent)


def counted(items, total, label, start, end):
    """调用方处理完一项后才累计，长批次限频，异常退出不报完成。"""
    send = _sink.get()
    if send is None or not total:
        yield from items
        return
    last = monotonic()
    send(f'{label} 0 / {total:,}', start)
    for done, item in enumerate(items, 1):
        yield item
        if done == total or monotonic()-last >= .4:
            send(f'{label} {done:,} / {total:,}', start+(end-start)*done//total)
            last = monotonic()
