/**
 * Renderer parity capture for rows 3.2 and 3.3 (ADR-042). For every fixture it renders the page
 * the way the raster export does (`headlessRenderNodes`: a 2× supersampled raster surface) through
 * the TS renderer at `003ed1ce49`, and writes, from the 2× surface before the downsample:
 *
 * - `<name>.skp`: the SkPicture CanvasKit records for the same `renderSceneToCanvas` calls;
 * - `<name>.direct.rgba`: the pixels CanvasKit drew directly (premultiplied RGBA, sRGB);
 * - `<name>.export.png`: the export's PNG (the ADR-040 reference for the raster export);
 * - `<name>.scene.json`: what the renderer was given: a scene-graph script whose one
 *   `loadSnapshot` op rebuilds the graph (`sg_script::build_graph`), the page id, the canvas matrix
 *   at the call, the surface size, `supersampledOutput`, the document colour space and the images.
 *
 * The Rust harness (`rust/renderer-parity`) plays each `.skp` with Skia m158 and renders the scene
 * with the Rust renderer on the same Skia: the two must match on every byte. `manifest.tsv` lists
 * name, class, width and height. Run it through `capture.sh`, which isolates fonts and HOME.
 */
import { mkdir, rm, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";

import type { Canvas, CanvasKit } from "canvaskit-wasm";
import { fromUint8Array } from "js-base64";

import type { SceneGraph } from "@pairdraw/scene-graph";

import {
  loadDocument,
  measureDocumentText,
  populateDocumentPage,
} from "../../../packages/cli/src/headless.ts";
import {
  headlessRenderNodes,
  initCanvasKit,
} from "../../../packages/core/src/io/formats/raster/index.ts";
import { headlessRenderer } from "../../../packages/core/src/io/formats/raster/headless.ts";
import { encodeNode } from "../scene-graph/core.ts";
import {
  DOCUMENT_FIXTURES,
  type FixtureClass,
  JSX_FIXTURES,
  jsxGraph,
  RENDERER_FIXTURES,
  REPO,
} from "./fixtures.ts";

const OUT = resolve(
  process.argv[2] ?? join(REPO, "rust/target/render-parity/capture"),
);
/** Only the fixtures whose name starts with one of these prefixes (all when none is given). */
const ONLY = process.argv.slice(3);

interface Grab {
  picture: Uint8Array;
  direct: Uint8Array;
  width: number;
  height: number;
  matrix: number[];
  supersampled: number[] | null;
}

interface EmojiRaster {
  key: string;
  text: string;
  skp: Uint8Array;
  pixels: Uint8Array;
}

/** A filename for an emoji text: its code points in hex. */
function emojiKey(text: string): string {
  const points = Array.from(text, (character) =>
    (character.codePointAt(0) ?? 0).toString(16)
  );
  return `emoji-${points.join("-")}`;
}

/**
 * Records every emoji raster `rasterizeNotoEmoji` paints: a 160 px surface whose canvas also
 * mirrors its calls into a `PictureRecorder`, so the paragraph draw can be replayed on Skia m158.
 */
function instrumentEmojiRasters(ck: CanvasKit): Map<string, EmojiRaster> {
  const rasters = new Map<string, EmojiRaster>();
  const paragraphText = new WeakMap<object, string>();

  const makeFromFontCollection =
    ck.ParagraphBuilder.MakeFromFontCollection.bind(ck.ParagraphBuilder);
  ck.ParagraphBuilder.MakeFromFontCollection = (style, collection) => {
    const builder = makeFromFontCollection(style, collection);
    let text = "";
    return new Proxy(builder, {
      get(target, prop) {
        if (prop === "addText") {
          return (value: string) => {
            text += value;
            return target.addText(value);
          };
        }
        if (prop === "build") {
          return () => {
            const paragraph = target.build();
            paragraphText.set(paragraph as unknown as object, text);
            return paragraph;
          };
        }
        const value = Reflect.get(target, prop, target);
        return typeof value === "function" ? value.bind(target) : value;
      },
    });
  };

  const makeSurface = ck.MakeSurface.bind(ck);
  ck.MakeSurface = (width: number, height: number) => {
    const surface = makeSurface(width, height);
    if (!surface || width !== 160 || height !== 160) return surface;
    const realCanvas = surface.getCanvas();
    const recorder = new ck.PictureRecorder();
    const recording = recorder.beginRecording(ck.XYWHRect(0, 0, width, height));
    let text = "";
    const mirror = (prop: string | symbol, args: unknown[]) => {
      const method = Reflect.get(recording, prop, recording);
      if (typeof method === "function") method.apply(recording, args);
    };
    const canvas = new Proxy(realCanvas, {
      get(target, prop) {
        const value = Reflect.get(target, prop, target);
        if (typeof value !== "function") return value;
        if (prop === "drawParagraph") {
          return (paragraph: object, x: number, y: number) => {
            text = paragraphText.get(paragraph) ?? "";
            const result = value.call(target, paragraph, x, y);
            mirror(prop, [paragraph, x, y]);
            return result;
          };
        }
        return (...args: unknown[]) => {
          const result = value.apply(target, args);
          mirror(prop, args);
          return result;
        };
      },
    });
    const wrapped = new Proxy(surface, {
      get(target, prop) {
        if (prop === "getCanvas") return () => canvas;
        if (prop === "makeImageSnapshot") {
          return () => {
            const image = target.makeImageSnapshot();
            const pixels = image.readPixels(0, 0, {
              width,
              height,
              colorType: ck.ColorType.RGBA_8888,
              alphaType: ck.AlphaType.Premul,
              colorSpace: ck.ColorSpace.SRGB,
            });
            const picture = recorder.finishRecordingAsPicture();
            const skp = picture.serialize();
            picture.delete();
            recorder.delete();
            if (!(pixels instanceof Uint8Array) || !skp)
              throw new Error("emoji raster capture failed");
            const key = emojiKey(text);
            rasters.set(key, { key, text, skp, pixels });
            return image;
          };
        }
        const value = Reflect.get(target, prop, target);
        return typeof value === "function" ? value.bind(target) : value;
      },
    });
    return wrapped as typeof surface;
  };

  return rasters;
}

type Renderer = {
  renderSceneToCanvas: (c: Canvas, g: SceneGraph, p: string) => void;
  supersampledOutput: { outputFromWorld: number[] } | null;
};

/**
 * Wraps the export renderer's `renderSceneToCanvas` once: it records the same calls into a
 * `PictureRecorder` whose canvas starts with the export canvas's matrix, then draws for real and
 * reads the 2× surface back.
 */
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

/** The `loadSnapshot` script that rebuilds `graph` in `sg_script`, with the rest of the scene. */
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
  const emojiRasters = instrumentEmojiRasters(ck);
  const { renderer } = await headlessRenderer(ck);
  const grabs = instrument(ck, renderer);
  const manifest: string[] = [];
  const wanted = (name: string) =>
    ONLY.length === 0 || ONLY.some((p) => name.startsWith(p));

  const capture = async (
    name: string,
    klass: FixtureClass,
    graph: SceneGraph,
    pageId: string,
  ) => {
    const before = grabs.length;
    const nodeIds = graph.getNode(pageId)?.childIds ?? [];
    const png = await headlessRenderNodes(
      graph,
      pageId,
      nodeIds,
      { scale: 1 },
      ck,
    );
    if (!png || grabs.length !== before + 1)
      throw new Error(`${name}: expected one render pass`);
    const grab = grabs[before];
    if (!grab) throw new Error(`${name}: no grab`);
    await writeFile(join(OUT, `${name}.skp`), grab.picture);
    await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct);
    await writeFile(join(OUT, `${name}.export.png`), png);
    await writeFile(
      join(OUT, `${name}.scene.json`),
      sceneJSON(graph, pageId, grab),
    );
    manifest.push(`${name}\t${klass}\t${grab.width}\t${grab.height}\n`);
    console.error(`${name} ${klass} ${grab.width}x${grab.height}`);
  };

  for (const fixture of [...RENDERER_FIXTURES, ...JSX_FIXTURES]) {
    if (!wanted(fixture.name)) continue;
    const graph = await jsxGraph(fixture.name, fixture.jsx);
    const page = graph.getPages()[0];
    if (!page) throw new Error("no page");
    await capture(fixture.name, fixture.class, graph, page.id);
  }
  for (const doc of DOCUMENT_FIXTURES) {
    if (!wanted(doc.name)) continue;
    const graph = await loadDocument(
      join(REPO, "rust/parity/fixtures", doc.file),
    );
    const page = doc.page
      ? graph.getPages().find((candidate) => candidate.name === doc.page)
      : graph.getPages()[0];
    if (!page) throw new Error(`${doc.name}: page not found`);
    populateDocumentPage(graph, page.id);
    await measureDocumentText(graph);
    await capture(doc.name, "documents", graph, page.id);
  }
  await writeFile(join(OUT, "manifest.tsv"), manifest.join(""));
  if (emojiRasters.size > 0) {
    const dir = join(OUT, "emoji");
    await mkdir(dir, { recursive: true });
    const rows: string[] = [];
    for (const raster of [...emojiRasters.values()].sort((a, b) =>
      a.key.localeCompare(b.key)
    )) {
      await writeFile(join(dir, `${raster.key}.skp`), raster.skp);
      await writeFile(join(dir, `${raster.key}.rgba`), raster.pixels);
      rows.push(`${raster.key}\t${raster.text}\t160\t160\n`);
    }
    await writeFile(join(dir, "manifest.tsv"), rows.join(""));
    console.error(`captured ${emojiRasters.size} emoji rasters into ${dir}`);
  }
  console.error(`captured ${manifest.length} fixtures into ${OUT}`);
}

await main();
