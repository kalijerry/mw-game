"""命名检查的快速初筛：整个文件一次算完，只有可能命中的文件才逐行复核。

只会多报、不会漏报：返回 False 时逐行匹配一定没有命中。每个进程记住查过的片段，
重复内容（模型原件里的大量数值）只算一次摘要。
"""

import base64
import binascii
from functools import lru_cache
import hashlib
import re

RUNS = re.compile(r"[a-z0-9]+")
NOT_ASCII_ALNUM = bytes(b for b in range(128) if not chr(b).isalnum())
PNG_DATA = re.compile(r"(data:image/png;base64,)([A-Za-z0-9+/]+={0,2})")
SEEN_LIMIT = 2_000_000


def without_images(text):
    """略过模型原件里内嵌的贴图字节（单独的 .png 文件同样不查），不是 PNG 的内容照常检查。"""
    def strip(found):
        try:
            data = base64.b64decode(found[2], validate=True)
        except binascii.Error:
            return found[0]
        return found[1] if data.startswith(b"\x89PNG\r\n\x1a\n") else found[0]

    return PNG_DATA.sub(strip, text)


class Screen:
    """对归一化后的整份文本判断是否可能命中。rules 是长度到十六进制摘要集合的表。"""

    def __init__(self, rules, limit=SEEN_LIMIT):
        digests = {length: {bytes.fromhex(d) for d in found} for length, found in rules.items()}
        self.short = {n: d for n, d in digests.items() if n <= 3}
        self.long = {n: d for n, d in digests.items() if n > 3}
        self.width = max(self.long, default=0)
        self.limit = limit
        self.pieces = set()
        self.tokens = set()

    def hit(self, tokens, digests):
        sha = hashlib.sha256
        return any(sha(token.encode()).digest() in digests for token in tokens)

    def may_match(self, text):
        """text 必须已经过与逐行匹配相同的归一化。"""
        if text.isascii():
            word = text.encode().translate(None, NOT_ASCII_ALNUM).decode()
        else:
            word = "".join(filter(str.isalnum, text))
        return self.long_hit(word) or self.short_hit(text, word)

    def long_hit(self, word):
        width = self.width
        new = {word[i:i + width] for i in range(len(word))} if width else set()
        new -= self.pieces
        for length, digests in self.long.items():
            if self.hit({piece[:length] for piece in new if len(piece) >= length}, digests):
                return True
        if len(self.pieces) > self.limit:
            self.pieces.clear()
        self.pieces |= new
        return False

    def short_hit(self, text, word):
        """短缩写按独立的词匹配：只可能是首尾都落在英数段边界上的连续整段。"""
        if not self.short:
            return False
        longest = max(self.short)
        runs = RUNS.findall(text)
        found = set()
        for extra in range(longest):
            joined = runs if not extra else map("".join, zip(*(runs[i:] for i in range(extra + 1))))
            found.update(token for token in joined if len(token) <= longest)
        # 含非英数单字节字符的短词不看边界，逐个窗口查。
        if not word.isascii():
            for length in self.short:
                windows = {word[i:i + length] for i in range(len(word) - length + 1)}
                found.update(token for token in windows if not token.isascii())
        found -= self.tokens
        for length, digests in self.short.items():
            if self.hit((token for token in found if len(token) == length), digests):
                return True
        if len(self.tokens) > self.limit:
            self.tokens.clear()
        self.tokens |= found
        return False


@lru_cache(maxsize=4)
def cached(rules):
    return Screen(dict(rules))


def screen_for(rules):
    """同一进程的各批次共用一个初筛，查过的片段不再算。"""
    return cached(tuple(sorted((length, frozenset(found)) for length, found in rules.items())))
