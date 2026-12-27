import unittest
from unittest import mock

import merge_generated


class SettleLocksTest(unittest.TestCase):
    def test_locks_wait_for_their_manifests(self):
        unmerged = ["Cargo.lock", "crates/x/Cargo.toml"]
        self.assertEqual(merge_generated.settle_locks(unmerged), unmerged)

    def test_locks_are_rebuilt_from_the_main_side(self):
        with mock.patch.object(merge_generated, "git") as git, mock.patch("subprocess.run") as run:
            left = merge_generated.settle_locks(["client/Cargo.lock", "a.rs"])
        self.assertEqual(left, ["a.rs"])
        self.assertEqual(git.call_args_list[0].args, ("checkout", "--theirs", "--", "client/Cargo.lock"))
        self.assertEqual(run.call_args.kwargs["cwd"], merge_generated.ROOT / "client")


if __name__ == "__main__":
    unittest.main()
