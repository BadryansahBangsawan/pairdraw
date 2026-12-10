# Generates the scripted inputs of rust/sg-driver-rs (fixed seed).
# Usage, from the worktree root: python3 rust/parity/scene-graph/gen_inputs.py rust/sg-driver-rs/inputs.jsonl
# (appends; start from an empty file to regenerate).
import json, sys
P = "0:2"  # first page
def c(t, parent=P, **o):
    d = {"op": "createNode", "type": t, "parent": parent}
    if o: d["overrides"] = o
    return d
def u(i, **ch): return {"op": "updateNode", "id": i, "changes": ch}
def rp(i, p): return {"op": "reparentNode", "id": i, "parent": p}
def ins(i, p, k): return {"op": "insertChildAt", "id": i, "parent": p, "index": k}
def de(i): return {"op": "deleteNode", "id": i}
def ch(i): return {"op": "getChildren", "id": i}
def pos(i): return {"op": "getAbsolutePosition", "id": i}
def bb(i): return {"op": "getAbsoluteBounds", "id": i}
def desc(i, a): return {"op": "isDescendant", "id": i, "ancestor": a}
def page(n): return {"op": "addPage", "name": n}

scripts = [
  [],
  [page("Page 2"), ch("0:1")],
  [c("FRAME"), c("RECTANGLE"), c("GROUP"), c("ELLIPSE"), c("LINE"), ch(P)],
  [c("FRAME", x=10, y=20, width=200, height=150, name="Card"), c("RECTANGLE", "0:3", x=5, y=6), pos("0:4"), bb("0:4"), bb("0:3")],
  [c("FRAME", parent="0:99")],
  [c("TEXT"), c("SLICE"), c("frame")],
  [{"op": "nope"}, 5, None, "x", [], {"op": "createNode"}, {"op": "createNode", "type": "FRAME", "parent": P, "overrides": [1]}],
  [{"op": "insertChildAt", "id": "0:2", "parent": "0:1", "index": "1"}, {"op": "updateNode", "id": P, "changes": None}],
  [c("FRAME"), u("0:3", name="Renamed", x=3, y=4, width=50, height=60, rotation=30, visible=False, opacity=0.5)],
  [c("RECTANGLE"), u("0:3", x=None, y="5", width=10, height=True), pos("0:3")],
  [c("RECTANGLE"), u("0:3", fills=[{"type": "SOLID", "color": {"r": 1, "g": 0, "b": 0, "a": 1}, "opacity": 1, "visible": True}], cornerRadius=8, locked=True)],
  [u("0:42", name="ghost"), u(P, layoutMode="HORIZONTAL")],
  [u(P, layoutMode="NONE", itemSpacing=0, name="Home"), u(P, paddingTop=4)],
  [c("FRAME"), u("0:3")],
  [c("FRAME", x=100, y=100), c("RECTANGLE", x=10, y=20), rp("0:4", "0:3"), pos("0:4"), ch("0:3"), ch(P)],
  [c("FRAME", x=100, y=100), c("RECTANGLE", "0:3", x=1, y=2), rp("0:3", "0:4"), ch("0:3"), ch("0:4")],
  [c("FRAME"), rp(P, "0:3"), rp("0:1", "0:3"), rp("0:3", "0:77"), rp("0:77", "0:3"), rp("0:3", P)],
  [c("FRAME", x=50, y=50, width=100, height=100, rotation=45), c("RECTANGLE", x=80, y=90, width=20, height=10), rp("0:4", "0:3"), pos("0:4"), bb("0:4")],
  [c("FRAME", x=10, y=0, width=100, height=40, flipX=True), c("RECTANGLE", x=30, y=5, width=20, height=10, rotation=15), rp("0:4", "0:3"), pos("0:4")],
  [c("FRAME", x=10, y=10, rotation=90), c("FRAME", "0:3", x=5, y=5, rotation=-30), c("RECTANGLE", "0:4", x=1, y=1), pos("0:5"), rp("0:5", P), pos("0:5"), bb("0:5")],
  [page("Second"), c("FRAME", x=7), rp("0:4", "0:3"), ch("0:3"), pos("0:4")],
  [c("FRAME"), c("RECTANGLE"), c("ELLIPSE"), ins("0:5", P, 0), ch(P), ins("0:3", P, 99), ch(P), ins("0:4", P, -1), ch(P)],
  [c("FRAME"), c("RECTANGLE"), c("ELLIPSE"), ins("0:5", P, 1.5), ins("0:3", P, -100), ch(P)],
  [c("FRAME"), c("RECTANGLE", "0:3"), ins("0:3", "0:4", 0), ins("0:3", "0:3", 0), ins("0:4", P, 0), ch(P), ch("0:3")],
  [c("FRAME", x=40, y=40), c("RECTANGLE", x=5, y=5), ins("0:4", "0:3", 0), pos("0:4"), ins("0:4", "0:404", 0)],
  [c("FRAME"), c("RECTANGLE", "0:3"), c("ELLIPSE", "0:4"), de("0:3"), ch(P), pos("0:5")],
  [c("FRAME", x=9, y=9), pos("0:3"), de("0:3"), pos("0:3"), bb("0:3"), de("0:3")],
  [de("0:1"), de(P), ch("0:1"), c("FRAME")],
  [page("B"), c("FRAME", "0:3"), de("0:3"), ch("0:1"), desc("0:4", "0:3")],
  [c("FRAME"), c("GROUP", "0:3"), c("RECTANGLE", "0:4"), desc("0:5", "0:3"), desc("0:3", "0:5"), desc("0:5", "0:5"), desc("0:5", "0:1"), desc("0:x", "0:1")],
  [c("FRAME", id="custom"), c("RECTANGLE", "custom"), ch(P), ch("custom")],
  [c("FRAME", id="0:4"), c("RECTANGLE"), ch(P)],
  [c("FRAME", x="5", y=2), c("RECTANGLE", x=1), rp("0:3", "0:4"), pos("0:3")],
  [c("FRAME", x=10), c("RECTANGLE", x=4), rp("0:4", "0:3"), u("0:3", x=20), pos("0:4"), u("0:3", name="no move"), pos("0:4")],
  [c("FRAME", x=10), pos("0:3"), u("0:3", opacity=0.2), pos("0:3"), u("0:3", y=3), pos("0:3")],
  [c("FRAME", name="Ünïcode ✓ 🎨", x=0.1, y=0.2), u("0:3", x=0.30000000000000004, width=1e21, height=1e-7), bb("0:3")],
  [c("FRAME", width=0, height=0, rotation=180), c("RECTANGLE", "0:3", x=2, y=3), pos("0:4"), rp("0:4", P), pos("0:4")],
  [c("GROUP", x=5, y=5), c("RECTANGLE", "0:3", x=1, y=1), c("FRAME", x=100), rp("0:4", "0:5"), ins("0:4", "0:3", 0), ch("0:3"), ch("0:5"), pos("0:4")],
  [c("FRAME", **{"1": "a", "zeta": 2}), u("0:3", **{"0": True, "extra": {"b": 1, "2": 3}})],
  [c("FRAME", source=None), u("0:3", x=1)],
  [page("P2"), page("P3"), ins("0:4", "0:1", 0), ch("0:1"), rp("0:3", "0:4")],
  [c("LINE", x=0, y=0, width=50, height=0, rotation=45), c("FRAME", x=20, y=20), rp("0:3", "0:4"), pos("0:3")],
  [c("FRAME", flipY=True, width=40, height=40), c("ELLIPSE", "0:3", x=2, y=3, flipX=True, width=10, height=10), pos("0:4"), rp("0:4", P), pos("0:4"), bb("0:4")],
]
with open(sys.argv[1], "w") as f:
    for s in scripts:
        f.write(json.dumps({"fn": "runGraphScript", "args": [json.dumps(s, ensure_ascii=False)]}, ensure_ascii=False) + "\n")
print(len(scripts))

# Generated scripts: random operation sequences from a fixed seed, appended to the same file.
import random
rng = random.Random(20261210)
TYPES = ["FRAME", "RECTANGLE", "GROUP", "ELLIPSE", "LINE"]
NUMS = [0, 1, 10, -5.5, 45, 90, -30, 180, 270, 12.5, 0.1, 1e-7, 300, -0.0]
ODD = ["5", None, True, "abc", [], {}, [3], "", " 7 ", False]
def rid(n):
    return rng.choice(["0:%d" % rng.randint(2, n)] * 8 + ["0:%d" % (n + 1), "0:1", "missing"])
def val(key):
    if key in ("flipX", "flipY", "visible", "locked"):
        return rng.choice([True, False, True, 0, "x"])
    if key == "name":
        return rng.choice(["A", "Layer ✓", "", "ü"])
    if key == "layoutMode":
        return rng.choice(["NONE", "HORIZONTAL", "VERTICAL"])
    return rng.choice(NUMS) if rng.random() < 0.85 else rng.choice(ODD)
GEOM = ["x", "y", "width", "height", "rotation", "flipX", "flipY"]
EXTRA = ["name", "opacity", "visible", "cornerRadius", "locked", "layoutMode", "itemSpacing"]
gen = []
for _ in range(160):
    n = 2
    ops = []
    for _ in range(rng.randint(3, 12)):
        r = rng.random()
        if r < 0.3:
            keys = rng.sample(GEOM, rng.randint(0, 4))
            o = {"op": "createNode", "type": rng.choice(TYPES if rng.random() < 0.95 else ["TEXT"]), "parent": rid(n)}
            if keys: o["overrides"] = {k: val(k) for k in keys}
            ops.append(o); n += 1
        elif r < 0.4:
            ops.append({"op": "updateNode", "id": rid(n), "changes": {k: val(k) for k in rng.sample(GEOM + EXTRA, rng.randint(1, 4))}})
        elif r < 0.52:
            ops.append({"op": "reparentNode", "id": rid(n), "parent": rid(n)})
        elif r < 0.62:
            ops.append({"op": "insertChildAt", "id": rid(n), "parent": rid(n), "index": rng.choice([0, 1, 2, -1, -2, 99, 1.5, -0.0])})
        elif r < 0.68:
            ops.append({"op": "deleteNode", "id": rid(n)})
        elif r < 0.71:
            ops.append({"op": "addPage", "name": "P"}); n += 1
        else:
            q = rng.choice(["getChildren", "getAbsolutePosition", "getAbsoluteBounds", "isDescendant"])
            o = {"op": q, "id": rid(n)}
            if q == "isDescendant": o["ancestor"] = rid(n)
            ops.append(o)
    gen.append(ops)
with open(sys.argv[1], "a") as f:
    for s in gen:
        f.write(json.dumps({"fn": "runGraphScript", "args": [json.dumps(s, ensure_ascii=False)]}, ensure_ascii=False) + "\n")
print(len(gen))

# Reparent-heavy scripts: rotated and flipped containers, layers moved between them.
moves = []
for _ in range(60):
    ops = []
    for i in range(4):
        parent = "0:2" if i < 2 else "0:%d" % rng.randint(3, 2 + i)
        ov = {"x": rng.choice(NUMS), "y": rng.choice(NUMS), "width": rng.choice([10, 40, 100, 0]),
              "height": rng.choice([10, 30, 100]), "rotation": rng.choice([0, 30, 45, 90, -60, 12.5, 180])}
        if rng.random() < 0.3: ov["flipX"] = True
        if rng.random() < 0.3: ov["flipY"] = rng.choice([True, 1, "y"])
        ops.append({"op": "createNode", "type": rng.choice(TYPES), "parent": parent, "overrides": ov})
    for _ in range(rng.randint(2, 6)):
        a, b = "0:%d" % rng.randint(2, 6), "0:%d" % rng.randint(2, 6)
        ops.append(rng.choice([{"op": "reparentNode", "id": a, "parent": b},
                               {"op": "getAbsolutePosition", "id": a},
                               {"op": "insertChildAt", "id": a, "parent": b, "index": rng.choice([0, 1, -1])}]))
    ops.append({"op": "getAbsoluteBounds", "id": "0:%d" % rng.randint(3, 6)})
    moves.append(ops)
with open(sys.argv[1], "a") as f:
    for s in moves:
        f.write(json.dumps({"fn": "runGraphScript", "args": [json.dumps(s, ensure_ascii=False)]}, ensure_ascii=False) + "\n")
