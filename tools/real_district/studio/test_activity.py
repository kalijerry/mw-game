from threading import Event, Thread
from unittest import TestCase

from .activity import Activity


class ActivityTest(TestCase):
    def test_waiting_reports_elapsed_without_changing_percent(self):
        now = 10
        work = Activity('准备生成街区', 0, clock=lambda: now)
        progress, outcome = work.snapshot()
        now = 18
        self.assertIsNone(outcome)
        self.assertIn('等待首次进度 8 秒', work.timing(progress, True))
        work.report('写入区块柱 400 / 10,000', 44)
        now = 80
        work.report('写入区块柱 400 / 10,000', 44)
        progress, outcome = work.snapshot()
        self.assertEqual(progress.percent, 44)
        self.assertIsNone(outcome)
        self.assertIn('已用时 1 分 10 秒', work.timing(progress, True))
        self.assertIn('上次进度在 62 秒前', work.timing(progress, True))
        work.report('写入区块柱 401 / 10,000', 44)
        self.assertIn('上次进度在 0 秒前', work.timing(work.snapshot()[0], True))

    def test_keeps_only_latest_report_and_seals_terminal_outcome(self):
        work = Activity('准备生成街区', 0)
        holding = Event()
        release = Event()

        def task(update):
            for n in range(10_000):
                update(f'生成 {n}', 50)
            holding.set()
            release.wait(5)
            raise ValueError('本机缺少图块')

        worker = Thread(target=work.run, args=(task,), daemon=True)
        worker.start()
        try:
            self.assertTrue(holding.wait(5))
            progress, result = work.snapshot()
            self.assertEqual(progress.text, '生成 9999')
            self.assertIsNone(result)
        finally:
            release.set()
            worker.join(5)
        work.report('迟到的消息', 100)
        progress, result = work.snapshot()
        self.assertEqual(result.error, '本机缺少图块')
        self.assertEqual(progress.percent, 50)

    def test_none_can_be_successful_and_failure_has_a_message(self):
        work = Activity('准备生成街区', 0)
        work.run(lambda _: None)
        _, result = work.snapshot()
        self.assertIsNone(result.error)
        self.assertIsNone(result.value)

        def stop(_):
            raise SystemExit()

        other = Activity('准备生成街区', 0)
        other.run(stop)
        self.assertEqual(other.snapshot()[1].error, 'SystemExit')
