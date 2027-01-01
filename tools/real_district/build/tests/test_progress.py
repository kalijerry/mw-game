"""后台任务进度只统计已完成的条目和完整图片。"""
from pathlib import Path
from subprocess import TimeoutExpired
from tempfile import TemporaryDirectory
from unittest import TestCase
from unittest.mock import patch

from tools.real_district.build import capture_wait, progress


class ProgressTest(TestCase):
    def test_counting_exception_and_cleanup(self):
        seen = []
        with self.assertRaises(RuntimeError), progress.tracking(lambda *a: seen.append(a)):
            for item in progress.counted([1, 2], 2, '建筑', 37, 42):
                if item == 2:
                    raise RuntimeError()
        self.assertFalse(progress.active())
        self.assertNotIn(('建筑 2 / 2',42),seen)
        with progress.tracking(lambda *a: seen.append(a)):
            self.assertEqual(list(progress.counted(range(5),5,'建筑',37,42)),list(range(5)))
        self.assertEqual(seen[-1],('建筑 5 / 5',42))

    def test_capture_waits_for_end_and_kills_on_timeout(self):
        with TemporaryDirectory() as work, patch.object(capture_wait.subprocess, 'Popen') as launch:
            output = Path(work)/'scene.png'
            output.write_bytes(b'partial')
            child = launch.return_value.__enter__.return_value
            child.wait.return_value = 0
            seen = []
            with progress.tracking(lambda *a: seen.append(a)):
                capture_wait.capture(['client'],[output],5)
                self.assertEqual(seen[-1][1],68)
                output.write_bytes(b'png'+capture_wait.END)
                capture_wait.capture(['client'],[output],5)
                self.assertEqual(seen[-1][1],86)
                child.poll.return_value = None
                with self.assertRaises(TimeoutExpired):
                    capture_wait.capture(['client'],[output],0)
                child.kill.assert_called_once()
