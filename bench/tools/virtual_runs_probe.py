"""Experimental periodic extent; not a production codec or wire format."""
from dataclasses import dataclass
import hashlib
import struct

MAX_LENGTH = (1 << 64) - 1
MAX_READ = 1024 * 1024
MAGIC = b'TVR1'
HEADER = struct.Struct('<4sBBQ')


def canonical(pattern):
    p = len(pattern)
    if not 1 <= p <= 64:
        raise ValueError('unsupported motif length')
    if any(p % k == 0 and pattern == pattern[:k] * (p // k)
           for k in range(1, p)):
        raise ValueError('nonprimitive motif')
    return min(pattern[i:] + pattern[:i] for i in range(p))


@dataclass(frozen=True)
class VirtualRun:
    motif: bytes
    phase: int
    length: int

    def __post_init__(self):
        if type(self.motif) is not bytes or self.motif != canonical(self.motif):
            raise ValueError('noncanonical motif')
        if type(self.phase) is not int or not 0 <= self.phase < len(self.motif):
            raise ValueError('invalid phase')
        if type(self.length) is not int or not 2 * len(self.motif) <= self.length <= MAX_LENGTH:
            raise ValueError('invalid length')

    def encode(self):
        return HEADER.pack(MAGIC, len(self.motif), self.phase, self.length) + self.motif

    @classmethod
    def decode(cls, raw):
        if len(raw) < HEADER.size:
            raise ValueError('truncated descriptor')
        magic, p, phase, length = HEADER.unpack_from(raw)
        if magic != MAGIC or not 1 <= p <= 64 or len(raw) != HEADER.size + p:
            raise ValueError('invalid descriptor')
        return cls(bytes(raw[HEADER.size:]), phase, length)

    def read(self, offset, size):
        if (type(offset) is not int or type(size) is not int or
                not 0 <= offset <= self.length or not 0 <= size <= MAX_READ or
                size > self.length - offset):
            raise ValueError('invalid read range')
        p = len(self.motif)
        start = (self.phase + offset) % p
        return (self.motif * ((start + size + p - 1) // p))[start:start + size]

    def content_sha256(self, block=MAX_READ):
        if type(block) is not int or not 1 <= block <= MAX_READ:
            raise ValueError('invalid block size')
        h = hashlib.sha256()
        for start in range(0, self.length, block):
            h.update(self.read(start, min(block, self.length - start)))
        return h.hexdigest()
