"""Run inside Blender after opening the generated study."""

from collections import Counter
from math import isfinite

import bmesh
import bpy

scene = bpy.context.scene
meshes = [obj for obj in scene.objects if obj.type == "MESH"]
assert len(meshes) == 1
body = meshes[0]
assert body.name == "Base anatómica"
points = [body.matrix_world @ vertex.co for vertex in body.data.vertices]
height = max(p.z for p in points) - min(p.z for p in points)
assert all(isfinite(axis) for point in points for axis in point)
counts = Counter(len(face.vertices) for face in body.data.polygons)
bm = bmesh.new()
bm.from_mesh(body.data)
nonmanifold = sum(not edge.is_manifold for edge in bm.edges)
remaining = set(bm.verts)
islands = []
while remaining:
    size = 0
    stack = [remaining.pop()]
    while stack:
        vertex = stack.pop()
        size += 1
        for edge in vertex.link_edges:
            neighbor = edge.other_vert(vertex)
            if neighbor in remaining:
                remaining.remove(neighbor)
                stack.append(neighbor)
    islands.append(size)
bm.free()
assert len([obj for obj in scene.objects if obj.type == "CAMERA"]) == 4
print(f"{height:.4f} m; faces {dict(counts)}; shells {sorted(islands)}; nonmanifold edges {nonmanifold}; 4 cameras")
assert 1.75 < height < 1.80
assert len(islands) == 1 and nonmanifold == 0
