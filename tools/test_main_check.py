"""tools/ci/main_check.py：主干编不过时找出第一个坏提交。"""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))

import main_check  # noqa: E402


class MainCheckTest(unittest.TestCase):
    def test_the_first_commit_that_fails_is_found_with_few_builds(self):
        commits = [str(n) for n in range(40)]
        for broken in (0, 1, 17, 39):
            built = []

            def good(sha, broken=broken, built=built):
                built.append(sha)
                return int(sha) < broken

            self.assertEqual(main_check.first_bad(commits, good), str(broken))
            self.assertLessEqual(len(built), 6)


if __name__ == "__main__":
    unittest.main()
