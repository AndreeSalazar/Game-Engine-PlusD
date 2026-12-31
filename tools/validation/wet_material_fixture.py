#!/usr/bin/env python3
"""Synthetic PlusD wet material chart; no external assets or existing project edits."""
import argparse
import json
import math
from pathlib import Path

SIZE = 22_364_160
# RG normals flat, B roughness, A metallic. Same diffuse RGB on all four slots.
SURFACE = [(128,128,217,0), (128,128,51,255), (128,128,166,255), (128,128,115,0)]
COLOR = [(128,128,128,255)] * 4

def write_atlas(path, tiles):
    with path.open("xb") as f:
        for side in (2048,1024,512,256,128,64):
            half = side//2
            for a,b in ((0,1),(2,3)):
                row = bytes(tiles[a])*half + bytes(tiles[b])*half
                f.write(row*half)
    assert path.stat().st_size == SIZE

def write_json(path, data):
    path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")

def main():
    ap=argparse.ArgumentParser(__doc__)
    ap.add_argument("output",type=Path)
    ap.add_argument("--legacy",action="store_true",help="omit new atlas_tile fields for baseline compatibility")
    ap.add_argument("--rain",action="store_true")
    a=ap.parse_args()
    out=a.output.resolve()
    if out.exists(): raise FileExistsError(out)
    assets=out/"Assets"; assets.mkdir(parents=True)
    settings=out/"ProjectSettings"; settings.mkdir()
    palette=[]; boxes=[]
    for col in range(4):
        x=-70+col*36
        for row,wet in enumerate((False,True)):
            p={"rgb":[128,128,128],"glow":0.0,"wet":wet}
            if not a.legacy: p["atlas_tile"]=col
            palette.append(p); color=len(palette)
            z=-40+row*55
            # Each dry and coated pair is parallel, with the same substrate.
            boxes.append([x,0,z,x+29,3,z+40,color])
            # Upright panel of same material to check coating without puddles.
            boxes.append([x,3,z,x+29,25,z+2,color])
    write_json(assets/"Surfaces.vxl",{"version":1,"cell":0.1,"palette":palette,"boxes":boxes})
    write_atlas(assets/"Surfaces.color.rgba",COLOR)
    write_atlas(assets/"Surfaces.surface.rgba",SURFACE)
    c=math.sqrt(3)/2
    scene={
      "origin":[0,0],"shape":[65,65],"step":[2,2],"heights":[0]*4225,
      "water":[-30,-30,-25,-25,-2],
      "props":{"source":"synthetic placeholder out of view",
        "vertices":[[40,0,40,0,1,0,.5,.5,.5],[41,0,40,0,1,0,.5,.5,.5],[40,0,41,0,1,0,.5,.5,.5]],"indices":[0,2,1],"placements":[]},
      "layers":[{"file":"Surfaces.vxl","material":437,"bounds":[-7,-4,6.7,5.5]}],
      "authored_camera":{"basis":[[0,9,14],[1,0,0],[0,c,-.5],[0,-.5,-c]],"focal":0.95,"near":0.03,"far":150,"start_seconds":0.25,"playback_rate":0},
      "daylight":{"weather":"rain" if a.rain else "clear","hour":12,
      "dir":[0,c,-.5],"dir_col":[1,0.91,0.78],"sky_col":[0.65,0.76,1],"dir_strength":1.8,"ambient":1.2,"cloud_cover":0.3,"exposure_ev":0},
    }
    write_json(assets/"Sector.scene.json",scene)
    write_json(settings/"Project.json",{"format_version":1,"name":"QA-Wet-Material","start_scene":"Assets/Sector.scene.json","window_size":[1280,720],"surface_quality":"high"})
    print(out)

if __name__=="__main__":
    main()
