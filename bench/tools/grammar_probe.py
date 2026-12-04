"""Pilote RLE + réduction d'alphabet ; ancres de recherche, pas CDC complet."""
import itertools
import random
import json


def runs(s):
    out = []
    pos = 0
    for v, g in itertools.groupby(s):
        n = sum(1 for _ in g)
        out.append((v, pos, n))
        pos += n
    return out


def reduce(a):
    out = []
    for x, y in zip(a, a[1:]):
        assert x != y
        bit = ((x ^ y) & -(x ^ y)).bit_length() - 1
        out.append(2 * bit + ((y >> bit) & 1))
    return out


def anchors(s):
    r = runs(s)
    a = [x[0] for x in r]
    for _ in range(3):
        a = reduce(a)
    assert all(0 <= x < 6 for x in a)
    assert all(x != y for x, y in zip(a, a[1:]))
    idx = [i + 3 for i in range(1, len(a) - 1) if a[i-1] < a[i] > a[i+1]]
    assert all(2 <= j-i <= 10 for i, j in zip(idx, idx[1:]))
    return [r[i][1] for i in idx], idx, len(r)


def check(s, insert, at):
    a, idx, n = anchors(s)
    b, _, _ = anchors(s[:at] + insert + s[at:])
    # Contextes complets i-4..i+1 strictement séparés de la jonction.
    r = runs(s)
    r2 = runs(s[:at] + insert + s[at:])
    delta = len(insert)

    def safe(rr, aa, lo, hi):
        lookup = {p: i for i, (_, p, _) in enumerate(rr)}
        out = set()
        for p in aa:
            i = lookup[p]
            left = rr[i-4][1]
            _, q, length = rr[i+1]
            right = q + length
            if right < lo:
                out.add(p)
            elif left > hi:
                out.add(p - (hi-lo))
        return out

    x = safe(r, a, at, at)
    y = safe(r2, b, at, at+delta)
    assert x == y, (len(x), len(y), x ^ y)
    return {
        "runs": n, "anchors": len(a),
        "max_run_gap": max((j-i for i, j in zip(idx, idx[1:])), default=None),
        "max_byte_gap": max((j-i for i, j in zip(a, a[1:])), default=None),
        "preserved_safe_anchors": len(x),
    }


def experiment():
    count = 0
    for n in range(1, 10):
        for t in itertools.product(range(3), repeat=n):
            anchors(t)
            count += 1
    rng = random.Random(61094)
    n = 65536
    cases = {
        "random": bytes(rng.randrange(256) for _ in range(n)),
        "zeros": bytes(n),
        "alternating": b"\x00\x01" * (n//2),
        "period17": bytes(i % 17 for i in range(n)),
        "long_run": bytes(rng.randrange(256) for _ in range(4096))
                    + bytes(57344) + bytes(rng.randrange(256) for _ in range(4096)),
    }
    return {"exhaustive": count, "cases": {
        k: check(v, b"X"*127, len(v)//2) for k, v in cases.items()
    }}


if __name__ == "__main__":
    print(json.dumps(experiment(), indent=2))
