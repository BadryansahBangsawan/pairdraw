/**
 * Path-op parity capture for lane PW (milestone 3): the graph half of Flatten and Outline stroke
 * (`canvas/flatten.ts`, `canvas/outline-stroke.ts`) and the boolean path operations
 * (`canvas/boolean.ts`) through the TS renderer at `003ed1ce49`, with CanvasKit and the bundled
 * fonts loaded (`headlessRenderer`), on generated graphs.
 *
 *     bun rust/parity/path-ops/capture.ts [out.jsonl]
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
