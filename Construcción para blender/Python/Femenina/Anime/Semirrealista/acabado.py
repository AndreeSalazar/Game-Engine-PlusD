"""Color por vértice y cejas ajustadas al relieve de la cabeza CC0."""
from math import exp, pi, sin

import bpy


def finish(head):
    # El atributo sigue a la malla al modificar los controles faciales.
    color = head.data.color_attributes.new(name="Tono", type="FLOAT_COLOR", domain="POINT")
    for vertex in head.data.vertices:
        x, y, z = vertex.co
        x = abs(x)
        def weight(cx, cz, width, height):
            return exp(-((x-cx)/width)**2 - ((z-cz)/height)**2)
        cheek = weight(.047, 1.558, .025, .014)
        lid = weight(.037, 1.596, .023, .007)
        lips = weight(0, 1.521, .020, .0058)
        if y > -.073:
            cheek = lid = lips = 0
        color.data[vertex.index].color = (
            .69-.11*lid-.12*lips,
            .41-.09*cheek-.22*lid-.27*lips,
            .29-.045*cheek-.13*lid-.14*lips,
            1,
        )
    material = head.active_material
    material.name = "Piel · estudio"
    tree = material.node_tree
    attr = tree.nodes.new("ShaderNodeVertexColor")
    attr.layer_name = color.name
    attr.location = (-450, 240)
    shader = tree.nodes["Principled BSDF"]
    tree.links.new(attr.outputs[0], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = .61
    shader.inputs["Specular IOR Level"].default_value = .18

    ink = bpy.data.materials.new("Ceja · castaño")
    ink.use_nodes = True
    ink.diffuse_color = (.029, .014, .019, 1)
    bsdf = ink.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = ink.diffuse_color
    bsdf.inputs["Roughness"].default_value = .8
    bsdf.inputs["Specular IOR Level"].default_value = .07
    for side in [-1, 1]:
        eyelid(head, side, ink)
        points = []
        faces = []
        for i in range(31):
            u = i/30
            x = side*(.013 + .046*u)
            z = 1.602 + .009*sin(pi*u*.78)
            r = .0026*(1-u)**.54 * min(1, .3+u*8) + .000035
            points.extend([(x, -.21, z-side*r), (x, -.21, z+side*r)])
            if i:
                a = 2*i
                faces.append((a-2, a, a+1, a-1))
        mesh = bpy.data.meshes.new("Arco")
        mesh.from_pydata(points, [], faces)
        mesh.materials.append(ink)
        obj = bpy.data.objects.new("Ceja", mesh)
        head.users_collection[0].objects.link(obj)
        wrap = obj.modifiers.new("Sigue la frente", "SHRINKWRAP")
        wrap.wrap_method = "PROJECT"
        wrap.use_project_y = True
        wrap.use_positive_direction = True
        wrap.use_negative_direction = False
        wrap.target = head
        wrap.offset = .00035
        obj.modifiers.new("Espesor", "SOLIDIFY").thickness = .0002


def eyelid(head, side, ink):
    # Proyectar el borde del ojo visible sobre ambas formas extremas.
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    control = head.data.shape_keys.key_blocks["ojos"]
    original = control.value
    eye = bpy.data.objects["Ojo.L" if side == 1 else "Ojo.R"]
    shapes = []
    direction = Vector((0, 1, 0))
    try:
        for value in (0, 1):
            control.value = value
            bpy.context.view_layer.update()
            dg = bpy.context.evaluated_depsgraph_get()
            skin = BVHTree.FromObject(head, dg)
            globe = BVHTree.FromObject(eye, dg)
            contour = []
            for i in range(90):
                x = side*(.011+i*.00052)
                for j in range(76):
                    z = 1.605-j*.00030
                    origin = Vector((x, -.24, z))
                    hit = globe.ray_cast(origin, direction)[0]
                    if hit is None:
                        continue
                    surface = skin.ray_cast(origin, direction)[0]
                    if surface is None or hit.y < surface.y:
                        contour.append(hit)
                        break
            if len(contour) < 20:
                raise ValueError("No se pudo localizar el borde superior del ojo")
            points = []
            for i in range(33):
                u = i/32
                index = round(u*(len(contour)-1))
                nearby = contour[max(0,index-1):index+2]
                p = sum(nearby, Vector())/len(nearby)
                thickness = .00025 + .0021*sin(pi*u)**.7
                for offset in (-.00033, thickness):
                    origin = Vector((p.x, -.24, p.z+offset))
                    a = skin.ray_cast(origin, direction)[0]
                    b = globe.ray_cast(origin, direction)[0]
                    y = min(v.y for v in (a, b, p) if v is not None)
                    points.append((p.x, y-.00045, origin.z))
            shapes.append(points)
    finally:
        control.value = original
        bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new("Línea superior")
    mesh.from_pydata(shapes[0], [], [(i, i+2, i+3, i+1) for i in range(0,64,2)])
    mesh.materials.append(ink)
    obj = bpy.data.objects.new("Pestañas", mesh)
    head.users_collection[0].objects.link(obj)
    obj.shape_key_add(name="Base")
    shape = obj.shape_key_add(name="ojos")
    for p, v in zip(shape.data, shapes[1], strict=True):
        p.co = v
    follow(control, shape)


def follow(control, shape):
    driver = shape.driver_add("value").driver
    driver.type = "AVERAGE"
    variable = driver.variables.new()
    variable.type = "SINGLE_PROP"
    target = variable.targets[0]
    target.id_type = "KEY"
    target.id = control.id_data
    target.data_path = control.path_from_id("value")
