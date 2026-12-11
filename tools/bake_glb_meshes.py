#!/usr/bin/env python3
"""
Bakes CC0 Kenney .glb meshes (sedan, sedan-sports, suv, cone, tree-pine-snow)
plus a sculpted multi-window city bus into a compact Kotlin multiplatform file
for :core:engine's GPU drawVertices 3D renderer.

Each triangle samples the glTF's Textures/colormap.png at its UV centroid,
mirrors glTF (+X=left, +Z=fwd) to engine (+X=right, +Z=fwd) while keeping
outward CCW normals, and separates the body from the 4 wheel nodes so front
wheels steer and all 4 wheels spin in real time.
"""

import base64
import json
import math
import struct
from pathlib import Path
from PIL import Image

ROOT = Path("/Users/easternkite/.gemini/antigravity/scratch/grip-zero")
OUT_KT = ROOT / "core/engine/src/commonMain/kotlin/run/thespot/gripzero/engine/BakedMeshes3D.kt"


def read_glb(path: Path):
    data = path.read_bytes()
    magic, version, length = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67 and version == 2
    jlen, jtype = struct.unpack_from("<II", data, 12)
    assert jtype == 0x4E4F534A
    gltf = json.loads(data[20:20 + jlen].decode("utf-8"))
    blen, btype = struct.unpack_from("<II", data, 20 + jlen)
    assert btype == 0x004E4942
    bin_data = data[28 + jlen:28 + jlen + blen]
    return gltf, bin_data


def read_accessor(gltf, bin_data, acc_idx):
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    offset = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride", 0)
    count = acc["count"]
    ctype = acc["componentType"]
    atype = acc["type"]

    fmt_map = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
    size_map = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}
    ncomp_map = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
    ncomp = ncomp_map[atype]
    comp_fmt = fmt_map[ctype]
    elem_size = size_map[ctype] * ncomp
    if stride == 0:
        stride = elem_size

    out = []
    for i in range(count):
        vals = struct.unpack_from("<" + comp_fmt * ncomp, bin_data, offset + i * stride)
        out.append(vals[0] if ncomp == 1 else vals)
    return out


def sample_texture_rgb(img: Image.Image, u: float, v: float) -> int:
    w, h = img.size
    u_wrapped = u - math.floor(u)
    v_wrapped = v - math.floor(v)
    px = min(w - 1, max(0, int(u_wrapped * w)))
    py = min(h - 1, max(0, int(v_wrapped * h)))
    r, g, b, _ = img.getpixel((px, py))
    return (0xFF << 24) | (r << 16) | (g << 8) | b


def extract_node_geometry(gltf, bin_data, img, node, local_offset=(0.0, 0.0, 0.0)):
    """Returns (verts_list[(x,y,z)], tris_list[(i0,i1,i2,argb)]) in engine coords (+X right, +Y up, +Z fwd)."""
    mesh = gltf["meshes"][node["mesh"]]
    ox, oy, oz = local_offset
    verts = []
    tris = []
    for prim in mesh["primitives"]:
        base_v = len(verts)
        positions = read_accessor(gltf, bin_data, prim["attributes"]["POSITION"])
        uvs = read_accessor(gltf, bin_data, prim["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in prim["attributes"] else [(0.5, 0.5)] * len(positions)
        indices = read_accessor(gltf, bin_data, prim["indices"])

        for px, py, pz in positions:
            # Mirror X so +X is right (glTF +X is left), and add node offset.
            verts.append((-(px + ox), py + oy, pz + oz))

        for t in range(0, len(indices), 3):
            a, b, c = indices[t], indices[t + 1], indices[t + 2]
            u = (uvs[a][0] + uvs[b][0] + uvs[c][0]) / 3.0
            v = (uvs[a][1] + uvs[b][1] + uvs[c][1]) / 3.0
            color = sample_texture_rgb(img, u, v)
            # Check triangle normal after mirroring X -> swap b & c to keep CCW outward normal.
            va = verts[base_v + a]
            vb = verts[base_v + c]
            vc = verts[base_v + b]
            # Filter degenerate triangles.
            e1 = (vb[0] - va[0], vb[1] - va[1], vb[2] - va[2])
            e2 = (vc[0] - va[0], vc[1] - va[1], vc[2] - va[2])
            nx = e1[1] * e2[2] - e1[2] * e2[1]
            ny = e1[2] * e2[0] - e1[0] * e2[2]
            nz = e1[0] * e2[1] - e1[1] * e2[0]
            if nx * nx + ny * ny + nz * nz < 1e-12:
                continue
            tris.append((base_v + a, base_v + c, base_v + b, color))
    return verts, tris


def merge_parts(parts):
    verts = []
    tris = []
    for pv, pt in parts:
        base = len(verts)
        verts.extend(pv)
        for i0, i1, i2, col in pt:
            tris.append((base + i0, base + i1, base + i2, col))
    return verts, tris


def bake_vehicle(glb_path: Path, tex_path: Path):
    gltf, bin_data = read_glb(glb_path)
    img = Image.open(tex_path).convert("RGBA")

    body_parts = []
    wheels = {}
    for node in gltf["nodes"]:
        name = node.get("name", "")
        trans = node.get("translation") or [0.0, 0.0, 0.0]
        if name in ("wheel-front-left", "wheel-front-right", "wheel-back-left", "wheel-back-right"):
            # Keep wheel centered around (0,0,0) and store engine-space anchor (-tx, ty, tz).
            wv, wt = extract_node_geometry(gltf, bin_data, img, node, (0.0, 0.0, 0.0))
            wheels[name] = {
                "anchor": (-trans[0], trans[1], trans[2]),
                "verts": wv,
                "tris": wt,
            }
        else:
            bv, bt = extract_node_geometry(gltf, bin_data, img, node, tuple(trans))
            body_parts.append((bv, bt))

    body_verts, body_tris = merge_parts(body_parts)
    # Normalize ground Y=0 from lowest vertex of wheels/body.
    all_y = [y for _, y, _ in body_verts] + [
        w["anchor"][1] + y for w in wheels.values() for _, y, _ in w["verts"]
    ]
    min_y = min(all_y)
    body_verts = [(x, y - min_y, z) for x, y, z in body_verts]
    for w in wheels.values():
        ax, ay, az = w["anchor"]
        w["anchor"] = (ax, ay - min_y, az)

    # Bounding box for uniform scaling to VehicleSpec.
    all_pts = body_verts + [
        (w["anchor"][0] + vx, w["anchor"][1] + vy, w["anchor"][2] + vz)
        for w in wheels.values()
        for vx, vy, vz in w["verts"]
    ]
    xs = [p[0] for p in all_pts]
    ys = [p[1] for p in all_pts]
    zs = [p[2] for p in all_pts]
    bbox_size = (max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))

    # Share one wheel mesh geometry (left vs right differ only by rim facing; keep distinct FL and FR!).
    return {
        "bbox": bbox_size,
        "body": (body_verts, body_tris),
        "wheels": wheels,
    }


def bake_prop(glb_path: Path, tex_path: Path):
    gltf, bin_data = read_glb(glb_path)
    img = Image.open(tex_path).convert("RGBA")
    parts = []
    for node in gltf["nodes"]:
        trans = node.get("translation") or [0.0, 0.0, 0.0]
        parts.append(extract_node_geometry(gltf, bin_data, img, node, tuple(trans)))
    verts, tris = merge_parts(parts)
    min_y = min(y for _, y, _ in verts)
    verts = [(x, y - min_y, z) for x, y, z in verts]
    return verts, tris


def add_sculpted_box(verts, tris, cx, y0, cz, w, h, d, col_top, col_side, col_front=None, col_back=None, taper_top_x=1.0, taper_top_z=1.0):
    if col_front is None:
        col_front = col_side
    if col_back is None:
        col_back = col_side
    hw = w * 0.5
    hd = d * 0.5
    thw = hw * taper_top_x
    thd = hd * taper_top_z
    b = len(verts)
    # 8 vertices: 0..3 bottom (FL, FR, RR, RL), 4..7 top (FL, FR, RR, RL)
    verts.extend([
        (cx - hw, y0, cz + hd),
        (cx + hw, y0, cz + hd),
        (cx + hw, y0, cz - hd),
        (cx - hw, y0, cz - hd),
        (cx - thw, y0 + h, cz + thd),
        (cx + thw, y0 + h, cz + thd),
        (cx + thw, y0 + h, cz - thd),
        (cx - thw, y0 + h, cz - thd),
    ])
    def quad(i0, i1, i2, i3, col):
        # CCW viewed from outside
        tris.append((b + i0, b + i1, b + i2, col))
        tris.append((b + i0, b + i2, b + i3, col))

    quad(4, 7, 6, 5, col_top)     # Top (+Y)
    quad(0, 1, 5, 4, col_front)   # Front (+Z)
    quad(2, 3, 7, 6, col_back)    # Back (-Z)
    quad(3, 0, 4, 7, col_side)    # Left (-X)
    quad(1, 2, 6, 5, col_side)    # Right (+X)


def build_sculpted_bus():
    """Builds an authentic Korean metropolitan bus (~2.4m x 2.95m x 8.8m normalized to Kenney scale)."""
    verts = []
    tris = []
    BLUE_MAIN = 0xFF1D4ED8
    BLUE_DARK = 0xFF1E3A8A
    ROOF_WHITE = 0xFFE2E8F0
    GLASS = 0xFF1E293B
    TRIM = 0xFF0F172A
    BUMPER = 0xFF334155
    HEADLIGHT = 0xFFFEF08A
    TAILLIGHT = 0xFFEF4444
    LED_ROUTE = 0xFF38BDF8

    # Lower skirt & bumpers (scaled around 1.5m wide x 3.8m long for Kenney consistency; scaled to VehicleSpec at runtime)
    W = 1.52
    L = 3.80
    # Chassis skirt
    add_sculpted_box(verts, tris, 0.0, 0.18, 0.0, W, 0.62, L, BLUE_MAIN, BLUE_MAIN, BLUE_DARK, BLUE_DARK)
    # Front/rear bumpers
    add_sculpted_box(verts, tris, 0.0, 0.14, L * 0.505, W * 0.98, 0.22, 0.08, BUMPER, BUMPER)
    add_sculpted_box(verts, tris, 0.0, 0.14, -L * 0.505, W * 0.98, 0.22, 0.08, BUMPER, BUMPER)
    # Upper window belt
    add_sculpted_box(verts, tris, 0.0, 0.80, -0.02, W * 0.98, 0.72, L * 0.985, BLUE_MAIN, GLASS, GLASS, GLASS, taper_top_x=0.96, taper_top_z=0.985)
    # White roof + AC pods
    add_sculpted_box(verts, tris, 0.0, 1.52, -0.03, W * 0.94, 0.14, L * 0.96, ROOF_WHITE, ROOF_WHITE, BLUE_DARK, BLUE_DARK, taper_top_x=0.94, taper_top_z=0.96)
    add_sculpted_box(verts, tris, 0.0, 1.66, 0.15, W * 0.62, 0.11, 1.35, 0xFFCBD5E1, 0xFF94A3B8)
    # Illuminated LED route display above windshield & rear
    add_sculpted_box(verts, tris, 0.0, 1.41, L * 0.495, 0.78, 0.10, 0.04, LED_ROUTE, LED_ROUTE, LED_ROUTE, TRIM)
    # Side window pillars
    for pz in (-1.35, -0.68, 0.0, 0.68, 1.35):
        add_sculpted_box(verts, tris, -W * 0.492, 0.80, pz, 0.04, 0.72, 0.10, BLUE_DARK, BLUE_DARK)
        add_sculpted_box(verts, tris, W * 0.492, 0.80, pz, 0.04, 0.72, 0.10, BLUE_DARK, BLUE_DARK)
    # Headlights & Taillights
    for sx in (-0.54, 0.54):
        add_sculpted_box(verts, tris, sx, 0.36, L * 0.51, 0.24, 0.12, 0.04, HEADLIGHT, HEADLIGHT)
        add_sculpted_box(verts, tris, sx, 0.44, -L * 0.51, 0.24, 0.16, 0.04, TAILLIGHT, TAILLIGHT)
    return verts, tris


def encode_submesh(verts, tris, palette_map, palette_list):
    max_coord = max([abs(c) for v in verts for c in v] + [1e-3])
    v_bytes = bytearray()
    for x, y, z in verts:
        qx = max(-32760, min(32760, int(round(x / max_coord * 32760.0))))
        qy = max(-32760, min(32760, int(round(y / max_coord * 32760.0))))
        qz = max(-32760, min(32760, int(round(z / max_coord * 32760.0))))
        v_bytes.extend(struct.pack("<hhh", qx, qy, qz))

    t_bytes = bytearray()
    for i0, i1, i2, col in tris:
        cidx = palette_map.get(col)
        if cidx is None:
            cidx = len(palette_list)
            palette_map[col] = cidx
            palette_list.append(col)
        t_bytes.extend(struct.pack("<HHHH", i0, i1, i2, cidx))

    return {
        "scale": max_coord,
        "vcount": len(verts),
        "tcount": len(tris),
        "vb64": base64.b64encode(bytes(v_bytes)).decode("ascii"),
        "tb64": base64.b64encode(bytes(t_bytes)).decode("ascii"),
    }


def kotlin_string_expr(b64: str) -> str:
    if len(b64) <= 100:
        return f'"{b64}"'
    chunks = [b64[i:i + 100] for i in range(0, len(b64), 100)]
    joined = ' +\n        '.join(f'"{c}"' for c in chunks)
    return f"(\n        {joined}\n    )"


def main():
    car_tex = Path("/tmp/grip-zero-assets/Textures/colormap.png")
    nature_tex = Path("/tmp/grip-zero-nature/Textures/colormap.png")

    sedan = bake_vehicle(Path("/tmp/grip-zero-assets/sedan.glb"), car_tex)
    sports = bake_vehicle(Path("/tmp/grip-zero-assets/sedan-sports.glb"), car_tex)
    suv = bake_vehicle(Path("/tmp/grip-zero-assets/suv.glb"), car_tex)
    cone_v, cone_t = bake_prop(Path("/tmp/grip-zero-assets/cone.glb"), car_tex)
    pine_v, pine_t = bake_prop(Path("/tmp/grip-zero-nature/tree-pine-snow.glb"), nature_tex)
    bus_v, bus_t = build_sculpted_bus()

    palette_map = {}
    palette_list = []

    def emit_vehicle_block(var_name: str, vdata: dict, reuse_wheels_from: str = None) -> str:
        body_enc = encode_submesh(vdata["body"][0], vdata["body"][1], palette_map, palette_list)
        fl = vdata["wheels"]["wheel-front-left"]
        fr = vdata["wheels"]["wheel-front-right"]
        bl = vdata["wheels"]["wheel-back-left"]
        br = vdata["wheels"]["wheel-back-right"]

        lines = [f"    val {var_name}: BakedVehicleModel by lazy {{"]
        lines.append(f"        val body = decodeMesh({body_enc['scale']}f, {kotlin_string_expr(body_enc['vb64'])}, {kotlin_string_expr(body_enc['tb64'])})")
        if reuse_wheels_from is None:
            wl_enc = encode_submesh(fl["verts"], fl["tris"], palette_map, palette_list)
            wr_enc = encode_submesh(fr["verts"], fr["tris"], palette_map, palette_list)
            lines.append(f"        val wheelL = decodeMesh({wl_enc['scale']}f, {kotlin_string_expr(wl_enc['vb64'])}, {kotlin_string_expr(wl_enc['tb64'])})")
            lines.append(f"        val wheelR = decodeMesh({wr_enc['scale']}f, {kotlin_string_expr(wr_enc['vb64'])}, {kotlin_string_expr(wr_enc['tb64'])})")
        else:
            lines.append(f"        val wheelL = {reuse_wheels_from}.wheelLeftMesh")
            lines.append(f"        val wheelR = {reuse_wheels_from}.wheelRightMesh")
        bx, by, bz = vdata["bbox"]
        ax_fl, ay_fl, az_fl = fl["anchor"]
        ax_fr, ay_fr, az_fr = fr["anchor"]
        ax_bl, ay_bl, az_bl = bl["anchor"]
        ax_br, ay_br, az_br = br["anchor"]
        lines.append(f"""        BakedVehicleModel(
            bboxWidth = {bx:.5f}f,
            bboxHeight = {by:.5f}f,
            bboxLength = {bz:.5f}f,
            body = body,
            wheelLeftMesh = wheelL,
            wheelRightMesh = wheelR,
            flAnchor = Vec3({ax_fl:.5f}f, {ay_fl:.5f}f, {az_fl:.5f}f),
            frAnchor = Vec3({ax_fr:.5f}f, {ay_fr:.5f}f, {az_fr:.5f}f),
            blAnchor = Vec3({ax_bl:.5f}f, {ay_bl:.5f}f, {az_bl:.5f}f),
            brAnchor = Vec3({ax_br:.5f}f, {ay_br:.5f}f, {az_br:.5f}f),
        )
    }}""")
        return "\n".join(lines)

    sedan_block = emit_vehicle_block("sedan", sedan)
    sports_block = emit_vehicle_block("sportsCoupe", sports, reuse_wheels_from="sedan")
    suv_block = emit_vehicle_block("suv", suv, reuse_wheels_from="sedan")

    bus_body_enc = encode_submesh(bus_v, bus_t, palette_map, palette_list)
    cone_enc = encode_submesh(cone_v, cone_t, palette_map, palette_list)
    pine_enc = encode_submesh(pine_v, pine_t, palette_map, palette_list)

    palette_entries = ", ".join(f"0x{c:08X}.toInt()" for c in palette_list)

    kt = f"""package run.thespot.gripzero.engine

import androidx.compose.ui.graphics.Color
import kotlin.math.sqrt

/** Triangle mesh baked from Kenney CC0 .glb geometry and colormap textures. */
class BakedSubMesh(
    val vx: FloatArray,
    val vy: FloatArray,
    val vz: FloatArray,
    val i0: IntArray,
    val i1: IntArray,
    val i2: IntArray,
    val nx: FloatArray,
    val ny: FloatArray,
    val nz: FloatArray,
    val baseColors: Array<Color>,
) {{
    val triCount: Int get() = i0.size
}}

class BakedVehicleModel(
    val bboxWidth: Float,
    val bboxHeight: Float,
    val bboxLength: Float,
    val body: BakedSubMesh,
    val wheelLeftMesh: BakedSubMesh,
    val wheelRightMesh: BakedSubMesh,
    val flAnchor: Vec3,
    val frAnchor: Vec3,
    val blAnchor: Vec3,
    val brAnchor: Vec3,
)

object BakedMeshes3D {{
    private val palette: IntArray = intArrayOf(
        {palette_entries}
    )

{sedan_block}

{sports_block}

{suv_block}

    val bus: BakedVehicleModel by lazy {{
        val body = decodeMesh({bus_body_enc['scale']}f, {kotlin_string_expr(bus_body_enc['vb64'])}, {kotlin_string_expr(bus_body_enc['tb64'])})
        BakedVehicleModel(
            bboxWidth = 1.52f,
            bboxHeight = 1.77f,
            bboxLength = 3.80f,
            body = body,
            wheelLeftMesh = sedan.wheelLeftMesh,
            wheelRightMesh = sedan.wheelRightMesh,
            flAnchor = Vec3(-0.62f, 0.30f, 1.25f),
            frAnchor = Vec3(0.62f, 0.30f, 1.25f),
            blAnchor = Vec3(-0.62f, 0.30f, -1.15f),
            brAnchor = Vec3(0.62f, 0.30f, -1.15f),
        )
    }}

    val cone: BakedSubMesh by lazy {{
        decodeMesh({cone_enc['scale']}f, {kotlin_string_expr(cone_enc['vb64'])}, {kotlin_string_expr(cone_enc['tb64'])})
    }}

    val pineSnow: BakedSubMesh by lazy {{
        decodeMesh({pine_enc['scale']}f, {kotlin_string_expr(pine_enc['vb64'])}, {kotlin_string_expr(pine_enc['tb64'])})
    }}

    private fun decodeMesh(scaleMax: Float, vertsB64: String, trisB64: String): BakedSubMesh {{
        val vb = decodeBase64(vertsB64)
        val tb = decodeBase64(trisB64)
        val vCount = vb.size / 6
        val vx = FloatArray(vCount)
        val vy = FloatArray(vCount)
        val vz = FloatArray(vCount)
        val invQ = scaleMax / 32760f
        for (i in 0 until vCount) {{
            val o = i * 6
            vx[i] = readInt16LE(vb, o) * invQ
            vy[i] = readInt16LE(vb, o + 2) * invQ
            vz[i] = readInt16LE(vb, o + 4) * invQ
        }}
        val tCount = tb.size / 8
        val i0 = IntArray(tCount)
        val i1 = IntArray(tCount)
        val i2 = IntArray(tCount)
        val nx = FloatArray(tCount)
        val ny = FloatArray(tCount)
        val nz = FloatArray(tCount)
        val colors = Array(tCount) {{ Color.White }}
        for (t in 0 until tCount) {{
            val o = t * 8
            val a = readUInt16LE(tb, o)
            val b = readUInt16LE(tb, o + 2)
            val c = readUInt16LE(tb, o + 4)
            val cIdx = readUInt16LE(tb, o + 6)
            i0[t] = a
            i1[t] = b
            i2[t] = c
            colors[t] = Color(palette[cIdx])
            val e1x = vx[b] - vx[a]
            val e1y = vy[b] - vy[a]
            val e1z = vz[b] - vz[a]
            val e2x = vx[c] - vx[a]
            val e2y = vy[c] - vy[a]
            val e2z = vz[c] - vz[a]
            val cx = e1y * e2z - e1z * e2y
            val cy = e1z * e2x - e1x * e2z
            val cz = e1x * e2y - e1y * e2x
            val len = sqrt(cx * cx + cy * cy + cz * cz).coerceAtLeast(1e-6f)
            nx[t] = cx / len
            ny[t] = cy / len
            nz[t] = cz / len
        }}
        return BakedSubMesh(vx, vy, vz, i0, i1, i2, nx, ny, nz, colors)
    }}

    private fun readInt16LE(bytes: ByteArray, offset: Int): Int {{
        val lo = bytes[offset].toInt() and 0xFF
        val hi = bytes[offset + 1].toInt()
        return (hi shl 8) or lo
    }}

    private fun readUInt16LE(bytes: ByteArray, offset: Int): Int {{
        val lo = bytes[offset].toInt() and 0xFF
        val hi = bytes[offset + 1].toInt() and 0xFF
        return (hi shl 8) or lo
    }}

    private fun decodeBase64(input: String): ByteArray {{
        val cleanLen = input.length
        val out = ByteArray((cleanLen * 3) / 4)
        var outIdx = 0
        var i = 0
        while (i < cleanLen) {{
            val c0 = b64Val(input[i++])
            val c1 = b64Val(input[i++])
            val c2c = input[i++]
            val c3c = input[i++]
            val c2 = if (c2c == '=') 0 else b64Val(c2c)
            val c3 = if (c3c == '=') 0 else b64Val(c3c)
            val triple = (c0 shl 18) or (c1 shl 12) or (c2 shl 6) or c3
            out[outIdx++] = ((triple shr 16) and 0xFF).toByte()
            if (c2c != '=') out[outIdx++] = ((triple shr 8) and 0xFF).toByte()
            if (c3c != '=') out[outIdx++] = (triple and 0xFF).toByte()
        }}
        return if (outIdx == out.size) out else out.copyOf(outIdx)
    }}

    private fun b64Val(ch: Char): Int = when (ch) {{
        in 'A'..'Z' -> ch - 'A'
        in 'a'..'z' -> ch - 'a' + 26
        in '0'..'9' -> ch - '0' + 52
        '+' -> 62
        '/' -> 63
        else -> 0
    }}
}}
"""
    OUT_KT.write_text(kt, encoding="utf-8")
    print(f"Generated {OUT_KT} ({len(kt)//1024} KB), palette size={len(palette_list)}")


if __name__ == "__main__":
    main()
