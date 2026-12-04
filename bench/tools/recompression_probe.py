"""Bounded-period oracle and globally partitioned weighted recompression."""
from collections import Counter, defaultdict
from itertools import groupby, product
import random
import json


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


def internal_runs(data, bound=64):
    """All maximal runs with minimal period <= bound; half-open intervals."""
    result = []
    for p in range(1, min(bound, len(data)//2)+1):
        start = p
        for i in range(p, len(data)+1):
            if i < len(data) and data[i] == data[i-p]:
                continue
            if i-start >= p:
                left = start-p
                if period(data[left:i]) == p:
                    result.append((left, i, p))
            start = i+1
    return sorted(result)


def oracle(data, bound):
    result = []
    n = len(data)
    for a in range(n):
        for b in range(a+2,n+1):
            s = data[a:b]
            p = next(k for k in range(1,len(s)+1) if s[k:]==s[:-k])
            if p>bound or 2*p>len(s):
                continue
            if a and data[a-1]==data[a+p-1]:
                continue
            if b<n and data[b]==data[b-p]:
                continue
            result.append((a,b,p))
    return sorted(result)


def blocks(nodes, cap):
    result = []
    for token, g in groupby(nodes):
        count = sum(1 for _ in g)
        q = cap//len(token)
        while count:
            take = min(count,q)
            result.append(token*take)
            count -= take
    return result


def partition(edges):
    # Conditional expectation, scaled by four; unassigned probabilities = 1/2.
    adjacent = defaultdict(list)
    for (a,b), count in edges.items():
        adjacent[a].append((a,b,count))
        adjacent[b].append((a,b,count))
    color = {}
    def contribution(a,b,n):
        return n*(1 if a not in color else 2*(color[a]==0))*(1 if b not in color else 2*(color[b]==1))
    for token in sorted(adjacent):
        color[token] = 0
        left = sum(contribution(*edge) for edge in adjacent[token])
        color[token] = 1
        right = sum(contribution(*edge) for edge in adjacent[token])
        color[token] = int(right>left)
    return color


def phase(nodes,cap):
    b = blocks(nodes,cap)
    edges = Counter((x,y) for x,y in zip(b,b[1:]) if x!=y and len(x)+len(y)<=cap)
    color = partition(edges)
    out = []
    i = merged = 0
    while i<len(b):
        x = b[i]
        if i+1<len(b):
            y = b[i+1]
            if len(x)+len(y)<=cap and color.get(x)==0 and color.get(y)==1:
                out.append(x+y)
                i += 2
                merged += 1
                continue
        out.append(x)
        i += 1
    eligible = sum(edges.values())
    assert 4*merged>=eligible
    return out, eligible, merged


def recompress(data,cap):
    if cap<1:
        raise ValueError('invalid cap')
    nodes = [bytes([x]) for x in data]
    rounds = []
    while True:
        out,e,m = phase(nodes,cap)
        rounds.append((len(nodes),len(out),e,m))
        assert b''.join(out)==data and all(0<len(x)<=cap for x in out)
        if len(out)==len(nodes):
            assert all(len(x)+len(y)>cap for x,y in zip(out,out[1:]))
            assert len(out)<=2*len(data)//cap+1
            return out,rounds
        nodes = out


def experiment():
    words=0
    for n in range(1,11):
        for t in product(range(2),repeat=n):
            data=bytes(t)
            assert internal_runs(data,4)==oracle(data,4)
            for cap in (1,2,4,8):
                recompress(data,cap)
            words+=1
    rng=random.Random(61096)
    cases={
        'random':bytes(rng.randrange(256) for _ in range(8192)),
        'constant':bytes(8192),
        'period17':bytes(i%17 for i in range(8192)),
        'mixed':bytes(rng.randrange(256) for _ in range(1024))+b'abc'*2048+bytes(rng.randrange(256) for _ in range(1024)),
    }
    rows={}
    for name,data in cases.items():
        runs=internal_runs(data,64)
        nodes,rounds=recompress(data,256)
        rows[name]={'runs':len(runs),'longest_run':max((b-a for a,b,p in runs),default=0),'nodes':len(nodes),'min':min(map(len,nodes)),'max':max(map(len,nodes)),'rounds':len(rounds),'first_phase':rounds[0]}
    prefix=bytes([0,1])*32
    def cutset(nodes):
        pos=0; result=set()
        for x in nodes:
            pos+=len(x); result.add(pos)
        return result
    witness=None
    for suffix in product(range(3),repeat=5):
        x=prefix+bytes(suffix)*32
        y=prefix+bytes(reversed(suffix))*32
        xa,*_=phase([bytes([v]) for v in x],2)
        ya,*_=phase([bytes([v]) for v in y],2)
        diff=sorted((cutset(xa)^cutset(ya)) & set(range(1,32)))
        if diff:
            witness={'suffix':list(suffix),'different_prefix_cuts':diff}
            break
    assert witness is not None
    return {'exhaustive_words':words,'recompression_checks':4*words,'cases':rows,'nonlocal_witness':witness}


if __name__=='__main__':
    print(json.dumps(experiment(),indent=2))
