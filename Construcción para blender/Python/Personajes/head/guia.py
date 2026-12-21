"""Generate Sasha's annotated head sheet or compare projected model landmarks."""

import argparse
from base64 import b64encode
from hashlib import sha256
from html import escape
import json
from math import isfinite
from pathlib import Path


GUIDE = Path(__file__).resolve().parents[4] / "docs/Guia de Modelos 3D Triple A"
SASHA = GUIDE / "Dibujo Manga o Realistic" / "Sasha"
OUTPUT = GUIDE / "Salidas" / "Sasha" / "Cabeza"


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def load_landmarks():
    design = read_json(SASHA / "sasha.json")
    sheet = read_json(SASHA / "cabeza.json")
    source = design[sheet["lamina"]]
    scales = {}
    for name, view in sheet["vistas"].items():
        frame = next(frame for frame in design["vistas"] if frame["nombre"] == name)
        scales[name] = 1000 * design["altura_trabajo_m"] / (frame["suelo_y"] - frame["coronilla_y"])
        left, top, right, bottom = view["recorte"]
        if not (0 <= left < right <= source["ancho"] and 0 <= top < bottom <= source["alto"]):
            raise ValueError(f"Recorte inválido en {name}")
        for mark in view["hitos"].values():
            x, y = mark["px"]
            if not (left <= x < right and top <= y < bottom and mark["banda_px"] > 0):
                raise ValueError(f"Hito inválido en {name}: {mark['nombre']}")
    return sheet, source, scales


def annotate(sheet, source, destination):
    data = (SASHA / "Referencias locales" / source["archivo"]).read_bytes()
    if sha256(data).hexdigest() != source["sha256"]:
        raise ValueError("La lámina cambió. Revisa los puntos antes de generar la hoja.")
    uri = "data:image/webp;base64," + b64encode(data).decode("ascii")
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="1120" height="710" viewBox="0 0 1120 710">',
        '<style>text{font-family:Segoe UI,Arial,sans-serif;fill:#282336}'
        ' .tag{fill:white;font-size:13px;font-weight:700}</style>',
        '<rect width="1120" height="710" fill="#f4f1f7"/>',
        '<text x="32" y="58" font-size="32" font-weight="700">Sasha · Hitos de la cabeza</text>',
        '<text x="34" y="88" font-size="16">Estimaciones de la lámina de Ilya Kuvshinov'
        f' · Revisión {sheet["revision"]}</text>',
    ]
    for index, (name, view) in enumerate(sheet["vistas"].items()):
        left, top, right, bottom = view["recorte"]
        width, height = right - left, bottom - top
        x, y, scale = 32 + index * 560, 138, 1.92
        svg.extend((
            f'<text x="{x}" y="122" font-size="20" font-weight="600">{escape(name)}</text>',
            f'<svg x="{x}" y="{y}" width="{width * scale}" height="{height * scale}"'
            f' viewBox="{left} {top} {width} {height}">',
            f'<image width="{source["ancho"]}" height="{source["alto"]}" href="{uri}"/></svg>',
        ))
        for number, mark in enumerate(view["hitos"].values(), start=1):
            px, py = mark["px"]
            cx, cy = x + (px - left) * scale, y + (py - top) * scale
            tag_x = x + (width - 9) * scale if index == 1 else cx + (18 if number % 2 else -18)
            tag_y = cy - 11 if index == 1 else cy + 11
            svg.extend((
                f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="4" fill="#fff" stroke="#8b1765" stroke-width="2"/>',
                f'<path d="M {cx:.2f} {cy:.2f} L {tag_x:.2f} {tag_y:.2f}" stroke="#8b1765" stroke-width="1.5"/>',
                f'<circle cx="{tag_x:.2f}" cy="{tag_y:.2f}" r="9" fill="#8b1765"/>',
                f'<text x="{tag_x:.2f}" y="{tag_y + 4:.2f}" class="tag" text-anchor="middle">{number}</text>',
                f'<text x="{x}" y="{600 + 19 * (number - 1)}" font-size="14">'
                f'{number}. {escape(mark["nombre"])} (±{mark["banda_px"]} px por eje)</text>',
            ))
    svg.append('</svg>')
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text("\n".join(svg), encoding="utf-8")


def compare(sheet, source, scales, measured):
    if set(measured) != set(sheet["vistas"]):
        raise ValueError("La medición requiere las mismas vistas que la ficha")
    passed = True
    for view, reference in sheet["vistas"].items():
        points = measured[view]
        if set(points) != set(reference["hitos"]):
            raise ValueError(f"Faltan o sobran hitos en {view}")
        for key, mark in reference["hitos"].items():
            x, y = points[key]
            if not (isfinite(x) and isfinite(y) and 0 <= x < source["ancho"] and 0 <= y < source["alto"]):
                raise ValueError(f"Medición inválida en {view}: {key}")
            dx, dy = x - mark["px"][0], y - mark["px"][1]
            limit = mark["banda_px"]
            inside = abs(dx) <= limit and abs(dy) <= limit
            passed &= inside
            status = "dentro" if inside else "FUERA"
            scale = scales[view]
            print(f"{view} / {key}: {dx:+.1f}, {dy:+.1f} px "
                  f"({dx * scale:+.1f}, {dy * scale:+.1f} mm), {status} de +/-{limit} px")
    return 0 if passed else 1


def main():
    parser = argparse.ArgumentParser()
    actions = parser.add_subparsers(dest="action", required=True)
    guide = actions.add_parser("generar")
    guide.add_argument("--salida", type=Path, default=OUTPUT / "Hitos de la cabeza.svg")
    check = actions.add_parser("comparar")
    check.add_argument("mediciones", type=Path)
    args = parser.parse_args()
    sheet, source, scales = load_landmarks()
    if args.action == "comparar":
        return compare(sheet, source, scales, read_json(args.mediciones))
    annotate(sheet, source, args.salida)
    print(args.salida)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
