"""Controles de interpretación del estudio CC0 en Blender. Sin callbacks de sesión."""
from math import exp, sin, pi
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

# Fotograma, desplazamiento del iris en radianes, cierre y tres gestos.
CANALES = ("horizontal", "vertical", "parpadeo", "sonrisa", "sorpresa", "atencion")
POSES = [
    (1,    0,    0,   0,    0,   0,  0),
    (7,    0,    0,  .08,   0,   0, .1),
    (10, -.32, .04,  .12,   0,   0, .3),
    (18, -.29, .03,  .19,   0,   0, .9),
    (22, -.29, .03,  .16,   0,   0, .7),
    (24, -.12,   0, 1,      0,   0, .3),
    (25,  .11,   0, 1,      0,   0, .1),
    (28,  .35, .09, .03,    0,  .5,  0),
    (35,  .32, .12,  0,     0, 1,    0),
    (42,  .31, .10,  0,     0, .74,  0),
    (45,  .22,-.16, .18,    0, .34,  0),
    (52,  .21,-.14, .23,  .24,   0,  0),
    (55,  .37, .01, .08,  .41,   0,  0),
    (64,  .36, .02, .17,  .87,   0,  0),
    (72,  .35, .03, .20,    1,   0,  0),
    (76,  .35, .03, .17,  .87,   0,  0),
    (78,  .24,   0, 1,    .79,   0,  0),
    (79,  .14,   0, 1,    .68,   0,  0),
    (83,  .06,   0, .08,  .52,   0,  0),
    (92,    0,   0, .04,   .1,   0,  0),
    (96,    0,   0,  0,     0,   0,  0),
]
MARCAS = {1:"Reposo",18:"Atención",24:"Cierre",35:"Sorpresa",52:"Abajo",
          72:"Sonrisa",78:"Segundo cierre",96:"Retorno"}


def vincular(rig, destino, ruta, nombre):
    driver = destino.driver_add(ruta).driver
    driver.type = "AVERAGE"
    variable = driver.variables.new()
    variable.type = "SINGLE_PROP"
    target = variable.targets[0]
    target.id = rig
    target.data_path = f'["{nombre}"]'


def orientar_iris(rig, mat):
    # Rotar el dominio esférico del iris. La esclerótica y el reflejo de luz no giran.
    tree = mat.node_tree
    entrada = next(n for n in tree.nodes if n.type == "TEX_COORD").outputs["Generated"]
    escala = next(n for n in tree.nodes if n.type == "VECT_MATH" and n.operation == "MULTIPLY")
    for i, (canal, eje) in enumerate((("horizontal","Z_AXIS"), ("vertical","X_AXIS"))):
        rot = tree.nodes.new("ShaderNodeVectorRotate")
        rot.rotation_type = eje
        rot.invert = canal == "horizontal"
        rot.name = canal
        rot.location = (-1030+205*i, -210)
        rot.inputs["Center"].default_value = (.5,.5,.5)
        tree.links.new(entrada, rot.inputs["Vector"])
        vincular(rig, rot.inputs["Angle"], "default_value", canal)
        entrada = rot.outputs["Vector"]
    tree.links.new(entrada, escala.inputs[0])
    escala.inputs[1].default_value = (.89, 0, .89)
    centro = next(n for n in tree.nodes if n.type == "VECT_MATH" and n.operation == "DISTANCE")
    centro.inputs[1].default_value = (.445, 0, .454)
    shader = tree.nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = .16
    shader.inputs["Coat Weight"].default_value = .3
    shader.inputs["Coat Roughness"].default_value = .08


def cierre(p):
    # El párpado superior recorre más distancia. Centro más bajo que los cantos.
    x, y, z = p
    t = (abs(x)-.034)/.021
    borde = 1.585 + .0028*t*t + .0014*t
    fuerza = exp(-max(0, abs(t)-.79)**2/.08 - max(0, y+.103)**2/.00008)
    dz = z-borde
    fuerza *= exp(-(max(0, abs(dz)-.012)/.006)**2)
    frente = -.1157 + .012*t*t + .003*t
    # Compensar la separación residual que deja la subdivisión en el borde.
    return Vector((0, min(0, frente-y)*fuerza, -1.045*dz*fuerza))


def gesto(p, nombre):
    x, y, z = p
    def mascara(cx, cy, cz, ancho, fondo, alto):
        return exp(-((abs(x)-cx)/ancho)**2 - ((y-cy)/fondo)**2 - ((z-cz)/alto)**2)
    boca = mascara(.022,-.119,1.519,.014,.024,.014)
    mejilla = mascara(.046,-.094,1.552,.024,.033,.022)
    if nombre == "sonrisa":
        return Vector((x*.12*boca, .002*boca-.003*mejilla, .0034*boca+.005*mejilla))
    if nombre == "sorpresa":
        inferior = mascara(0,-.116,1.503,.041,.04,.031)
        apertura = exp(-(x/.015)**2)
        return Vector((-x*.13*boca, .002*inferior,
                       -.007*inferior*apertura if z < 1.5192 else .0007*boca))
    return Vector((0, -.001*boca, -.0033*boca))


def mezcla(obj):
    bloques = obj.data.shape_keys.key_blocks
    for i, vert in enumerate(bloques[0].data):
        yield vert.co + sum(((k.data[i].co-vert.co)*k.value
                             for k in list(bloques)[1:] if k.value), Vector())


def animar(scene, head):
    rig = bpy.data.objects.new("Interpretación", None)
    scene.collection.objects.link(rig)
    rig.empty_display_size = .01
    rig.location = (0,0,1.575)
    for nombre in CANALES:
        rig[nombre] = 0.
        angular = nombre in CANALES[:2]
        limite = .42 if nombre == "horizontal" else .20
        rig.id_properties_ui(nombre).update(min=-limite if angular else 0.,
                                            max=limite if angular else 1.)
    orientar_iris(rig, bpy.data.objects["Ojo.L"].active_material)
    base = list(mezcla(head))
    for nombre in CANALES[2:]:
        k = head.shape_key_add(name=nombre, from_mix=False)
        for v, p, neutral in zip(k.data, base, head.data.vertices, strict=True):
            v.co += cierre(p) if nombre == "parpadeo" else gesto(neutral.co, nombre)
        vincular(rig, k, "value", nombre)

    for obj in list(scene.objects):
        if obj.name.startswith("Ceja"):
            obj.modifiers["Sigue la frente"].offset = .0011
            obj.shape_key_add(name="Base")
            for nombre in CANALES[3:]:
                k = obj.shape_key_add(name=nombre, from_mix=False)
                for v in k.data:
                    u = (abs(v.co.x)-.013)/.046
                    v.co.z += {"sonrisa": .002*sin(pi*u),
                               "sorpresa": .009-.004*u,
                               "atencion": -.006+.008*u}[nombre]
                vincular(rig, k, "value", nombre)

    # Tomar la superficie cerrada subdividida para apoyar el delineado.
    rig["parpadeo"] = 1.
    rig.update_tag()
    bpy.context.view_layer.update()
    piel = BVHTree.FromObject(head, bpy.context.evaluated_depsgraph_get())
    for obj in scene.objects:
        if obj.name.startswith("Pestañas"):
            abiertos = list(mezcla(obj))
            k = obj.shape_key_add(name="parpadeo", from_mix=False)
            for i,(v,p) in enumerate(zip(k.data, abiertos, strict=True)):
                u = (i//2)/32
                z = p.z + cierre(p).z + (i%2-.5)*(.00032+.00155*sin(pi*u))
                hit = piel.ray_cast(Vector((p.x,-.24,z)),Vector((0,1,0)))[0]
                v.co += Vector((p.x,hit.y-.00075,z))-p
            vincular(rig, k, "value", "parpadeo")

    scene.render.fps = 24
    scene.frame_start, scene.frame_end = 1, POSES[-1][0]
    for frame, *valores in POSES:
        for nombre, valor in zip(CANALES,valores,strict=True):
            rig[nombre] = float(valor)
            rig.keyframe_insert(data_path=f'["{nombre}"]', frame=frame)
    for frame, nombre in MARCAS.items():
        scene.timeline_markers.new(nombre, frame=frame)
    scene.frame_set(1)
    bpy.ops.object.select_all(action="DESELECT")
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    return rig
