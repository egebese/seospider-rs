"""Reference implementation of the two libraries the Spider uses for near duplicates.

org.codelibs.minhash 0.5.0 calls MinHash.createAnalyzer(2, 0, 128) and
com.google.common.hash.Hashing.murmur3_128(seed). This reproduces both exactly so the Rust
port can be checked against independently computed bytes.
"""
M64 = (1 << 64) - 1
C1 = 0x87C37B91114253D5
C2 = 0x4CF5AD432745937F


def _rotl(x, r):
    return ((x << r) | (x >> (64 - r))) & M64


def _fmix64(k):
    k &= M64
    k ^= k >> 33
    k = (k * 0xFF51AFD7ED558CCD) & M64
    k ^= k >> 33
    k = (k * 0xC4CEB9FE1A85EC53) & M64
    k ^= k >> 33
    return k


def _mix_k1(k):
    k = (k * C1) & M64
    k = _rotl(k, 31)
    return (k * C2) & M64


def _mix_k2(k):
    k = (k * C2) & M64
    k = _rotl(k, 33)
    return (k * C1) & M64


def murmur3_128(data: bytes, seed: int) -> bytes:
    """Guava's Hashing.murmur3_128(seed).hashBytes(data)."""
    h1 = seed & M64
    h2 = seed & M64
    n = len(data)
    full = n - (n % 16)
    for i in range(0, full, 16):
        k1 = int.from_bytes(data[i:i + 8], 'little')
        k2 = int.from_bytes(data[i + 8:i + 16], 'little')
        h1 ^= _mix_k1(k1)
        h1 = _rotl(h1, 27)
        h1 = (h1 + h2) & M64
        h1 = (h1 * 5 + 0x52DCE729) & M64
        h2 ^= _mix_k2(k2)
        h2 = _rotl(h2, 31)
        h2 = (h2 + h1) & M64
        h2 = (h2 * 5 + 0x38495AB5) & M64
    tail = data[full:]
    k1 = k2 = 0
    if tail:
        # Guava's processRemaining: <8 bytes go to k1, the rest to k2, little-endian.
        if len(tail) > 8:
            k2 = int.from_bytes(tail[8:], 'little')
            k1 = int.from_bytes(tail[:8], 'little')
        else:
            k1 = int.from_bytes(tail, 'little')
    h1 ^= _mix_k1(k1)
    h2 ^= _mix_k2(k2)
    h1 ^= n
    h2 ^= n
    h1 = (h1 + h2) & M64
    h2 = (h2 + h1) & M64
    h1 = _fmix64(h1)
    h2 = _fmix64(h2)
    h1 = (h1 + h2) & M64
    h2 = (h2 + h1) & M64
    return h1.to_bytes(8, 'little') + h2.to_bytes(8, 'little')


def unencoded_chars(s: str) -> bytes:
    """Guava putUnencodedChars: each UTF-16 code unit as a little-endian short."""
    return s.encode('utf-16-le')


def signature(text: str, hash_bit: int = 2, num: int = 128, seed: int = 0) -> bytes:
    # The Spider returns new byte[0] before minhashing when the text is empty.
    if not text:
        return b""
    mins = [M64] * num
    for term in text.split():
        data = unencoded_chars(term)
        for i in range(num):
            v = int.from_bytes(murmur3_128(data, seed + i)[:8], 'little')
            if v < mins[i]:
                mins[i] = v
    # low hash_bit bits of each minimum, packed LSB-first into bytes
    bits = []
    for v in mins:
        for j in range(hash_bit):
            bits.append((v >> j) & 1)
    out = bytearray((len(bits) + 7) // 8)
    for idx, b in enumerate(bits):
        if b:
            out[idx // 8] |= 1 << (idx % 8)
    return bytes(out)


def compare(a: bytes, b: bytes) -> float:
    if len(a) != len(b):
        return 0.0
    same = sum(bin((x ^ y) & 0xFF).count('1') for x, y in zip(a, b))
    total = len(a) * 8
    return (total - same) / total


def spider_percent(a: bytes, b: bytes) -> int:
    if not a or not b:
        return 100
    sim = min(max(compare(a, b), 0.5), 1.0)
    return round(200.0 * (sim - 0.5))


if __name__ == '__main__':
    # Guava sanity: murmur3_128(0) of "" is all zeros.
    assert murmur3_128(b'', 0) == b'\x00' * 16, murmur3_128(b'', 0).hex()
    a = "the quick brown fox jumps over the lazy dog today"
    b = "the quick brown fox jumps over the lazy dog today!"
    c = "completely unrelated text about gardening and tomatoes"
    sa, sb, sc = signature(a), signature(b), signature(c)
    print('sig len', len(sa))
    print('a vs b', spider_percent(sa, sb), 'raw', round(compare(sa, sb), 4))
    print('a vs c', spider_percent(sa, sc), 'raw', round(compare(sa, sc), 4))
    print('sig(a) =', sa.hex())
    for label, t in [
        ("", ""),
        ("one", "one"),
        ("the quick brown fox", "the quick brown fox"),
        ("hello world", "hello world"),
        ("hello there", "hello there"),
    ]:
        print(f'{label!r:22} sig={signature(t).hex()}')
