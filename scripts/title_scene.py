"""Blender side of the title pictures: builds the game's title level and renders it.
usage: blender -b -P scripts/title_scene.py -- --store DIR --scene night|day --shot press|room --out DIR [--fit FILE] [--clay]
"""
import argparse, json, math, sys, tempfile
from pathlib import Path
import bpy
from mathutils import Matrix, Vector
sys.path.insert(0, str(Path(__file__).parent))
import pose_glb

ap = argparse.ArgumentParser()
ap.add_argument("--store", type=Path, required=True)
ap.add_argument("--scene", choices=("night", "day"), required=True)
ap.add_argument("--shot", choices=("press", "room"), default="press")
ap.add_argument("--out", type=Path, required=True)
ap.add_argument("--fit", type=Path)
ap.add_argument("--clay", action="store_true", help="plain grey, quick, for fitting the camera")
ap.add_argument("--pick", help="x,y;x,y pixels of the clay picture: print the Unreal point below each")
ap.add_argument("--look", help="JSON camera instead of the fitted one")
ap.add_argument("--samples", type=int, default=64)
ap.add_argument("--only", help="comma separated layers")
ap.add_argument("--tiles", type=float, default=2.0); ap.add_argument("--turn", type=float, default=0.0)
ap.add_argument("--low", type=float, default=-6.0); ap.add_argument("--high", type=float, default=80.0)
ap.add_argument("--scale", type=int, default=100)
a = ap.parse_args(sys.argv[sys.argv.index("--") + 1:])
X = "P3R/Content/Xrd777"
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def level(name):
    data = json.loads((a.store / "json" / X / "Maps/Title" / f"{name}.umap.json").read_text())
    return data if isinstance(data, list) else data["exports"]


def unreal(loc, rot, scale):
    """Unreal's left-handed centimetres (X, Y, Z up) as a Blender matrix: Y mirrored, metres."""
    l, r, s = loc or {}, rot or {}, scale or {}
    p, y, q = (math.radians(r.get(k, 0)) for k in ("Pitch", "Yaw", "Roll"))
    sp, cp, sy, cy, sr, cr = math.sin(p), math.cos(p), math.sin(y), math.cos(y), math.sin(q), math.cos(q)
    m = Matrix(((cp * cy, sr * sp * cy - cr * sy, -(cr * sp * cy + sr * sy), 0),
                (cp * sy, sr * sp * sy + cr * cy, cy * sr - cr * sp * sy, 0),
                (sp, -sr * cp, cr * cp, 0), (0, 0, 0, 1)))
    m = m @ Matrix.Diagonal((s.get("X", 1), s.get("Y", 1), s.get("Z", 1), 1))
    m.translation = Vector((l.get("X", 0), l.get("Y", 0), l.get("Z", 0))) / 100
    flip = Matrix.Diagonal((1, -1, 1, 1))
    return flip @ m @ flip


def world(exports, e):
    p = e.get("Properties") or {}
    w = unreal(p.get("RelativeLocation"), p.get("RelativeRotation"), p.get("RelativeScale3D"))
    up = (p.get("AttachParent") or {}).get("ObjectPath")
    return world(exports, exports[int(up.rsplit(".", 1)[1])]) @ w if up else w


loaded = {}


def mesh(path):
    """The objects of one glb, joined below an empty; copies share the data."""
    if path not in loaded:
        file = a.store / "meshes" / (path.replace("/Game/", "P3R/Content/").rsplit(".", 1)[0] + ".glb")
        if not file.exists():
            print("MISSING", file); loaded[path] = []; return []
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=str(file))
        new = [o for o in bpy.data.objects if o not in before]
        for o in new:
            if o.name.startswith("Icosphere"): o.hide_render = o.hide_viewport = True  # the importer's bone shape
        loaded[path] = [o for o in new if not o.name.startswith("Icosphere")]
        for o in loaded[path]: o["src"] = file.stem
        return loaded[path]
    out = []
    for o in loaded[path]:
        c = o.copy(); scene.collection.objects.link(c); out.append(c)
    return out


def place(names):
    for name in names:
        exports = level(name)
        for e in exports:
            p = e.get("Properties") or {}
            m = p.get("StaticMesh") or p.get("SkeletalMesh")
            if e["Type"] not in ("StaticMeshComponent", "SkeletalMeshComponent") or not m or "ObjectPath" not in m: continue
            if not m["ObjectPath"].startswith("/Game/"): continue
            w = world(exports, e)
            over = [(x or {}).get("ObjectPath") for x in p.get("OverrideMaterials") or []]
            objs = mesh(m["ObjectPath"])
            hold = bpy.data.objects.new(m["ObjectName"].split("'")[1], None); scene.collection.objects.link(hold)
            hold.matrix_world = w
            for o in objs:
                if o.parent is None or o.parent not in objs: o.parent = hold
                if over: o["over"] = json.dumps(over)


def stand(who):
    """A character of the night, frozen in the title pose. The level names only the blueprint; its mesh and pose are in there."""
    exports = level("LV_Title_Before")
    data = json.loads((a.store / "json" / X / f"Blueprints/Characters/Player/BP_Title{who}.uasset.json").read_text())
    own = next(e["Properties"] for e in data if e["Type"] == "SkeletalMeshComponent")
    file = lambda kind, ref: a.store / kind / (ref["ObjectPath"].replace("/Game/", "P3R/Content/").rsplit(".", 1)[0] + ".glb")
    actor = next(e for e in exports if e["Type"] == f"BP_Title{who}_C")
    root = exports[int(actor["Properties"]["RootComponent"]["ObjectPath"].rsplit(".", 1)[1])]
    with tempfile.TemporaryDirectory() as tmp:
        posed = pose_glb.pose(file("meshes", own["SkeletalMesh"]), file("anims", own["AnimationData"]["AnimToPlay"]), 0.0, Path(tmp) / "posed.glb")
        before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=str(posed))
    hold = bpy.data.objects.new(who, None); scene.collection.objects.link(hold); hold.matrix_world = world(exports, root)
    for o in set(bpy.data.objects) - before - {hold}:
        if o.parent is None: o.parent = hold
        if o.type == "MESH": o["src"] = o["who"] = who


place(["LV_Title_BG", "LV_Title_Before" if a.scene == "night" else "LV_Title_After"])
# The level holds five of the party on one spot and the game shows one; the footage has the hero.
if a.scene == "night": stand("PC0001")
fit = {"loc": [268.729, 152.36963, 83.85324], "pitch": 0.0, "yaw": -195.00014, "roll": 0.0, "fov": 90.0}
if a.fit and a.fit.exists(): fit.update(json.loads(a.fit.read_text()).get(a.shot, {}))
if a.look: fit.update(json.loads(a.look))
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam")); scene.collection.objects.link(cam); scene.camera = cam
w = unreal(dict(zip("XYZ", fit["loc"])), {"Pitch": fit["pitch"], "Yaw": fit["yaw"], "Roll": fit["roll"]}, None)
# Unreal's camera looks along +X with Z up; Blender's along -Z with Y up.
cam.matrix_world = w @ Matrix(((0, 0, -1, 0), (-1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
cam.data.angle = math.radians(fit["fov"]); cam.data.clip_start = 0.01; cam.data.clip_end = 5000
r = scene.render
r.resolution_x, r.resolution_y, r.resolution_percentage = 1920, 1080, a.scale
r.image_settings.file_format = "PNG"
a.out.mkdir(parents=True, exist_ok=True)
for o in bpy.data.objects:
    if o.type == "MESH" and any(k in o.get("src", "") for k in ("Sky", "Moon", "Cloud")): o["far"] = True
if a.pick:
    bpy.context.view_layer.update()
    for o in bpy.data.objects:
        if o.get("far"): o.hide_viewport = True
    deps = bpy.context.evaluated_depsgraph_get()
    t = math.tan(cam.data.angle / 2)
    for q in a.pick.split(";"):
        x, y = map(float, q.split(","))
        d = cam.matrix_world.to_3x3() @ Vector(((x - 960) / 960 * t, -(y - 540) / 960 * t, -1)).normalized()
        o = cam.matrix_world.translation.copy()
        for _ in range(8):  # through the glass
            ok, at, n, i, ob, m = scene.ray_cast(deps, o, d)
            if ok and ob.material_slots and "Glass" in ob.material_slots[ob.data.polygons[i].material_index].name: o = at + d * 1e-4; continue
            break
        print("PICK", json.dumps([[x, y], [round(at.x * 100, 2), round(-at.y * 100, 2), round(at.z * 100, 2)] if ok else None, ob.name if ok else ""]))
    sys.exit()
if a.clay:
    r.engine = "BLENDER_WORKBENCH"
    s = scene.display.shading; s.light = "STUDIO"; s.show_cavity = True; s.color_type = "RANDOM"; s.show_object_outline = True
    for o in bpy.data.objects:
        if o.get("far"): o.hide_render = True
        if o.type == "MESH":
            for i, sl in enumerate(o.material_slots):
                if sl.material and "Glass" in sl.material.name:
                    sl.material.diffuse_color = (0, 0, 0, 0)
    r.filepath = str(a.out / f"clay-{a.scene}-{a.shot}.png"); bpy.ops.render.render(write_still=True)
    sys.exit()

# ---- the look -------------------------------------------------------------------------------------------------------
LOOK = {
    # ambient: what a surface shows in shadow; sun: colour and strength of the one light. Linear values, read off the stills.
    "day": {"ambient": (0.080, 0.092, 0.265), "sun": (1.0, 0.98, 1.0), "power": 3.0, "veil": (0.85, 0.92, 1.45)},
    "night": {"ambient": (0.004, 0.011, 0.085), "sun": (0.03, 0.09, 0.55), "power": 1.0, "veil": (0.16, 0.24, 0.85)},
}[a.scene]
files = {f.name[:-12]: f for f in (a.store / "json/P3R").rglob("*.uasset.json")}
pics = {f.stem: f for d in ("textures", "png") for f in (a.store / d).rglob("*.png")}


def params(name):
    """Texture, colour and number parameters of a material, its parents' where it has none."""
    if name not in files: return {}
    data = json.loads(files[name].read_text()); data = data if isinstance(data, list) else data["exports"]
    p = next((e.get("Properties") or {} for e in data if e["Type"].startswith("Material")), {})
    parent = (p.get("Parent") or {}).get("ObjectName", "")
    out = params(parent.split("'")[1]) if parent.startswith("MaterialInstanceC") else {}
    for group in ("TextureParameterValues", "VectorParameterValues", "ScalarParameterValues"):
        for x in p.get(group, []):
            v = x["ParameterValue"]
            if isinstance(v, dict): v = v["ObjectName"].split("'")[1] if "ObjectName" in v else (v["R"], v["G"], v["B"])
            if v is not None: out[x["ParameterInfo"]["Name"]] = v
    return out


def image(name, data=False):
    img = bpy.data.images.load(str(pics[name]), check_existing=True)
    if data: img.colorspace_settings.name = "Non-Color"
    return img


class Nodes:
    """A few node helpers; every method returns an output socket."""
    def __init__(self, mat):
        mat.use_nodes = True; self.t = mat.node_tree; self.t.nodes.clear()
    def add(self, kind, out=0, **inputs):  # iN = input number N, _x = node property x
        n = self.t.nodes.new(kind)
        for k, v in inputs.items():
            if k.startswith("_"): setattr(n, k[1:], v); continue
        for k, v in inputs.items():
            if k.startswith("_"): continue
            i = n.inputs[int(k[1:])] if k[0] == "i" and k[1:].isdigit() else n.inputs[k]
            if isinstance(v, bpy.types.NodeSocket): self.t.links.new(v, i)
            else: i.default_value = (*v, 1) if isinstance(v, tuple) and len(v) == 3 and i.type == "RGBA" else v
        return n.outputs[out]
    def tex(self, name, data=False, out=0, uv=None):
        kw = {"Vector": uv} if uv else {}
        return self.add("ShaderNodeTexImage", out, _image=image(name, data), **kw)
    def mul(self, x, y): return self.add("ShaderNodeVectorMath", _operation="MULTIPLY", i0=x, i1=y)
    def end(self, shader): self.add_out(shader)
    def add_out(self, shader):
        n = self.t.nodes.new("ShaderNodeOutputMaterial"); self.t.links.new(shader, n.inputs[0])


made = {}


# What the footage shows of the two fill colours after the game's tone curve; the files hold them before it.
FILLS = {"FillColorA": (0, 206, 254), "FillColorB": (68, 240, 240), "FillColorB red": (253, 2, 6)}


def flat(p, n):
    """A character's title material: two flat colours and a mask, no light."""
    tone = lambda k: tuple((v / 255 / 12.92 if v < 10.4 else ((v / 255 + 0.055) / 1.055) ** 2.4) for v in FILLS[k])
    second = p.get("FillColorB", (0, 1, 1))
    colour = tone("FillColorA")
    if p.get("FillMaskTex") in pics:
        colour = n.add("ShaderNodeMix", 2, _data_type="RGBA", i0=n.tex(p["FillMaskTex"], True), i6=colour, i7=tone("FillColorB red" if second[0] > second[1] else "FillColorB"))
    n.end(n.add("ShaderNodeEmission", Color=colour))


def dress(name):
    if name in made: return made[name]
    p = params(name); m = made[name] = bpy.data.materials.new("P3R " + name); n = Nodes(m)
    if "_TiFi" in name: flat(p, n); return m
    pic = p.get("カラーマップ") or p.get("ColorTex")
    colour = n.tex(pic) if pic in pics else n.add("ShaderNodeRGB")
    if "マテリアルカラー" in p and "Branch" not in name: colour = n.mul(colour, p["マテリアルカラー"])
    if "Glass" in name:
        veil = n.add("ShaderNodeEmission", Color=n.mul(colour, LOOK["veil"]), Strength=1.6)
        n.end(n.add("ShaderNodeMixShader", Fac=(0.30 if a.scene == "day" else 0.22) if "WinGlass" in name else 0.1, i1=n.add("ShaderNodeBsdfTransparent"), i2=veil)); return m
    ao = n.add("ShaderNodeAmbientOcclusion", 1, Distance=0.5, _samples=8)
    shade = n.add("ShaderNodeMapRange", Value=ao, i3=0.55, i4=1.0)
    lit = n.add("ShaderNodeBsdfDiffuse", Color=colour)
    dim = {"MI_Title_CeilingLight": (0.02, 0.02, 0.03), "MI_F101_Ceiling": (0.02, 0.02, 0.03)}.get(name)
    if "C052_02" in name: dim = (6.0, 0.6, 0.6)  # the red armband keeps its colour in shadow
    ambient = tuple(x * y for x, y in zip(LOOK["ambient"], dim)) if dim else LOOK["ambient"]
    base = n.add("ShaderNodeEmission", Color=n.mul(colour, ambient), Strength=n.add("ShaderNodeMath", _operation="MULTIPLY", i0=shade, i1=2.2))
    out = base if dim and dim[0] < 1 else n.add("ShaderNodeAddShader", i0=lit, i1=base)
    if "Curtain" in name:
        glow = n.mul(n.tex(p["発光マスク"], True), n.mul(colour, (0.35, 0.36, 0.40) if a.scene == "day" else (0.22, 0.27, 0.31)))
        out = n.add("ShaderNodeAddShader", i0=out, i1=n.add("ShaderNodeEmission", Color=glow))
    if "Branch" in name:
        cut = n.add("ShaderNodeMath", _operation="GREATER_THAN", i0=n.tex(pic, out=1), i1=0.4)
        soft = n.add("ShaderNodeEmission", Color=n.mul(colour, (0.62, 0.42, 0.85)))
        out = n.add("ShaderNodeMixShader", Fac=cut, i1=n.add("ShaderNodeBsdfTransparent"), i2=n.add("ShaderNodeMixShader", Fac=0.45, i1=soft, i2=out))
    n.end(out)
    return m


for o in bpy.data.objects:
    if o.type != "MESH" or not o.get("src") or o.get("far"): continue
    over = json.loads(o.get("over", "[]"))
    for i, slot in enumerate(o.material_slots):
        name = over[i].split("/")[-1].split(".")[0] if i < len(over) and over[i] else slot.material.name.split(".")[0]
        slot.link = "OBJECT"; slot.material = dress(name)
    if any(k in o["src"] for k in ("Monitor",)): o.hide_render = True
    if "OlMk" in "".join(s.material.name for s in o.material_slots):
        for s in o.material_slots:
            if "OlMk" in s.material.name:
                n = Nodes(s.material)  # the outline hull: only its inner side; the files wind it the other way round
                n.end(n.add("ShaderNodeMixShader", Fac=n.add("ShaderNodeNewGeometry", 6), i1=n.add("ShaderNodeEmission", Color=(0.0, 0.0, 0.02)), i2=n.add("ShaderNodeBsdfTransparent")))

exports = level("LV_Title_Before" if a.scene == "night" else "LV_Title_After")
light = next(e for e in exports if e["Type"] == "DirectionalLightComponent" and e["Name"] == ("LightComponent0" if a.scene == "night" else "DirectionalLightSun"))
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN")); scene.collection.objects.link(sun)
way = (world(exports, light).to_3x3() @ Vector((1, 0, 0))).normalized()
sun.rotation_euler = way.to_track_quat("-Z", "Y").to_euler(); print("SUN", way)
sun.data.energy, sun.data.color, sun.data.angle = LOOK["power"], LOOK["sun"], math.radians(0.3)
scene.world = bpy.data.worlds.new("w"); scene.world.use_nodes = True; scene.world.node_tree.nodes["Background"].inputs[1].default_value = 0
r.engine = "CYCLES"; c = scene.cycles; c.device = "CPU"; c.samples = a.samples; c.use_denoising = False
c.max_bounces = 0; c.diffuse_bounces = 0; c.transparent_max_bounces = 24; c.pixel_filter_type = "BLACKMAN_HARRIS"
r.film_transparent = True; r.image_settings.color_mode = "RGBA"; scene.view_settings.view_transform = "Standard"


def sky():
    """The dome as the world's shader. Directions are Blender's; Unreal's Y is mirrored."""
    t = scene.world.node_tree; t.nodes.clear()
    n = Nodes.__new__(Nodes); n.t = t
    way = n.add("ShaderNodeNewGeometry", 4)  # Incoming: from the eye outwards, reversed
    way = n.add("ShaderNodeVectorMath", _operation="SCALE", i0=way, Scale=-1.0)
    sep = t.nodes.new("ShaderNodeSeparateXYZ"); t.links.new(way, sep.inputs[0])
    m = lambda op, x, y=0.0: n.add("ShaderNodeMath", _operation=op, i0=x, i1=y)
    up = m("MULTIPLY", m("ARCSINE", sep.outputs[2]), 180 / math.pi)
    round_ = m("DIVIDE", m("ARCTAN2", sep.outputs[1], sep.outputs[0]), 2 * math.pi)
    def ramp(x, stops):
        node = t.nodes.new("ShaderNodeValToRGB"); t.links.new(x, node.inputs[0]); e = node.color_ramp.elements
        while len(e) < len(stops): e.new(0.5)
        for el, (at, col) in zip(e, stops): el.position = at; el.color = (*[(v / 255) ** 2.2 for v in col], 1)
        return node.outputs[0]
    height = m("DIVIDE", up, 90.0)
    def cloud(name, tiles, low, high, turn, out=0):
        uv = n.add("ShaderNodeCombineXYZ", i0=m("ADD", m("MULTIPLY", round_, tiles), turn), i1=m("DIVIDE", m("SUBTRACT", up, low), high - low))
        node = t.nodes.new("ShaderNodeTexImage"); node.image = image(name, True); node.extension = "REPEAT"; t.links.new(uv, node.inputs[0])
        inside = m("MULTIPLY", m("GREATER_THAN", up, low), m("LESS_THAN", up, high))
        return m("MULTIPLY", node.outputs[out], inside)
    mix = lambda f, x, y: n.add("ShaderNodeMix", 2, _data_type="RGBA", i0=f, i6=x, i7=y)
    soft = lambda x, lo, hi: n.add("ShaderNodeMapRange", Value=x, i1=lo, i2=hi)
    if a.scene == "day":
        col = ramp(height, [(0.0, (120, 212, 228)), (0.12, (70, 190, 226)), (0.32, (18, 152, 236)), (0.62, (62, 150, 250)), (1.0, (50, 120, 240))])
        c1 = cloud("T_FLD_SkySunny", a.tiles, a.low, a.high, a.turn)
        col = mix(soft(c1, 0.12, 0.3), col, ramp(c1, [(0.0, (170, 206, 240)), (0.45, (188, 208, 244)), (0.62, (214, 224, 250)), (1.0, (226, 234, 254))]))
    else:
        col = ramp(height, [(0.0, (80, 110, 205)), (0.12, (32, 60, 172)), (0.36, (24, 50, 158)), (0.6, (14, 34, 200)), (1.0, (0, 10, 220))])
        c1 = cloud("T_FLD_Cloud_B", 6.0, -4.0, 32.0, 0.3)
        col = mix(m("MULTIPLY", soft(c1, 0.34, 0.80), 0.70), col, (0.07, 0.16, 0.62))
        moon = next(o for o in bpy.data.objects if o.type == "MESH" and "MoonSphere" in o.get("src", ""))
        at = (moon.matrix_world.translation - cam.matrix_world.translation).normalized(); size = math.asin(max(moon.dimensions) / 2 / (moon.matrix_world.translation - cam.matrix_world.translation).length)
        print("MOON", at, math.degrees(size))
        off = m("ARCCOSINE", n.add("ShaderNodeVectorMath", 1, _operation="DOT_PRODUCT", i0=way, i1=tuple(at)))
        glow = m("POWER", soft(off, size * 1.62, size * 0.98), 1.7)
        col = mix(m("MULTIPLY", glow, 0.95), col, (0.30, 0.62, 1.0))
    o = t.nodes.new("ShaderNodeOutputWorld"); b = n.add("ShaderNodeBackground", Color=col); t.links.new(b, o.inputs[0])


def dress_far(o):
    m = bpy.data.materials.new("far"); n = Nodes(m)
    if "MoonSphere" in o["src"]:
        grey = n.add("ShaderNodeRGBToBW", Color=n.tex("T_Title_SkyMoon"))
        tone = n.add("ShaderNodeMapRange", _data_type="FLOAT_VECTOR", Vector=n.add("ShaderNodeCombineXYZ", i0=grey, i1=grey, i2=grey), i7=(0.03, 0.03, 0.03), i8=(0.34, 0.34, 0.34), i9=(0.14, 0.42, 0.80), i10=(0.76, 1.0, 1.0), out=1)
        n.end(n.add("ShaderNodeEmission", Color=tone))
    else:
        c = n.tex("T_Title_Cloud02"); cut = n.tex("T_Title_Cloud02", out=1)
        n.end(n.add("ShaderNodeMixShader", Fac=cut, i1=n.add("ShaderNodeBsdfTransparent"), i2=n.add("ShaderNodeEmission", Color=n.mul(c, (0.16, 0.42, 0.95)))))
    for sl in o.material_slots: sl.link = "OBJECT"; sl.material = m


tree = [o for o in bpy.data.objects if o.type == "MESH" and "Blossom" in o.get("src", "")]
for o in bpy.data.objects:
    if o.get("far"): o.hide_render = True
def shoot(name):
    if a.only and name not in a.only.split(","): return
    r.filepath = str(a.out / f"{a.scene}-{a.shot}-{name}.png"); bpy.ops.render.render(write_still=True)
people = [o for o in bpy.data.objects if o.get("who")]
for o in people: o.hide_render = True  # out of the room's picture, where their feet would shade the wall
for o in tree: o.visible_camera = False
shoot("room")
if people and a.shot == "press":
    others = [o for o in bpy.data.objects if o.type == "MESH" and not o.get("who") and not o.hide_render]
    for o in people: o.hide_render = False
    for o in others: o.is_holdout = True
    shoot("chara")
    for o in others: o.is_holdout = False
    for o in people: o.hide_render = True
if tree:
    for o in tree: o.visible_camera = True
    for o in bpy.data.objects:
        if o.type == "MESH" and o not in tree: o.hide_render = True
    shoot("blossom")
OVER = 64  # the sky and the clouds are wider than the screen on both sides, so they can drift
half = math.tan(cam.data.angle / 2)
for o in bpy.data.objects: o.hide_render = o.type == "MESH"
r.resolution_x = 1920 + 2 * OVER; cam.data.angle = 2 * math.atan(half * r.resolution_x / 1920)
if a.scene == "night":
    far = {k: [o for o in bpy.data.objects if o.get("far") and k in o["src"]] for k in ("MoonSphere", "Cloud01")}
    for o in far["MoonSphere"] + far["Cloud01"]: dress_far(o)
    for o in far["Cloud01"]: o.hide_render = False
    for o in {o.parent for o in far["Cloud01"]}: o.location.z -= 12  # the material scrolls and sinks them in the game
    shoot("clouds")
    for o in far["Cloud01"]: o.hide_render = True
    for o in far["MoonSphere"]: o.hide_render = False
sky(); r.film_transparent = False; r.image_settings.color_mode = "RGB"; c.samples = min(a.samples, 32)
shoot("sky")
