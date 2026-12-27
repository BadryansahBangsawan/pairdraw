---
title: Scene Graph
description: Technical reference for Pairdraw's flat scene graph, node lookup, tree relationships, mutations, events, and traversal APIs.
---

# Scene Graph

## In-Memory Representation

Nodes live in a flat `Map<string, SceneNode>` keyed by ID. A node names its parent in `parentId` and its children, back to front, in `childIds`. This gives constant-time lookup by ID and direct traversal both ways.

The most used methods of `SceneGraph`, from `@pairdraw/scene-graph`:

```typescript
class SceneGraph {
  nodes: Map<string, SceneNode>
  images: Map<string, Uint8Array>
  variables: Map<string, Variable>
  rootId: string

  getNode(id: string): SceneNode | undefined
  getChildren(id: string): SceneNode[]
  getPages(includeInternal?: boolean): SceneNode[]
  getAbsolutePosition(id: string): Vector
  getAbsoluteBounds(id: string): Rect

  addPage(name: string): SceneNode
  createNode(type: NodeType, parentId: string, overrides?: Partial<SceneNode>): SceneNode
  updateNode(id: string, changes: Partial<SceneNode>): void
  reparentNode(nodeId: string, newParentId: string): void
  insertChildAt(childId: string, parentId: string, index: number): void
  deleteNode(id: string): void

  createInstance(componentId: string, parentId: string): SceneNode | null
  getMainComponent(instanceId: string): SceneNode | undefined

  hitTest(px: number, py: number, scopeId?: string): SceneNode | null
  flattenTree(parentId?: string): Array<{ node: SceneNode; depth: number }>
}
```

## Pages

Documents support multiple pages (`CANVAS` nodes as direct children of the `DOCUMENT` root). Each page has its own child tree and independent viewport state (panX, panY, zoom, pageColor). The editor tracks `currentPageId` and renders only the active page's children.

## Sections

A `SECTION` holds layers and other sections. It sits on a page or in another section, never inside a frame or a group. Drawing, moving, or resizing a section over layers moves the unlocked ones it fully covers into it, and they keep their place on the canvas. Sections display a title pill whose text color follows the pill's brightness.

## Hover State

The editor state tracks `hoveredNodeId` — the node currently under the cursor. The renderer draws a shape-aware hover outline (following actual geometry for ellipses, rounded rects, vectors) for visual feedback before selection.

## Undo/Redo

`UndoManager` keeps steps, each with a label and two functions: `forward` makes the change again and `inverse` takes it back.

| Operation | Forward | Inverse |
|-----------|---------|---------|
| Create node | create it with the same ID | delete it |
| Delete node | delete it | create it again with its properties and children |
| Change a property | write the new value | write the old value |
| Move node | reparent to the new parent | reparent to the old one, at its old place |

The history keeps the last 200 steps.

**Batching**: `runBatch`, or `beginBatch` with `commitBatch`, records several changes as one step. Changes that arrive one after another, such as those of a slider, share a `coalesceKey` and become one step. A drag previews on the graph and records its step when it ends.

## Layout Engine (Yoga)

Figma's auto-layout properties map to Yoga flexbox:

| Node property | Yoga |
|---|---|
| `layoutMode: HORIZONTAL` | `flexDirection: row` |
| `layoutMode: VERTICAL` | `flexDirection: column` |
| `layoutMode: GRID` | grid layout |
| `itemSpacing`, `counterAxisSpacing` | `gap` along and across the main axis |
| `paddingTop`, `paddingRight`, `paddingBottom`, `paddingLeft` | `padding` |
| `primaryAxisAlign: MIN/CENTER/MAX/SPACE_BETWEEN` | `justifyContent` |
| `primaryAxisAlign: SPACE_AROUND` (Pairdraw only, plugin data in `.fig`) | `justifyContent: space-around` |
| `counterAxisAlign` | `alignItems` |
| `primaryAxisSizing`, `counterAxisSizing`: `FIXED/HUG` | a set size, or the size of the content |
| `layoutGrow` on a child | `flexGrow` |
| `layoutAlignSelf` on a child | `alignSelf` |
| `layoutPositioning: ABSOLUTE` on a child | `position: absolute` |

A `.fig` file stores these under Figma's own names, such as `stackMode` and `stackSpacing`.

## Hit Testing

Given a point in canvas coordinates, `hitTest` returns the node a click there reaches:

1. Visit visible nodes from the front to the back
2. Transform the test point into each node's local coordinate system, rotation included
3. Check the node's own shape, and its masks and clipping
4. Return the first match

A container without a visible paint lets the click through to what is behind it, except a top-level auto layout frame, whose gaps and padding belong to it. `hitTestDeep` looks inside groups and frames, and `hitTestDropTarget` finds the container a dragged layer would go into.

## Extended Fill Types

A fill's `type` is one of `SOLID`, `GRADIENT_LINEAR`, `GRADIENT_RADIAL`, `GRADIENT_ANGULAR`, `GRADIENT_DIAMOND`, `MESH`, `IMAGE`, `VIDEO`, `PATTERN`, `NOISE`, and `CUSTOM`. Gradient fills carry `gradientStops` (color + position pairs) and a `gradientTransform` (2×3 matrix); a `MESH` fill carries a grid of colored points. Image fills name their image by `imageHash`, a key of the graph's `images`, with an `imageScaleMode` (`FILL`, `FIT`, `CROP`, `TILE`).

## Extended Stroke Properties

A stroke is a fill with the geometry that decides where it is drawn: `weight`, `align` (`INSIDE`, `CENTER`, `OUTSIDE`), `cap` (`NONE`, `ROUND`, `SQUARE`, `ARROW_LINES`, `ARROW_EQUILATERAL`, `TRIANGLE_FILLED`, `DIAMOND_FILLED`, `CIRCLE_FILLED`), `join` (`MITER`, `BEVEL`, `ROUND`), and `dashPattern` (array of dash and gap lengths).

## Coordinate System

Nodes store position and size relative to their parent. To get absolute (canvas) coordinates, walk up the parent chain applying transforms. The renderer uses this to draw nested frames with correct positioning.

Rotation is stored in degrees and applied as part of the 2×3 transform matrix. Snap guides and hit testing account for rotation when computing visual bounds.
