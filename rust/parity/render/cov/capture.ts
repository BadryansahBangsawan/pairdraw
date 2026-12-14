/**
 * Lane COV captures: renderer parity recordings for in-scope TS functions no existing fixture
 * reaches (row 3.2/3.3 ledger gaps). Same recipe as `../capture.ts` and ADR-042: render the page
 * through the TS renderer at `003ed1ce49` on a 2× surface, record the serialized SkPicture, the
 * direct CanvasKit pixels, and the scene script the Rust harness replays.
 *
 *     sh rust/parity/render/cov/capture.sh [out-dir]
 */
import { mkdir, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

import type { CanvasKit, Canvas } from "canvaskit-wasm";
import { fromUint8Array } from "js-base64";

import type { SceneGraph } from "@pairdraw/scene-graph";

import { compileShader, shaderSamplers } from "../../../../packages/core/src/canvas/shaders/compile.ts";
import {
  headlessRenderNodes,
  initCanvasKit,
} from "../../../../packages/core/src/io/formats/raster/index.ts";
import { headlessRenderer } from "../../../../packages/core/src/io/formats/raster/headless.ts";
import { encodeNode } from "../../scene-graph/core.ts";
import { jsxGraph, REPO } from "../fixtures.ts";

const OUT = resolve(
  process.argv[2] ?? join(REPO, "rust/target/render-parity/cov"),
);

/** A shader that samples the layer's SDF (`@sdf`), which reaches sdf.ts makeSdfImage/sdfShader. */
const SDF_RECT = `/* @sdf */
uniform sampler2D u_sdf;
void main() {
  vec2 uv = gl_FragCoord.xy / vec2(200.0, 150.0);
  float d = texture2D(u_sdf, uv).r;
  gl_FragColor = vec4(d, 0.4, 1.0 - d, 1.0);
}`;

const SDF_OVAL = `/* @sdf */
uniform sampler2D u_sdf;
void main() {
  vec2 uv = gl_FragCoord.xy / vec2(150.0, 120.0);
  float d = texture2D(u_sdf, uv).r;
  gl_FragColor = vec4(1.0 - d, d, 0.5, 1.0);
}`;

const SDF_JSX = `<Frame name="CovSdfScene" w={480} h={320} bg="#ffffff">
  <Frame name="SdfRect" x={40} y={40} w={200} h={150} rounded={24} fills={[shaderSource(${JSON.stringify(SDF_RECT)})]} />
  <Ellipse name="SdfOval" x={290} y={40} w={150} h={120} fills={[shaderSource(${JSON.stringify(SDF_OVAL)})]} />
  <Frame name="SdfPlain" x={40} y={220} w={120} h={70} bg="#e2e8f0" />
</Frame>`;

/** Two paragraphs with a first-line indent, which reaches addFirstLineIndent. */
const INDENT_JSX = `<Frame name="CovIndentScene" w={480} h={320} bg="#ffffff">
  <Text x={20} y={20} w={400} h={280} size={15} color="#0f172a" paragraphIndent={28} paragraphSpacing={10}>First paragraph begins at the indent and wraps onto a second line inside this text block.
Second paragraph starts here too, and this one has enough words to wrap once more.
Third paragraph closes the block.</Text>
</Frame>`;

interface Grab {
  picture: Uint8Array;
  direct: Uint8Array;
  width: number;
  height: number;
  matrix: number[];
  supersampled: number[] | null;
}

type Renderer = {
  renderSceneToCanvas: (c: Canvas, g: SceneGraph, p: string) => void;
  supersampledOutput: { outputFromWorld: number[] } | null;
};

function instrument(ck: CanvasKit, renderer: Renderer) {
  const grabs: Grab[] = [];
  const original = renderer.renderSceneToCanvas.bind(renderer);
  renderer.renderSceneToCanvas = (canvas, graph, pageId) => {
    const clip = canvas.getDeviceClipBounds();
    const width = clip[2] - clip[0];
    const height = clip[3] - clip[1];
    const matrix = [...canvas.getTotalMatrix()];
    const supersampled = renderer.supersampledOutput
      ? [...renderer.supersampledOutput.outputFromWorld]
      : null;
    const recorder = new ck.PictureRecorder();
    const recording = recorder.beginRecording(ck.XYWHRect(0, 0, width, height));
    recording.concat(canvas.getTotalMatrix());
    original(recording, graph, pageId);
    const picture = recorder.finishRecordingAsPicture();
    const bytes = picture.serialize();
    picture.delete();
    recorder.delete();
    original(canvas, graph, pageId);
    const info = {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB,
    };
    const direct = canvas.readPixels(0, 0, info);
    if (!bytes || !(direct instanceof Uint8Array))
      throw new Error("capture failed");
    grabs.push({ picture: bytes, direct, width, height, matrix, supersampled });
  };
  return grabs;
}

function sceneJSON(graph: SceneGraph, pageId: string, grab: Grab): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node));
  const script = `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(",")}]}]`;
  const images: Record<string, string> = {};
  for (const [hash, bytes] of graph.images)
    images[hash] = fromUint8Array(bytes);
  return `${JSON.stringify(
    {
      pageId,
      width: grab.width,
      height: grab.height,
      matrix: grab.matrix,
      supersampledOutput: grab.supersampled,
      documentColorSpace: graph.documentColorSpace ?? null,
      images,
      script,
    },
    null,
    1,
  )}\n`;
}

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true });
  await mkdir(OUT, { recursive: true });
  const ck = await initCanvasKit();
  for (const [source, label] of [
    [SDF_RECT, "cov-sdf-shader rect"],
    [SDF_OVAL, "cov-sdf-shader oval"],
  ] as const) {
    const compiled = compileShader(ck, source);
    if (!compiled.effect || compiled.error)
      throw new Error(`${label}: shader did not compile: ${compiled.error}`);
    if (shaderSamplers(compiled).length !== 1)
      throw new Error(`${label}: expected one @sdf sampler`);
  }
  const { renderer } = await headlessRenderer(ck);
  const grabs = instrument(ck, renderer);
  const manifest: string[] = [];
  for (const [name, jsx] of [
    ["cov-sdf-shader", SDF_JSX],
    ["cov-text-indent", INDENT_JSX],
  ] as const) {
    const graph = await jsxGraph(name, jsx);
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    if (name === "cov-text-indent") {
      const indented = [...graph.nodes.values()].find(
        (node) => (node.paragraphIndent ?? 0) > 0,
      );
      if (!indented) throw new Error("cov-text-indent: no node has paragraphIndent > 0");
    }
    const before = grabs.length;
    const nodeIds = graph.getNode(page.id)?.childIds ?? [];
    await headlessRenderNodes(graph, page.id, nodeIds, { scale: 1 }, ck);
    if (grabs.length !== before + 1)
      throw new Error(`${name}: expected one render pass`);
    const grab = grabs[before]!;
    await writeFile(join(OUT, `${name}.skp`), grab.picture);
    await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct);
    await writeFile(join(OUT, `${name}.scene.json`), sceneJSON(graph, page.id, grab));
    manifest.push(`${name}\tscene\t${grab.width}\t${grab.height}\n`);
    console.error(`${name} ${grab.width}x${grab.height}`);
  }
  await writeFile(join(OUT, "manifest.tsv"), manifest.join(""));
  console.error(`captured ${manifest.length} fixtures into ${OUT}`);
}

await main();
