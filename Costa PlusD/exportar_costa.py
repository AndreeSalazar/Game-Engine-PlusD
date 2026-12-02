"""Recorta el relieve PAMH y una lámina rectangular de SixNG para Vulkan nativo."""
import argparse
import json
from pathlib import Path
from PIL import Image

def exportar(heightmap, aguas, indice, salida):
    info = json.loads((heightmap / "hmap.json").read_bytes())
    agua = next(q for q in json.loads(aguas.read_bytes())["quads"] if q["index"] == indice)
    if agua["shape"] != "rect" or agua["is_invisible"]:
        raise ValueError("Se requiere una superficie rectangular visible")
    dx, dz = info["metres_per_pixel"]
    x = (agua["min_x"] + agua["max_x"]) / 2
    y = (agua["min_y"] + agua["max_y"]) / 2
    col = int((x - info["min"][0]) // dx) - 32
    row = int((info["max"][1] - y) // dz) - 32
    with Image.open(heightmap / info["image_min"]) as im:
        if col < 0 or row < 0 or col + 65 > im.width or row + 65 > im.height:
            raise ValueError("Recorte fuera del mosaico")
        heights = [round(info["min"][2] + v * info["height_scale_m"] / 65535, 4)
                   for v in im.crop((col,row,col+65,row+65)).getdata()]
    ox = info["min"][0] + (col + 32.5) * dx
    oz = -info["max"][1] + (row + 32.5) * dz
    sector = dict(origin=[ox,oz], step=[dx,dz], heights=heights,
                  water=[agua["min_x"]-ox,-agua["max_y"]-oz,agua["max_x"]-ox,-agua["min_y"]-oz,agua["z"]])
    with salida.open("x", encoding="utf8") as out:
        json.dump(sector, out, separators=(",", ":"), allow_nan=False)

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("heightmap", type=Path)
    p.add_argument("aguas", type=Path)
    p.add_argument("indice", type=int)
    p.add_argument("salida", type=Path)
    args = p.parse_args()
    exportar(**vars(args))
