"""Optional local comparison; requires system libzstd, not a CI dependency."""
import ctypes as C
import ctypes.util
import tracemalloc
import random
import json
from virtual_runs_probe import VirtualRun

z = C.CDLL(ctypes.util.find_library('zstd'))
z.ZSTD_compressBound.argtypes = [C.c_size_t]
z.ZSTD_compressBound.restype = C.c_size_t
z.ZSTD_compress.argtypes = [C.c_void_p, C.c_size_t, C.c_void_p, C.c_size_t, C.c_int]
z.ZSTD_compress.restype = C.c_size_t
z.ZSTD_isError.argtypes = [C.c_size_t]
z.ZSTD_isError.restype = C.c_uint
z.ZSTD_versionString.restype = C.c_char_p
N = 64 * 1024 * 1024
chunk = 128 * 1024
rows = []
for p in (1, 4, 17, 63):
    r = VirtualRun(bytes(range(p)), p-1, N)
    distinct = {r.read(i, min(chunk, N-i)) for i in range(0, N, chunk)}
    sizes = []
    for b in distinct:
        out = C.create_string_buffer(z.ZSTD_compressBound(len(b)))
        n = z.ZSTD_compress(out, len(out), b, len(b), 3)
        assert not z.ZSTD_isError(n)
        sizes.append(n)
    rows.append(dict(period=p, descriptor=len(r.encode()), unique_chunks=len(distinct),
                     zstd_payload=sum(sizes), refs=N//chunk,
                     model=sum(sizes)+36*(N//chunk)+48*len(distinct)))
r = VirtualRun(bytes(range(63)), 62, 1 << 40)
rng = random.Random(61099)
tracemalloc.start()
for i in range(1000):
    b = r.read(rng.randrange(r.length-4096), 4096)
current, peak = tracemalloc.get_traced_memory()
tracemalloc.stop()
print(json.dumps(dict(zstd=z.ZSTD_versionString().decode(), rows=rows,
                      peak_traced_bytes=peak), indent=2))
