"""Corte no destructivo para la biblioteca de origen. Recibe una copia local."""

import bmesh


def isolate_neck(head, height):
    bm = bmesh.new()
    bm.from_mesh(head.data)
    try:
        result = bmesh.ops.bisect_plane(
            bm, geom=list(bm.verts) + list(bm.edges) + list(bm.faces),
            dist=0.000001, plane_co=(0, 0, height), plane_no=(0, 0, 1), clear_inner=True,
        )
        rim = [edge for edge in result["geom_cut"] if isinstance(edge, bmesh.types.BMEdge) and edge.is_boundary]
        if len(rim) < 3 or any(abs(vertex.co.z - height) > 0.00001 for edge in rim for vertex in edge.verts):
            raise ValueError("El corte debe producir un borde en la base del cuello")
        group = head.vertex_groups.new(name="Unión al cuello")
        weights = bm.verts.layers.deform.verify()
        for vertex in {vertex for edge in rim for vertex in edge.verts}:
            vertex[weights][group.index] = 1
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        bm.to_mesh(head.data)
        head.data.update()
    finally:
        bm.free()
