"""Validate and rebuild only the gutters of the six-level static world atlas.

The shader uses 960/2048 of each tile, with 32 texels of padding at mip 0.
Slot zero repeats; the other authored slots use edge padding. Downsampling a
padded image preserves periodic gutters exactly, but averages clamped gutters
against a different footprint than the final edge texel. Re-pad each mip.
The operation preserves every interior texel, including AO, roughness and metal.
Input is never mutated. Output must be a new file.
"""
import argparse
import hashlib
import json
from pathlib import Path
import numpy as np

SIDES = (2048, 1024, 512, 256, 128, 64)
SIZE = sum(n*n*4 for n in SIDES)


def levels(raw):
    if len(raw) != SIZE:
        raise ValueError(f"expected {SIZE} bytes, got {len(raw)}")
    offset = 0
    for level, side in enumerate(SIDES):
        size = side*side*4
        yield level, np.frombuffer(raw, np.uint8, count=size, offset=offset).reshape(side,side,4)
        offset += size


def tile(a, slot):
    h = a.shape[0]//2
    row,col = divmod(slot,2)
    return a[row*h:(row+1)*h,col*h:(col+1)*h]


def repair(raw):
    candidate = bytearray(raw)
    report = []
    for (level, before), (_, after) in zip(levels(raw),levels(candidate)):
        p = 32 >> level
        for slot in range(4):
            src = tile(before,slot)
            dst = tile(after,slot)
            core = src[p:-p,p:-p]
            expected = np.pad(core,((p,p),(p,p),(0,0)),mode="wrap" if slot==0 else "edge")
            error = np.abs(src.astype(np.int16)-expected.astype(np.int16))
            dst[...] = expected
            assert np.array_equal(dst[p:-p,p:-p],core)
            report.append({"mip":level,"slot":slot,"padding":p,"changed_texels":int(np.any(error,axis=2).sum()),"max_channel_error":int(error.max())})
    return candidate, report


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def self_test():
    raw = bytearray(SIZE)
    for level,a in levels(raw):
        p = 32 >> level
        for slot in range(4):
            t = tile(a,slot)
            h = t.shape[0]-2*p
            yy,xx = np.indices((h,h))
            t[p:-p,p:-p] = np.stack(((xx+slot*61)%256,(yy+slot*47)%256,(xx+yy)%256,np.full((h,h),slot*83)),axis=2)
            # Distinct saturated poison in each gutter, never in the core.
            t[:p] = 255-slot
    repaired, report = repair(bytes(raw))
    assert len(report)==24 and all(x["changed_texels"] for x in report)
    again, audit = repair(repaired)
    assert repaired == again and not any(x["changed_texels"] for x in audit)
    assert len(repaired)==SIZE
    for invalid in (b"",bytes(raw[:-1]),bytes(raw)+b"x"):
        try: repair(invalid)
        except ValueError: pass
        else: raise AssertionError("invalid byte count accepted")
    print("PASS: 24 tile/mip pairs; exact cores; idempotent; malformed input rejected")


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("input",type=Path,nargs="?")
    ap.add_argument("--output",type=Path)
    ap.add_argument("--self-test",action="store_true")
    args=ap.parse_args()
    if args.self_test:
        self_test()
        if args.input is None: return
    if args.input is None: ap.error("input required")
    raw=args.input.read_bytes()
    repaired, report=repair(raw)
    if args.output:
        with args.output.open("xb") as file: file.write(repaired)
    assert sha(args.input.read_bytes())==sha(raw), "source changed during audit"
    print(json.dumps({"input_sha256":sha(raw),"candidate_sha256":sha(repaired),"bytes":len(raw),"changed_texels":sum(x["changed_texels"] for x in report),"tiles":report},indent=2))

if __name__=="__main__": main()
