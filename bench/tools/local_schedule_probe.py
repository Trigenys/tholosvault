"""Fixed partition schedule, exact keys, bounded recompression pilot."""
from recompression_probe import blocks
from itertools import product
import random
import json


def color(token, bit):
    v = int.from_bytes(b'\x01' + token, 'big')
    return (v >> bit) & 1


def local_recompress(data,cap):
    if cap < 1:
        raise ValueError('invalid cap')
    nodes=[bytes([v]) for v in data]
    # Any unequal pair differs in at least one of these bits.
    # Sweep ends early at saturation only; output here is not claimed local.
    slots=2*(8*cap+1)
    sweeps=phases=0
    while True:
        before=len(nodes)
        for bit in range(8*cap+1):
            for orientation in (0,1):
                b=blocks(nodes,cap)
                out=[]
                i=0
                while i<len(b):
                    x=b[i]
                    if i+1<len(b):
                        y=b[i+1]
                        if len(x)+len(y)<=cap and color(x,bit)==orientation and color(y,bit)!=orientation:
                            out.append(x+y)
                            i+=2
                            continue
                    out.append(x)
                    i+=1
                nodes=out
                phases+=1
                if all(len(x)+len(y)>cap for x,y in zip(nodes,nodes[1:])):
                    assert b''.join(nodes)==data
                    assert len(nodes)<=2*len(data)//cap+1
                    return nodes, phases
        sweeps+=1
        assert phases==sweeps*slots
        assert len(nodes)<before, 'nonprogress sweep with eligible pair'


def experiment():
    count=0
    for n in range(1,9):
        for t in product(range(2),repeat=n):
            data=bytes(t)
            for cap in (1,2,4,8):
                local_recompress(data,cap)
                count+=1
    rng=random.Random(61096)
    cases={
        'random':bytes(rng.randrange(256) for _ in range(8192)),
        'constant':bytes(8192),
        'period17':bytes(i%17 for i in range(8192)),
        'mixed':bytes(rng.randrange(256) for _ in range(1024))+b'abc'*2048+bytes(rng.randrange(256) for _ in range(1024)),
    }
    rows={}
    for name,data in cases.items():
        nodes,phases=local_recompress(data,256)
        rows[name]={'nodes':len(nodes),'min':min(map(len,nodes)),'max':max(map(len,nodes)),'phases':phases}
    return {'checks':count,'cases':rows}


if __name__=='__main__':
    print(json.dumps(experiment(),indent=2))
