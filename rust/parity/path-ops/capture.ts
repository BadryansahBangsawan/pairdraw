/**
 * Path-op parity capture for lane PW (milestone 3): the graph half of Flatten and Outline stroke
 * (`canvas/flatten.ts`, `canvas/outline-stroke.ts`) and the boolean path operations
 * (`canvas/boolean.ts`) through the TS renderer at `003ed1ce49`, with CanvasKit and the bundled
 * fonts loaded (`headlessRenderer`), on generated graphs.
 *
 *     sh rust/parity/path-ops/capture.sh [out.jsonl]
 *
 * The script runs the ADR-043 hermetic font preload (no web font provider, no external request):
 * without it the on-demand fallback pack can fetch a face and the missing-glyph case changes.
 *
 * Each line is `{"name", "nodes":[{"type","parent","props"}...], "command", "targets"}` plus
 * `"result"`: the canonical field text of the patch a Flatten makes, the pieces of an Outline
 * stroke, the SVG path a boolean's operation writes, the box the group fit measures, or a plain
 * value. The Rust driver (`rust/parity/path-ops`) rebuilds the same graphs, runs the same
 * operations, and every case must match exactly.
 */
import { writeFile } from "node:fs/promises";
import { resolve } from "node:path";

import type { SceneNode } from "@pairdraw/scene-graph";
import { SceneGraph } from "@pairdraw/scene-graph";

import {
  canMakeBooleanSourceNode,
  makeBooleanOperationPath,
  booleanResultBounds,
} from "../../../packages/core/src/canvas/boolean.ts";
import {
  flattenLayerToVectorProps,
  flattenNodesToVectorProps,
} from "../../../packages/core/src/canvas/flatten.ts";
import {
  canOutlineStroke,
  layersToOutline,
  outlineStrokeLayer,
  type OutlinePiece,
} from "../../../packages/core/src/canvas/outline-stroke.ts";
import { headlessRenderer } from "../../../packages/core/src/io/formats/raster/headless.ts";
import { canonicalNodeFields } from "../scene-graph/types/check.ts";

const OUT = resolve(process.argv[2] ?? "rust/target/path-ops/cases.jsonl");

interface NodeSpec {
  type: string;
  parent: string;
  props: Record<string, unknown>;
}

interface Case {
  name: string;
  nodes: NodeSpec[];
  command: string;
  targets: string[];
  result: unknown;
}

const solid = (r: number, g: number, b: number) => ({
  type: "SOLID",
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true,
});

const node = (type: string, parent: string, props: Record<string, unknown>): NodeSpec => ({
  type,
  parent,
  props,
});

/** The cases: ids are assigned "n1", "n2", ... in creation order on both sides. */
function cases(): { name: string; nodes: NodeSpec[]; command: string; targets: string[] }[] {
  const list: { name: string; nodes: NodeSpec[]; command: string; targets: string[] }[] = [];

  list.push({
    name: "flatten-rect",
    nodes: [
      node("RECTANGLE", "@page", {
        x: 10,
        y: 20,
        width: 100,
        height: 60,
        fills: [solid(1, 0, 0)],
        strokes: [{ ...solid(0, 0, 0), weight: 2, align: "INSIDE" }],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-rect-turned",
    nodes: [
      node("RECTANGLE", "@page", {
        x: 10,
        y: 20,
        width: 100,
        height: 60,
        rotation: 30,
        fills: [solid(0, 0.5, 1)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-rect-ellipse",
    nodes: [
      node("RECTANGLE", "@page", {
        x: 0,
        y: 0,
        width: 80,
        height: 40,
        fills: [solid(1, 0, 0)],
      }),
      node("ELLIPSE", "@page", {
        x: 30,
        y: 10,
        width: 60,
        height: 60,
        fills: [solid(0, 1, 0)],
      }),
    ],
    command: "flatten-nodes",
    targets: ["n1", "n2"],
  });
  list.push({
    name: "outline-stroke-rect",
    nodes: [
      node("RECTANGLE", "@page", {
        x: 5,
        y: 6,
        width: 90,
        height: 50,
        rotation: 15,
        fills: [solid(0.2, 0.3, 0.4)],
        strokes: [{ ...solid(0, 0, 0), weight: 4, align: "CENTER" }],
      }),
    ],
    command: "outline-layer",
    targets: ["n1"],
  });
  list.push({
    name: "outline-stroke-ellipse-outside",
    nodes: [
      node("ELLIPSE", "@page", {
        x: 0,
        y: 0,
        width: 40,
        height: 30,
        fills: [solid(1, 1, 1)],
        strokes: [{ ...solid(1, 0, 0), weight: 3, align: "OUTSIDE" }],
      }),
    ],
    command: "outline-layer",
    targets: ["n1"],
  });
  list.push({
    name: "outline-layers-group",
    nodes: [
      node("GROUP", "@page", { x: 0, y: 0, width: 200, height: 100 }),
      node("RECTANGLE", "n1", {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        fills: [solid(1, 0, 0)],
        strokes: [{ ...solid(0, 0, 0), weight: 2, align: "INSIDE" }],
      }),
      node("RECTANGLE", "n1", {
        x: 100,
        y: 0,
        width: 100,
        height: 100,
        fills: [solid(0, 0, 1)],
      }),
    ],
    command: "layers-to-outline",
    targets: ["n1"],
  });
  list.push({
    name: "boolean-union-rects",
    nodes: [
      node("BOOLEAN_OPERATION", "@page", {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        booleanOperation: "UNION",
      }),
      node("RECTANGLE", "n1", {
        x: 0,
        y: 0,
        width: 60,
        height: 60,
        fills: [solid(1, 0, 0)],
      }),
      node("RECTANGLE", "n1", {
        x: 30,
        y: 30,
        width: 60,
        height: 60,
        fills: [solid(0, 1, 0)],
      }),
    ],
    command: "boolean-path",
    targets: ["n1"],
  });
  list.push({
    name: "boolean-subtract-rounded",
    nodes: [
      node("BOOLEAN_OPERATION", "@page", {
        x: 4,
        y: 8,
        width: 100,
        height: 100,
        booleanOperation: "SUBTRACT",
        cornerRadius: 12,
      }),
      node("ELLIPSE", "n1", {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
        fills: [solid(1, 0, 0)],
      }),
      node("RECTANGLE", "n1", {
        x: 50,
        y: 0,
        width: 100,
        height: 100,
        fills: [solid(0, 1, 0)],
      }),
    ],
    command: "boolean-path",
    targets: ["n1"],
  });
  list.push({
    name: "boolean-bounds-rounded",
    nodes: [
      node("BOOLEAN_OPERATION", "@page", {
        x: 4,
        y: 8,
        width: 10,
        height: 10,
        booleanOperation: "UNION",
        cornerRadius: 6,
        rotation: 0,
      }),
      node("RECTANGLE", "n1", {
        x: 0,
        y: 0,
        width: 60,
        height: 20,
        fills: [solid(1, 0, 0)],
      }),
      node("RECTANGLE", "n1", {
        x: 20,
        y: 40,
        width: 20,
        height: 60,
        fills: [solid(0, 1, 0)],
      }),
    ],
    command: "boolean-bounds",
    targets: ["n1"],
  });
  // Text cases (lane TXO): a text layer's glyph outlines, which need the loaded faces
  // (`getTextOutlineSupport`) and the paragraph the renderer shapes.
  list.push({
    name: "flatten-text",
    nodes: [
      node("TEXT", "@page", {
        x: 8,
        y: 12,
        width: 160,
        height: 44,
        text: "Hello",
        fontSize: 32,
        fontFamily: "Inter",
        fontWeight: 400,
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-text-styles",
    nodes: [
      node("TEXT", "@page", {
        x: 4,
        y: 6,
        width: 220,
        height: 96,
        text: "Big bold\nsmall italic",
        fontSize: 24,
        fontFamily: "Inter",
        fontWeight: 400,
        styleRuns: [
          { start: 0, length: 8, style: { fontSize: 40, fontWeight: 700 } },
          { start: 9, length: 12, style: { fontSize: 16, italic: true } },
        ],
        fills: [solid(0.1, 0.2, 0.3)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-text-in-group",
    nodes: [
      node("GROUP", "@page", { x: 0, y: 0, width: 240, height: 80 }),
      node("TEXT", "n1", {
        x: 0,
        y: 10,
        width: 140,
        height: 40,
        text: "Hi",
        fontSize: 36,
        fontFamily: "Inter",
        fills: [solid(1, 0, 0)],
      }),
      node("RECTANGLE", "n1", {
        x: 120,
        y: 0,
        width: 40,
        height: 60,
        fills: [solid(0, 0, 1)],
      }),
    ],
    command: "flatten-nodes",
    targets: ["n1"],
  });
  list.push({
    name: "boolean-union-text-rect",
    nodes: [
      node("BOOLEAN_OPERATION", "@page", {
        x: 0,
        y: 0,
        width: 200,
        height: 60,
        booleanOperation: "UNION",
      }),
      node("TEXT", "n1", {
        x: 0,
        y: 0,
        width: 120,
        height: 40,
        text: "Pa",
        fontSize: 32,
        fontFamily: "Inter",
        fills: [solid(0, 0, 0)],
      }),
      node("RECTANGLE", "n1", {
        x: 80,
        y: 20,
        width: 80,
        height: 40,
        fills: [solid(0, 1, 0)],
      }),
    ],
    command: "boolean-path",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-text-missing-glyph",
    nodes: [
      node("TEXT", "@page", {
        x: 0,
        y: 0,
        width: 200,
        height: 40,
        text: "Hi 漢",
        fontSize: 24,
        fontFamily: "Inter",
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "outline-text-stroke",
    nodes: [
      node("TEXT", "@page", {
        x: 10,
        y: 5,
        width: 140,
        height: 40,
        text: "Go",
        fontSize: 30,
        fontFamily: "Inter",
        fontWeight: 600,
        fills: [solid(1, 1, 1)],
        strokes: [{ ...solid(0, 0, 0), weight: 2, align: "CENTER" }],
      }),
    ],
    command: "outline-layer",
    targets: ["n1"],
  });
  list.push({
    name: "can-outline-text",
    nodes: [
      node("TEXT", "@page", {
        x: 0,
        y: 0,
        width: 120,
        height: 40,
        text: "Ab",
        fontSize: 28,
        fontFamily: "Inter",
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "can-outline",
    targets: ["n1"],
  });
  list.push({
    name: "boolean-source-nodes",
    nodes: [
      node("RECTANGLE", "@page", {
        x: 0,
        y: 0,
        width: 60,
        height: 20,
        fills: [solid(1, 0, 0)],
        strokes: [{ ...solid(0, 0, 0), weight: 2, align: "INSIDE" }],
      }),
    ],
    command: "can-outline",
    targets: ["n1"],
  });
  // Text outline layout fallback cases (lane TXO2): `shapedOutlines` returns `null` when
  // `canShape` rejects the node (path text, or a case transform that changes UTF-16 length such
  // as `ß` -> `SS`), so `canvas/text/outlines.ts` falls back to `textNodeToOutlineLayout(node)`.
  const curvedPath = {
    network: {
      vertices: [
        { x: 0, y: 40 },
        { x: 160, y: 40 },
      ],
      segments: [
        { start: 0, end: 1, tangentStart: { x: 40, y: -30 }, tangentEnd: { x: -40, y: -30 } },
      ],
      regions: [],
    },
    normalizedSize: { x: 160, y: 60 },
    tValue: 0,
    forward: true,
  };
  list.push({
    name: "flatten-text-on-path",
    nodes: [
      node("TEXT", "@page", {
        x: 10,
        y: 12,
        width: 160,
        height: 60,
        text: "Curved",
        textPathData: curvedPath,
        fontSize: 28,
        fontFamily: "Inter",
        fontWeight: 400,
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "outline-text-on-path",
    nodes: [
      node("TEXT", "@page", {
        x: 6,
        y: 8,
        width: 140,
        height: 50,
        text: "Arc",
        textPathData: curvedPath,
        fontSize: 26,
        fontFamily: "Inter",
        fontWeight: 600,
        fills: [solid(1, 1, 1)],
        strokes: [{ ...solid(0, 0, 0), weight: 2, align: "CENTER" }],
      }),
    ],
    command: "outline-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-text-case-fallback",
    nodes: [
      node("TEXT", "@page", {
        x: 8,
        y: 10,
        width: 160,
        height: 60,
        text: "Straße",
        textCase: "UPPER",
        fontSize: 28,
        fontFamily: "Inter",
        fontWeight: 400,
        textAlignHorizontal: "CENTER",
        textAlignVertical: "CENTER",
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  list.push({
    name: "flatten-text-fallback-wrapped",
    nodes: [
      node("TEXT", "@page", {
        x: 4,
        y: 6,
        width: 90,
        height: 120,
        text: "Hello world\nStraße bold",
        textCase: "UPPER",
        textAutoResize: "HEIGHT",
        fontSize: 20,
        fontFamily: "Inter",
        fontWeight: 400,
        textAlignHorizontal: "RIGHT",
        letterSpacing: { value: 1.5, unit: "PIXELS" },
        lineHeight: { value: 28, unit: "PIXELS" },
        styleRuns: [{ start: 19, length: 4, style: { fontWeight: 700, italic: true } }],
        fills: [solid(0.2, 0.4, 0.6)],
      }),
    ],
    command: "flatten-layer",
    targets: ["n1"],
  });
  // A line gives a boolean its shaft, stopped short of a triangle head, and its heads
  // (`makeLineStrokeOutline`); one operand keeps the outline as it is.
  const heads = [
    "ARROW_LINES",
    "ARROW_EQUILATERAL",
    "TRIANGLE_FILLED",
    "DIAMOND_FILLED",
    "CIRCLE_FILLED",
  ];
  for (const [name, cap, width, height] of [
    ...heads.map((cap) => [`boolean-line-${cap.toLowerCase()}`, cap, 90, 40] as const),
    ["boolean-line-shorter-than-its-heads", "TRIANGLE_FILLED", 20, 0] as const,
  ]) {
    list.push({
      name,
      nodes: [
        node("BOOLEAN_OPERATION", "@page", {
          x: 0,
          y: 0,
          width: 100,
          height: 60,
          booleanOperation: "UNION",
        }),
        node("LINE", "n1", {
          x: 0,
          y: 0,
          width,
          height,
          strokes: [{ ...solid(0, 0, 0), weight: 6, align: "CENTER", cap }],
        }),
      ],
      command: "boolean-path",
      targets: ["n1"],
    });
  }
  // A vector strokes its regions on their side and its loose segments on their centre line
  // (`addVectorStrokeOutlines`).
  const still = { x: 0, y: 0 };
  const joined = (start: number, end: number) => ({
    start,
    end,
    tangentStart: still,
    tangentEnd: still,
  });
  const square = [
    { x: 0, y: 0 },
    { x: 60, y: 0 },
    { x: 60, y: 60 },
    { x: 0, y: 60 },
  ];
  for (const align of ["INSIDE", "OUTSIDE", "CENTER"]) {
    list.push({
      name: `boolean-vector-loose-${align.toLowerCase()}`,
      nodes: [
        node("BOOLEAN_OPERATION", "@page", {
          x: 0,
          y: 0,
          width: 150,
          height: 60,
          booleanOperation: "UNION",
        }),
        node("VECTOR", "n1", {
          x: 0,
          y: 0,
          width: 150,
          height: 60,
          fills: [],
          strokes: [{ ...solid(0, 0, 0), weight: 8, align }],
          vectorNetwork: {
            vertices: [...square, { x: 150, y: 30 }],
            segments: [joined(0, 1), joined(1, 2), joined(2, 3), joined(3, 0), joined(1, 4)],
            regions: [{ windingRule: "NONZERO", loops: [[0, 1, 2, 3]] }],
          },
        }),
      ],
      command: "boolean-path",
      targets: ["n1"],
    });
  }
  // The first operand is copied with its fill rule, so the hole of an even-odd ring stays open.
  list.push({
    name: "boolean-evenodd-ring-first",
    nodes: [
      node("BOOLEAN_OPERATION", "@page", {
        x: 0,
        y: 0,
        width: 160,
        height: 80,
        booleanOperation: "UNION",
      }),
      node("VECTOR", "n1", {
        x: 0,
        y: 0,
        width: 60,
        height: 60,
        fills: [solid(0, 0, 0)],
        vectorNetwork: {
          vertices: [
            ...square,
            { x: 20, y: 20 },
            { x: 40, y: 20 },
            { x: 40, y: 40 },
            { x: 20, y: 40 },
          ],
          segments: [
            joined(0, 1),
            joined(1, 2),
            joined(2, 3),
            joined(3, 0),
            joined(4, 5),
            joined(5, 6),
            joined(6, 7),
            joined(7, 4),
          ],
          regions: [
            {
              windingRule: "EVENODD",
              loops: [
                [0, 1, 2, 3],
                [4, 5, 6, 7],
              ],
            },
          ],
        },
      }),
      node("RECTANGLE", "n1", {
        x: 100,
        y: 0,
        width: 60,
        height: 60,
        fills: [solid(0, 0, 0)],
      }),
    ],
    command: "boolean-path",
    targets: ["n1"],
  });
  return list;
}

function build(graph: SceneGraph, specs: NodeSpec[]): SceneNode[] {
  const ids = new Map<string, string>();
  const made: SceneNode[] = [];
  const idOf = (parent: string) =>
    parent === "@page" ? graph.getPages()[0].id : ids.get(parent)!;
  for (const [index, spec] of specs.entries()) {
    const node = graph.createNode(spec.type as never, idOf(spec.parent), spec.props);
    ids.set(`n${index + 1}`, node.id);
    made.push(node);
  }
  return made;
}

function piece(p: OutlinePiece | null) {
  if (!p) return null;
  return {
    type: p.type,
    props: canonicalNodeFields(p.props as Record<string, unknown>),
    children: p.children.map((child) => canonicalNodeFields(child as Record<string, unknown>)),
  };
}

const { renderer } = await headlessRenderer();
const out: Case[] = [];
for (const item of cases()) {
  const graph = new SceneGraph();
  const made = build(graph, item.nodes);
  const target = (name: string) => made[Number(name.slice(1)) - 1];
  // The faces a text layer needs are loaded on demand, as the app's paint pass demands them:
  // the export preparation settles them (and lays the document out) before the operation runs.
  if (item.nodes.some((spec) => spec.type === "TEXT")) {
    await renderer.prepareForExport(
      graph,
      graph.getPages()[0].id,
      made.map((node) => node.id)
    );
  }
  let result: unknown;
  switch (item.command) {
    case "flatten-layer": {
      const props = flattenLayerToVectorProps(renderer, graph, target(item.targets[0]));
      result = props ? canonicalNodeFields(props as unknown as Record<string, unknown>) : null;
      break;
    }
    case "flatten-nodes": {
      const props = flattenNodesToVectorProps(
        renderer,
        graph,
        item.targets.map(target)
      );
      result = props ? canonicalNodeFields(props as unknown as Record<string, unknown>) : null;
      break;
    }
    case "outline-layer": {
      const outlined = outlineStrokeLayer(renderer, target(item.targets[0]), graph);
      result = outlined
        ? { fill: piece(outlined.fill), stroke: piece(outlined.stroke) }
        : null;
      break;
    }
    case "layers-to-outline":
      result = layersToOutline(item.targets.map(target), graph).map((n) =>
        made.findIndex((seen) => seen.id === n.id)
      );
      break;
    case "boolean-path":
      result = makeBooleanOperationPath(renderer, target(item.targets[0]), graph)?.toSVGString() ?? null;
      break;
    case "boolean-bounds":
      result = booleanResultBounds(renderer, graph)(target(item.targets[0])) ?? null;
      break;
    case "can-outline":
      result = {
        outline: canOutlineStroke(target(item.targets[0])),
        source: canMakeBooleanSourceNode(target(item.targets[0]), graph),
      };
      break;
    default:
      throw new Error(`unknown command ${item.command}`);
  }
  out.push({ ...item, result });
}
await writeFile(
  OUT,
  out.map((entry) => JSON.stringify(entry)).join("\n") + "\n"
);
console.log(`${out.length} cases -> ${OUT}`);
