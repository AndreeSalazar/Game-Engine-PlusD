"""Read a PlusD tetra snapshot in a Python SOP, or validate it without Houdini."""
import json
import math
from pathlib import Path


def _vec(value, size):
    if not isinstance(value, list) or len(value) != size or not all(
        type(x) in (int, float) and math.isfinite(x) for x in value
    ):
        raise ValueError(f"expected finite vector of {size} numbers")
    return tuple(value)


def _ids(value, size, count):
    if (
        not isinstance(value, list)
        or len(value) != size
        or any(type(i) is not int or not 0 <= i < count for i in value)
        or len(set(value)) != size
    ):
        raise ValueError("invalid topology indices")
    return tuple(value)


def read_snapshot(path):
    """Validate the whole document before modifying a Houdini geometry."""
    with Path(path).open(encoding="utf-8") as source:
        data = json.load(source)
    if data.get("schema") != "plusd.tet-snapshot.v1":
        raise ValueError("not a PlusD v1 tetra snapshot")
    nodes, cells = data["nodes"], data["tetrahedra"]
    if not 4 <= len(nodes) <= 64 or not 1 <= len(cells) <= 320:
        raise ValueError("snapshot exceeds the coupon limits")
    for p in nodes:
        for key in ("world_m", "rest_world_m", "internal_n"):
            _vec(p[key], 3)
    for cell in cells:
        _ids(cell["nodes"], 4, len(nodes))
        for row in cell["cauchy_pa"]:
            _vec(row, 3)
        if len(cell["cauchy_pa"]) != 3:
            raise ValueError("invalid Cauchy tensor")
        _vec(cell["principal_pa"], 3)
        _vec(cell["tensile_axis_world"], 3)
        _vec([cell["jacobian"], cell["von_mises_pa"]], 2)
        if cell["jacobian"] <= 0.0:
            raise ValueError("snapshot contains an inverted tetrahedron")
    for key in ("surface", "central_section"):
        for face in data[key]:
            _ids(face, 3, len(nodes))
    opening = data["summary"]["opening_face"]
    if opening is not None:
        _ids(opening["elements"], 2, len(cells))
        _ids(opening["nodes"], 3, len(nodes))
    return data


def cook():
    """Run from a Python SOP with a string parameter named snapshot."""
    import hou

    node = hou.pwd()
    param = node.parm("snapshot")
    if param is None or not param.eval():
        raise hou.NodeError("Add a string parameter named snapshot and point it to the PlusD JSON.")
    try:
        data = read_snapshot(param.eval())
    except (OSError, ValueError, TypeError, KeyError) as error:
        raise hou.NodeError(f"Cannot load the PlusD snapshot: {error}") from error

    geo = node.geometry()
    geo.clear()
    rest = geo.addAttrib(hou.attribType.Point, "rest_world_m", (0.0, 0.0, 0.0))
    force = geo.addAttrib(hou.attribType.Point, "internal_n", (0.0, 0.0, 0.0))
    stress = geo.addAttrib(hou.attribType.Prim, "cauchy_pa", (0.0,) * 9)
    principal = geo.addAttrib(hou.attribType.Prim, "principal_pa", (0.0, 0.0, 0.0))
    axis = geo.addAttrib(hou.attribType.Prim, "tensile_axis_world", (0.0, 0.0, 0.0))
    mises = geo.addAttrib(hou.attribType.Prim, "von_mises_pa", 0.0)
    jacobian = geo.addAttrib(hou.attribType.Prim, "jacobian", 1.0)
    candidate = geo.createPrimGroup("opening_candidate_neighbors")
    opening = data["summary"]["opening_face"]
    neighbors = set(opening["elements"]) if opening is not None else set()

    points = geo.createPoints(tuple(tuple(p["world_m"]) for p in data["nodes"]))
    for point, p in zip(points, data["nodes"]):
        point.setAttribValue(rest, tuple(p["rest_world_m"]))
        point.setAttribValue(force, tuple(p["internal_n"]))
    for i, cell in enumerate(data["tetrahedra"]):
        tet = geo.createTetrahedronInPlace(*(points[j] for j in cell["nodes"]))
        tet.setAttribValue(stress, tuple(v for row in cell["cauchy_pa"] for v in row))
        tet.setAttribValue(principal, tuple(cell["principal_pa"]))
        tet.setAttribValue(axis, tuple(cell["tensile_axis_world"]))
        tet.setAttribValue(mises, float(cell["von_mises_pa"]))
        tet.setAttribValue(jacobian, float(cell["jacobian"]))
        if i in neighbors:
            candidate.add(tet)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshot", help="JSON produced by --solid-export")
    args = parser.parse_args()
    snapshot = read_snapshot(args.snapshot)
    print(f"PlusD v1: {len(snapshot['nodes'])} nodes, {len(snapshot['tetrahedra'])} tetrahedra")
