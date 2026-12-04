"""Pilote expérimental : région périodique entière et hiérarchie bornée."""
from dataclasses import dataclass
from hashlib import sha256
from itertools import product
import json
import random


def period(data):
    if not data:
        return 0
    pi = [0] * len(data)
    for i in range(1, len(data)):
        j = pi[i-1]
        while j and data[i] != data[j]:
            j = pi[j-1]
        if data[i] == data[j]:
            j += 1
        pi[i] = j
    return len(data) - pi[-1]


def describe(data, max_period=64):
    p = period(data)
    if not p or p > max_period or len(data) < 2*p:
        return None
    pattern = data[:p]
    shift = min(range(p), key=lambda i: pattern[i:]+pattern[:i])
    motif = pattern[shift:]+pattern[:shift]
    return motif, (-shift) % p, len(data)


def expand(desc):
    motif, phase, size = desc
    return (motif * ((phase+size+len(motif)-1)//len(motif)))[phase:phase+size]


def materialize(desc, cap):
    motif, phase, size = desc
    p = len(motif)
    if cap < p:
        raise ValueError('cap below period')
    prefix = min(size, (-phase) % p)
    data = expand(desc)
    pos = 0
    if prefix:
        yield data[:prefix]
        pos = prefix
    step = (cap//p)*p
    while pos < size:
        end = min(pos+step, size)
        yield data[pos:end]
        pos = end


@dataclass(frozen=True)
class Node:
    start: int
    end: int
    identity: bytes


def hierarchy(data, cap=256, rounds=16):
    """Fusion locale à nombre de passes fixé ; aucune garantie de progression."""
    nodes = [Node(i,i+1,sha256(bytes([x])).digest()) for i,x in enumerate(data)]
    counts = [len(nodes)]
    for r in range(rounds):
        colors = [sha256(b'pair-v1'+r.to_bytes(4,'little')+x.identity).digest()[0]&1 for x in nodes]
        out = []
        i = 0
        while i < len(nodes):
            a = nodes[i]
            if i+1 < len(nodes) and colors[i]==0 and colors[i+1]==1 and nodes[i+1].end-a.start<=cap:
                b = nodes[i+1]
                out.append(Node(a.start,b.end,sha256(data[a.start:b.end]).digest()))
                i += 2
            else:
                out.append(a)
                i += 1
        nodes = out
        counts.append(len(nodes))
    assert b''.join(data[x.start:x.end] for x in nodes)==data
    assert all(0<x.end-x.start<=cap and x.identity==sha256(data[x.start:x.end]).digest() for x in nodes)
    return nodes, counts


def experiment():
    words = 0
    for n in range(1,11):
        for bits in product(range(2),repeat=n):
            data = bytes(bits)
            p = period(data)
            assert p == next(k for k in range(1,n+1) if data[k:]==data[:-k])
            d = describe(data)
            if d:
                assert expand(d)==data
                for cap in (len(d[0]), len(d[0])+1, 16):
                    chunks = list(materialize(d,cap))
                    assert b''.join(chunks)==data and all(0<len(c)<=cap for c in chunks)
            words += 1
    cases = {}
    for p in (1,2,17,63):
        motif=bytes(range(p))
        data=(motif*100000)[:65536]
        base=describe(data)
        moved=describe(data[1:])
        assert base and moved and base[0]==moved[0]
        a=list(materialize(base,4096)); b=list(materialize(moved,4096))
        assert b''.join(a)==data and b''.join(b)==data[1:]
        common=set(a)
        cases[str(p)]={'motif_bytes':len(base[0]),'base_chunks':len(a),'suffix_chunks':len(b),'suffix_reused_bytes':sum(len(c) for c in b if c in common),'suffix_bytes':len(data)-1,'max_chunk':max(map(len,a+b))}
    rng=random.Random(61095)
    hier={}
    for label,data in [('random',bytes(rng.randrange(256) for _ in range(8192))),('constant',bytes(8192)),('period17',bytes(i%17 for i in range(8192)))]:
        nodes,counts=hierarchy(data)
        hier[label]={'initial':counts[0],'final':counts[-1],'max_bytes':max(x.end-x.start for x in nodes)}
    return {'exhaustive_words':words,'periodic':cases,'hierarchy':hier}


if __name__=='__main__':
    print(json.dumps(experiment(),indent=2))
