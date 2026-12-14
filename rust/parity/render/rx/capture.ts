/**
 * Extra raster export parity cases for lane RX (`core-raster-export`):
 * - `rx-trim-transparent`: `trimTransparent: true` with >= 2 px transparent margin (cropped)
 * - `rx-trim-inset-1`: `trimTransparent: true` with 1 px transparent margin (not cropped)
 * - `rx-1x-no-supersample`: `exportRenderScale === 1` (`7501x5000`, `w*h*4 > 150_000_000`)
 * - `rx-thumbnail`: `headlessRenderThumbnail` (256x256 fit)
 * - `rx-display-p3`: `documentColorSpace = 'display-p3'`
 *
 * Reuses the `instrument` pattern from `../capture.ts` without modifying it.
 */
import { mkdir, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

import type { Canvas, CanvasKit } from "canvaskit-wasm";

import type { SceneGraph } from "@pairdraw/scene-graph";

import { skColorSpace } from "../../../../packages/core/src/canvas/renderer/colors.ts";
import {
  headlessRenderNodes,
  headlessRenderThumbnail,
  initCanvasKit,
} from "../../../../packages/core/src/io/formats/raster/index.ts";
import { headlessRenderer } from "../../../../packages/core/src/io/formats/raster/headless.ts";
import { jsxGraph, REPO } from "../fixtures.ts";

const OUT = resolve(
  process.argv[2] ?? join(REPO, "rust/target/render-parity/rx-cases"),
);

interface Grab {
  direct: Uint8Array;
  width: number;
  height: number;
  supersampled: boolean;
  colorSpace: string;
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
    const supersampled = renderer.supersampledOutput !== null;
    const profile = graph.documentColorSpace ?? "srgb";
    original(canvas, graph, pageId);
    const info = {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: skColorSpace(ck, profile),
    };
    const direct = canvas.readPixels(0, 0, info);
    if (!(direct instanceof Uint8Array)) {
      throw new Error("capture failed: readPixels returned null");
    }
    grabs.push({ direct, width, height, supersampled, colorSpace: profile });
  };
  return grabs;
}

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true });
  await mkdir(OUT, { recursive: true });

  const ck = await initCanvasKit();
  const { renderer } = await headlessRenderer(ck);
  const grabs = instrument(ck, renderer);
  const manifest: string[] = [];

  const record = async (
    name: string,
    klass: string,
    trimTransparent: boolean,
    run: () => Promise<Uint8Array | null>,
  ) => {
    const before = grabs.length;
    const png = await run();
    if (!png || grabs.length !== before + 1) {
      throw new Error(`${name}: expected one render pass and PNG output`);
    }
    const grab = grabs[before];
    if (!grab) throw new Error(`${name}: missing grab`);
    const outputW = grab.supersampled ? grab.width / 2 : grab.width;
    const outputH = grab.supersampled ? grab.height / 2 : grab.height;
    await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct);
    await writeFile(join(OUT, `${name}.export.png`), png);
    manifest.push(
      `${name}\t${klass}\t${grab.width}\t${grab.height}\t${outputW}\t${outputH}\t${trimTransparent}\t${grab.colorSpace}\n`,
    );
    console.error(
      `${name} ${klass} render=${grab.width}x${grab.height} out=${outputW}x${outputH} trim=${trimTransparent} cs=${grab.colorSpace}`,
    );
  };

  // 1. trimTransparent: true with generous transparent margins (>= 2 px)
  {
    const graph = await jsxGraph(
      "rx-trim-transparent",
      `<Frame name="Root" w={200} h={160}>
        <Rectangle name="Card" x={30} y={24} w={110} h={92} rounded={12} bg="#e11d48" />
        <Ellipse name="Dot" x={120} y={88} w={40} h={40} bg="#2563eb" opacity={0.75} />
      </Frame>`,
    );
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    const nodeIds = graph.getNode(page.id)?.childIds ?? [];
    await record("rx-trim-transparent", "trim", true, () =>
      headlessRenderNodes(graph, page.id, nodeIds, { scale: 1, trimTransparent: true }, ck),
    );
  }

  // 2. trimTransparent: true with 1 px margin on every side (< MIN_TRANSPARENT_TRIM_INSET)
  {
    const graph = await jsxGraph(
      "rx-trim-inset-1",
      `<Frame name="Root" w={100} h={80}>
        <Rectangle name="Inner" x={1} y={1} w={98} h={78} bg="#16a34a" />
      </Frame>`,
    );
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    const nodeIds = graph.getNode(page.id)?.childIds ?? [];
    await record("rx-trim-inset-1", "trim", true, () =>
      headlessRenderNodes(graph, page.id, nodeIds, { scale: 1, trimTransparent: true }, ck),
    );
  }

  // 3. 1x export (no supersampling): 7501x5000 = 37,505,000 px -> w*h*4 = 150,020,000 > 150,000,000
  {
    const graph = await jsxGraph(
      "rx-1x-no-supersample",
      `<Frame name="Huge" w={7501} h={5000} bg="#0f172a">
        <Rectangle name="Panel" x={200} y={200} w={7101} h={4600} rounded={64} bg="#38bdf8" />
      </Frame>`,
    );
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    const nodeIds = graph.getNode(page.id)?.childIds ?? [];
    await record("rx-1x-no-supersample", "scale1x", false, () =>
      headlessRenderNodes(graph, page.id, nodeIds, { scale: 1 }, ck),
    );
  }

  // 4. Thumbnail export (`headlessRenderThumbnail`)
  {
    const graph = await jsxGraph(
      "rx-thumbnail",
      `<Frame name="Card" w={400} h={240} bg="#f8fafc" rounded={16}>
        <Rectangle name="Accent" x={24} y={24} w={352} h={80} rounded={8} bg="#6366f1" />
        <Ellipse name="Badge" x={40} y={136} w={64} h={64} bg="#f59e0b" />
      </Frame>`,
    );
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    await record("rx-thumbnail", "thumbnail", false, () =>
      headlessRenderThumbnail(graph, page.id, 256, 256, "PNG", 100, ck),
    );
  }

  // 5. Display P3 document colour space
  {
    const graph = await jsxGraph(
      "rx-display-p3",
      `<Frame name="P3" w={160} h={120} bg="#111827">
        <Rectangle name="Vivid" x={20} y={20} w={120} h={80} rounded={10} bg="#ff2d55" />
      </Frame>`,
    );
    graph.documentColorSpace = "display-p3";
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    const nodeIds = graph.getNode(page.id)?.childIds ?? [];
    await record("rx-display-p3", "display-p3", false, () =>
      headlessRenderNodes(graph, page.id, nodeIds, { scale: 1 }, ck),
    );
  }

  await writeFile(join(OUT, "manifest.tsv"), manifest.join(""));
  console.error(`captured ${manifest.length} rx cases into ${OUT}`);
}

await main();
