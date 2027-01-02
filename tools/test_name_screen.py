import base64
import random
import unittest

import check_names as names
from name_screen import Screen, without_images


class ScreenTests(unittest.TestCase):
    words = ("qz", "q8y", "甲乙", "zq403x", "示例名称", "abcdefghij")
    rules = {}
    for word in words:
        rules.setdefault(len(word), set()).add(names.fingerprint(word))

    def test_never_misses_a_line_match(self):
        pick = random.Random(7)
        parts = [*self.words, "q", "z", "8", "y", "a", "甲", "乙", " ", "-", "_", "\n", "é", "４", "%71", "&#122;"]
        shared = Screen(self.rules, limit=50)
        hits = 0
        for _ in range(4000):
            text = "".join(pick.choice(parts) for _ in range(pick.randint(1, 12)))
            exact = any(names.matches(line, self.rules) for line in text.splitlines())
            hits += exact
            if exact:
                self.assertTrue(Screen(self.rules).may_match(names.normalize(text)), repr(text))
                self.assertTrue(shared.may_match(names.normalize(text)), repr(text))
            else:
                shared.may_match(names.normalize(text))
        self.assertGreater(hits, 100)

    def test_clean_text_and_embedded_short_words_are_skipped(self):
        screen = Screen(self.rules)
        for _ in range(2):
            self.assertFalse(screen.may_match("aqzb mq8yn zq403 甲 丙乙"))

    def test_only_real_png_payloads_are_dropped(self):
        png = base64.b64encode(b"\x89PNG\r\n\x1a\n" + b"pixels").decode()
        other = base64.b64encode(b"plain text zq403x").decode()
        prefix = "data:image/png;base64,"
        self.assertEqual(without_images(f'"{prefix}{png}"'), f'"{prefix}"')
        for value in (other, "zq403x"):
            self.assertEqual(without_images(prefix + value), prefix + value)


if __name__ == "__main__":
    unittest.main()
