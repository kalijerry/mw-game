"""与原生存档的 Fast64 校验互通。"""
from struct import iter_unpack

_MASK = (1 << 64) - 1
_M1 = 0x9E3779B185EBCA87
_M2 = 0xC2B2AE3D27D4EB4F
_M3 = 0x165667B19E3779F9
_M4 = 0x85EBCA77C2B2AE63
_M5 = 0x27D4EB2F165667C5
_SEED = 0x517CC1B727220A95


def _rotate(value, bits):
    value &= _MASK
    return ((value << bits) | (value >> (64 - bits))) & _MASK


def _lane(state, word):
    return (_rotate(state + word * _M2, 31) * _M1) & _MASK


def native_checksum(data, width):
    """兼容 v4 清单引用的旧 32 位和新 64 位校验和。"""
    if width == 8:
        value = 0x811C9DC5
        for byte in data:
            value = ((value ^ byte) * 0x01000193) & 0xFFFFFFFF
        return f'{value:08x}'

    whole = len(data) // 32 * 32
    if whole:
        a, b, c, d = _SEED + _M1 + _M2, _SEED + _M2, _SEED, _SEED - _M1
        for w, x, y, z in iter_unpack('<QQQQ', memoryview(data)[:whole]):
            a, b, c, d = _lane(a, w), _lane(b, x), _lane(c, y), _lane(d, z)
        value = _rotate(a, 1) + _rotate(b, 7) + _rotate(c, 12) + _rotate(d, 18)
        for channel in (a, b, c, d):
            value = ((value ^ _lane(0, channel)) * _M1 + _M4) & _MASK
    else:
        value = (_SEED + _M5) & _MASK

    value = (value + len(data)) & _MASK
    rest = memoryview(data)[whole:]
    words = len(rest) // 8 * 8
    for (word,) in iter_unpack('<Q', rest[:words]):
        value = (_rotate(value ^ _lane(0, word), 27) * _M1 + _M4) & _MASK
    rest = rest[words:]
    if len(rest) >= 4:
        value ^= int.from_bytes(rest[:4], 'little') * _M1 & _MASK
        value = (_rotate(value, 23) * _M2 + _M3) & _MASK
        rest = rest[4:]
    for byte in rest:
        value = (_rotate(value ^ (byte * _M5 & _MASK), 11) * _M1) & _MASK
    value = ((value ^ (value >> 33)) * _M2) & _MASK
    value = ((value ^ (value >> 29)) * _M3) & _MASK
    return f'{value ^ (value >> 32):016x}'
