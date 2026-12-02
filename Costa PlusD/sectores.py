"""Indexa colocaciones en coordenadas glTF (metros) y consulta los sectores vecinos."""
import argparse
import json
import math
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory

CELL = 128


def cell(value):
    return math.floor(value / CELL)


def build(index, output):
    if output.exists():
        raise ValueError(f"El destino ya existe: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=output.parent) as tmp:
        database = Path(tmp) / "mapa.sqlite"
        db = sqlite3.connect(database)
        try:
            db.execute("CREATE TABLE objetos(cx INTEGER, cz INTEGER, mapa TEXT, guid TEXT, modelo TEXT, trs TEXT)")
            with index.open(encoding="utf-8") as source:
                for line in source:
                    entry = json.loads(line)
                    if entry["space"] != "world":
                        continue
                    name = Path(entry["file"]).name
                    entities = json.loads((index.parent / name).read_bytes())["entities"]
                    for obj in entities:
                        trs = obj["gltf"]
                        x, _, z = trs["translation"]
                        db.execute("INSERT INTO objetos VALUES(?,?,?,?,?,?)",
                                   (cell(x), cell(z), entry["id"], obj.get("guid"),
                                    obj.get("model_id"), json.dumps(trs, allow_nan=False)))
            db.execute("CREATE INDEX sector ON objetos(cx,cz)")
            db.commit()
            print(db.execute("SELECT count(*) FROM objetos").fetchone()[0], "colocaciones")
        finally:
            db.close()
        database.rename(output)


def query(database, x, z, radius):
    if not math.isfinite(radius) or radius < 0:
        raise ValueError("El radio debe ser finito y positivo o cero")
    db = sqlite3.connect(database.resolve(strict=True).as_uri() + "?mode=ro", uri=True)
    try:
        rows = db.execute("""SELECT mapa,guid,modelo,trs FROM objetos
                             WHERE cx BETWEEN ? AND ? AND cz BETWEEN ? AND ?""",
                          (cell(x-radius), cell(x+radius), cell(z-radius), cell(z+radius)))
        for mapa, guid, model, transform in rows:
            trs = json.loads(transform)
            px, _, pz = trs["translation"]
            if math.hypot(px-x, pz-z) <= radius:
                print(json.dumps(dict(mapa=mapa, guid=guid, modelo=model, gltf=trs)))
    finally:
        db.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    create = sub.add_parser("indexar")
    create.add_argument("index", type=Path)
    create.add_argument("database", type=Path)
    near = sub.add_parser("cerca")
    near.add_argument("database", type=Path)
    for field in ("x", "z", "radio"):
        near.add_argument(field, type=float)
    args = parser.parse_args()
    if args.command == "indexar":
        build(args.index, args.database)
    else:
        query(args.database, args.x, args.z, args.radio)
