# App replay

Build: `sh rust/parity/cli-canon.sh sh rust/parity/cli-rust.sh`

Passed: 655/704

Fallback rate: 0.0% (0/704 cases answered by the original)

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 47 | `49c088c6` | `stdout` | lines missing |
| 43 | `ff46f175` | `status` | 0→70 |
| 39 | `dae662bd` | `stderr` | lines added |
| 8 | `a5209fc3` | `stderr` | text |
| 2 | `71dd031a` | `status` | 2→70 |
| 2 | `160c08c3` | `file pairdraw-report/report.json` | not written |
| 2 | `c7e37d6d` | `file pairdraw-report/report.md` | not written |
| 2 | `4892d381` | `stdout` | text |
| 2 | `0a4811cc` | `status` | 1→70 |
| 1 | `dde4f77d` | `file out/simple.fig` | not written |
| 1 | `7bd91b71` | `file out/node.fig` | text |
| 1 | `731c8513` | `file out/slots-node.fig` | text |
| 1 | `056961fc` | `file out/page.fig` | not written |
| 1 | `d6b74b47` | `file out/ds-page.fig` | not written |
| 1 | `20147550` | `file out/pensimple-html.html` | not written |
| 1 | `662319c8` | `file out/pensimple-jsx.jsx` | not written |
| 1 | `3a88ba2b` | `file out/examples.svg` | not written |
| 1 | `1cd85aac` | `file out/circle-svg.svg` | not written |
| 1 | `1d50f6c3` | `file out/ds-svg.svg` | not written |
| 1 | `658376fd` | `file out/pensimple-svg.svg` | not written |
| 1 | `558946c4` | `file out/slots-svg.svg` | not written |
| 1 | `128808bd` | `file out/pensimple-tailwind-jsx.jsx` | not written |
| 1 | `cd69f674` | `file out/changelog.fig` | not written |
| 1 | `9b33b7fc` | `file out/prose.fig` | not written |
| 1 | `c7d8f446` | `file out/login.fig` | not written |

## Failing cases

### analyze-clusters-penbutton

Arguments: `analyze clusters rust/parity/fixtures/pencil_button.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 40 expected, 0 got

stdout:

```diff
- {
-   "clusters": [],
-   "totalNodes": 5
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-clusters-penimports

Arguments: `analyze clusters rust/parity/fixtures/pen-imports.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 40 expected, 0 got

stdout:

```diff
- {
-   "clusters": [],
-   "totalNodes": 8
- }
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ rust/parity/fix…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ rust/parity/fixtures/pen-imports.pen: could not open the libraries it imports (./library/ui.lib.pen); their components read as placeholders.
- ⚠ rust/parity/fixtures/pen-imports.pen: uses node types it does not know (script, browser); they read as placeholder frames.
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-clusters-penlayout

Arguments: `analyze clusters rust/parity/fixtures/pen-layout-defaults.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 40 expected, 0 got

stdout:

```diff
- {
-   "clusters": [],
-   "totalNodes": 5
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-clusters-pensimple

Arguments: `analyze clusters rust/parity/fixtures/pencil_simple.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 4411 expected, 0 got

stdout:

```diff
- {
-   "clusters": [
-     {
-       "signature": "FRAME:240x40|TEXT:1",
-       "nodes": [
-         {
-           "id": "ezfCh",
-           "name": "nameHeader",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "xZ35W",
-           "name": "dateHeader",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "KcWns",
-           "name": "cell1_2",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "eQLRn",
-           "name": "cell1_4",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "Aq6nR",
-           "name": "cell2_2",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "8hHaO",
-           "name": "cell2_4",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "ISiZP",
-           "name": "cell3_2",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "i5v93",
-           "name": "cell3_4",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "KBNRC",
-           "name": "cell4_2",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "xboou",
-           "name": "cell4_4",
-           "type": "FRAME",
-           "width": 240,
-           "height": 44,
-           "childCount": 1
-         }
-       ]
-     },
-     {
-       "signature": "FRAME:800x40|TEXT:1",
-       "nodes": [
-         {
-           "id": "0ldrD",
-           "name": "descHeader",
-           "type": "FRAME",
-           "width": 800,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "gfjMN",
-           "name": "cell1_3",
-           "type": "FRAME",
-           "width": 800,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "op4VX",
-           "name": "cell2_3",
-           "type": "FRAME",
-           "width": 800,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "byVdB",
-           "name": "cell3_3",
-           "type": "FRAME",
-           "width": 800,
-           "height": 44,
-           "childCount": 1
-         },
-         {
-           "id": "aXh0R",
-           "name": "cell4_3",
-           "type": "FRAME",
-           "width": 800,
-           "height": 44,
-           "childCount": 1
-         }
-       ]
-     },
-     {
-       "signature": "FRAME:1440x60|FRAME:4",
-       "nodes": [
-         {
-           "id": "xQYgw",
-           "name": "row1",
-           "type": "FRAME",
-           "width": 1440,
-           "height": 60,
-           "childCount": 4
-         },
-         {
-           "id": "fBU8e",
-           "name": "row2",
-           "type": "FRAME",
-           "width": 1440,
-           "height": 60,
-           "childCount": 4
-         },
-         {
-           "id": "lCEOB",
-           "name": "row3",
-           "type": "FRAME",
-           "width": 1440,
-           "height": 60,
-           "childCount": 4
-         },
-         {
-           "id": "vs7w0",
-           "name": "row4",
-           "type": "FRAME",
-           "width": 1440,
-           "height": 60,
-           "childCount": 4
-         }
-       ]
-     },
-     {
-       "signature": "FRAME:160x60|FRAME:1",
-       "nodes": [
-         {
-           "id": "xyh1A",
-           "name": "cell1_1",
-           "type": "FRAME",
-           "width": 160,
-           "height": 60,
-           "childCount": 1
-         },
-         {
-           "id": "IXh0q",
-           "name": "cell2_1",
-           "type": "FRAME",
-           "width": 160,
-           "height": 60,
-           "childCount": 1
-         },
-         {
-           "id": "0V1hD",
-           "name": "cell3_1",
-           "type": "FRAME",
-           "width": 160,
-           "height": 60,
-           "childCount": 1
-         },
-         {
-           "id": "DuO65",
-           "name": "cell4_1",
-           "type": "FRAME",
-           "width": 160,
-           "height": 60,
-           "childCount": 1
-         }
-       ]
-     }
-   ],
-   "totalNodes": 60
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-clusters-penvars

Arguments: `analyze clusters rust/parity/fixtures/pen-variables.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 683 expected, 0 got

stdout:

```diff
- {
-   "clusters": [
-     {
-       "signature": "FRAME:220x160|TEXT:1",
-       "nodes": [
-         {
-           "id": "literal",
-           "name": "Literal values",
-           "type": "FRAME",
-           "width": 220,
-           "height": 160,
-           "childCount": 1
-         },
-         {
-           "id": "plain",
-           "name": "$name references",
-           "type": "FRAME",
-           "width": 220,
-           "height": 160,
-           "childCount": 1
-         },
-         {
-           "id": "dashed",
-           "name": "$--name references",
-           "type": "FRAME",
-           "width": 220,
-           "height": 160,
-           "childCount": 1
-         }
-       ]
-     }
-   ],
-   "totalNodes": 7
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-overlaps-penbutton

Arguments: `analyze overlaps rust/parity/fixtures/pencil_button.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 310 expected, 0 got

stdout:

```diff
- {
-   "overlaps": [],
-   "summary": {
-     "totalNodes": 4,
-     "analyzedNodes": 4,
-     "overlapCount": 0,
-     "byCategory": {
-       "sibling-overlap": 0,
-       "parent-overflow": 0,
-       "overlay": 0
-     },
-     "bySeverity": {
-       "critical": 0,
-       "major": 0,
-       "minor": 0,
-       "info": 0
-     }
-   }
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-overlaps-penimports

Arguments: `analyze overlaps rust/parity/fixtures/pen-imports.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 310 expected, 0 got

stdout:

```diff
- {
-   "overlaps": [],
-   "summary": {
-     "totalNodes": 7,
-     "analyzedNodes": 7,
-     "overlapCount": 0,
-     "byCategory": {
-       "sibling-overlap": 0,
-       "parent-overflow": 0,
-       "overlay": 0
-     },
-     "bySeverity": {
-       "critical": 0,
-       "major": 0,
-       "minor": 0,
-       "info": 0
-     }
-   }
- }
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ rust/parity/fix…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ rust/parity/fixtures/pen-imports.pen: could not open the libraries it imports (./library/ui.lib.pen); their components read as placeholders.
- ⚠ rust/parity/fixtures/pen-imports.pen: uses node types it does not know (script, browser); they read as placeholder frames.
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-overlaps-penlayout

Arguments: `analyze overlaps rust/parity/fixtures/pen-layout-defaults.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 310 expected, 0 got

stdout:

```diff
- {
-   "overlaps": [],
-   "summary": {
-     "totalNodes": 4,
-     "analyzedNodes": 4,
-     "overlapCount": 0,
-     "byCategory": {
-       "sibling-overlap": 0,
-       "parent-overflow": 0,
-       "overlay": 0
-     },
-     "bySeverity": {
-       "critical": 0,
-       "major": 0,
-       "minor": 0,
-       "info": 0
-     }
-   }
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-overlaps-pensimple

Arguments: `analyze overlaps rust/parity/fixtures/pencil_simple.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 312 expected, 0 got

stdout:

```diff
- {
-   "overlaps": [],
-   "summary": {
-     "totalNodes": 59,
-     "analyzedNodes": 51,
-     "overlapCount": 0,
-     "byCategory": {
-       "sibling-overlap": 0,
-       "parent-overflow": 0,
-       "overlay": 0
-     },
-     "bySeverity": {
-       "critical": 0,
-       "major": 0,
-       "minor": 0,
-       "info": 0
-     }
-   }
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### analyze-overlaps-penvars

Arguments: `analyze overlaps rust/parity/fixtures/pen-variables.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 310 expected, 0 got

stdout:

```diff
- {
-   "overlaps": [],
-   "summary": {
-     "totalNodes": 6,
-     "analyzedNodes": 6,
-     "overlapCount": 0,
-     "byCategory": {
-       "sibling-overlap": 0,
-       "parent-overflow": 0,
-       "overlay": 0
-     },
-     "bySeverity": {
-       "critical": 0,
-       "major": 0,
-       "minor": 0,
-       "info": 0
-     }
-   }
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### example-075-check

Arguments: `check designs/home.pen designs/settings.fig --out pairdraw-report`

at status (2→70)

status:

```diff
expected exit code 2, got exit code 70
```

at stdout (lines missing), line 1, length 93 expected, 0 got

stdout:

```diff
- ✗ 0 of 2 files checked: 0 errors, 0 warnings, 0 new design-memory findings, 0 drifted tokens
```

at stderr, line 1, column 1, char 0: expected "⟨R⟩eport written to…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- Report written to pairdraw-report
+ ✗ Not ported to Rust yet: check run
```

at file pairdraw-report/report.json (not written)

file pairdraw-report/report.json:

```diff
not written
```

at file pairdraw-report/report.md (not written)

file pairdraw-report/report.md:

```diff
not written
```

### example-076-check

Arguments: `check designs/home.pen --base .pairdraw-base --fail-on error`

at status (2→70)

status:

```diff
expected exit code 2, got exit code 70
```

at stdout (lines missing), line 1, length 93 expected, 0 got

stdout:

```diff
- ✗ 0 of 1 files checked: 0 errors, 0 warnings, 0 new design-memory findings, 0 drifted tokens
```

at stderr, line 1, column 1, char 0: expected "⟨R⟩eport written to…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- Report written to pairdraw-report
+ ✗ Not ported to Rust yet: check run
```

at file pairdraw-report/report.json (not written)

file pairdraw-report/report.json:

```diff
not written
```

at file pairdraw-report/report.md (not written)

file pairdraw-report/report.md:

```diff
not written
```

### export-fig-from-pen

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f fig -o out/simple.fig`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 67 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/simple.fig (58.7 KB)
- ✓ Target: whole document
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/simple.fig (not written)

file out/simple.fig:

```diff
not written
```

### export-fig-node-295

Arguments: `export rust/parity/fixtures/slots.fig --node 13:5 -f fig -o out/node.fig`

at stdout, line 1, column 33, char 32: expected "…/out/node.fig (3⟨2⟩.3 KB)", got "…/out/node.fig (3⟨0⟩.7 KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/node.fig (32.3 KB)
+ ✓ Exported [CWD]/out/node.fig (30.7 KB)
  ✓ Target: node 13:5
```

at file out/node.fig, line 13, column 14, char 243: expected "    \"width\": ⟨5⟩12,", got "    \"width\": ⟨1⟩,"

file out/node.fig:

```diff
  ⋮
      "a": 1
     },
     "thumbnail_size": {
-     "width": 512,
-     "height": 102
+     "width": 1,
+     "height": 1
     },
     "render_coordinates": {
      "x": 0,
      "y": 0,
-     "width": 200,
-     "height": 40
+     "width": 0,
+     "height": 0
     }
    },
    "file_name": "node",
  ⋮
   "fonts": [],
   "fontsJSON": "[]",
   "thumbnail": {
-   "width": 512,
-   "height": 102
+   "width": 1,
+   "height": 1
   }
  }
```

### export-fig-node

Arguments: `export rust/parity/fixtures/slots.fig --node 13:5 -f fig -o out/slots-node.fig`

at stdout, line 1, column 39, char 38: expected "…lots-node.fig (3⟨2⟩.3 KB)", got "…lots-node.fig (3⟨0⟩.7 KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/slots-node.fig (32.3 KB)
+ ✓ Exported [CWD]/out/slots-node.fig (30.7 KB)
  ✓ Target: node 13:5
```

at file out/slots-node.fig, line 13, column 14, char 243: expected "    \"width\": ⟨5⟩12,", got "    \"width\": ⟨1⟩,"

file out/slots-node.fig:

```diff
  ⋮
      "a": 1
     },
     "thumbnail_size": {
-     "width": 512,
-     "height": 102
+     "width": 1,
+     "height": 1
     },
     "render_coordinates": {
      "x": 0,
      "y": 0,
-     "width": 200,
-     "height": 40
+     "width": 0,
+     "height": 0
     }
    },
    "file_name": "slots-node",
  ⋮
   "fonts": [],
   "fontsJSON": "[]",
   "thumbnail": {
-   "width": 512,
-   "height": 102
+   "width": 1,
+   "height": 1
   }
  }
```

### export-fig-page-294

Arguments: `export rust/parity/fixtures/design-system.fig --page Examples -f fig -o out/page.fig`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 66 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/page.fig (67.3 KB)
- ✓ Target: page "Examples"
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/page.fig (not written)

file out/page.fig:

```diff
not written
```

### export-fig-page

Arguments: `export rust/parity/fixtures/design-system.fig --page Examples -f fig -o out/ds-page.fig`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 69 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/ds-page.fig (67.3 KB)
- ✓ Target: page "Examples"
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/ds-page.fig (not written)

file out/ds-page.fig:

```diff
not written
```

### export-html-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f html -o out/pensimple-html.html`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 71 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-html.html (8.9 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

at file out/pensimple-html.html (not written)

file out/pensimple-html.html:

```diff
not written
```

### export-jsx-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f jsx -o out/pensimple-jsx.jsx`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 70 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-jsx.jsx (11.0 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

at file out/pensimple-jsx.jsx (not written)

file out/pensimple-jsx.jsx:

```diff
not written
```

### export-page

Arguments: `export rust/parity/fixtures/design-system.fig --page Examples -f svg -o out/examples.svg`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 69 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/examples.svg (8.3 KB)
- ✓ Target: page "Examples"
```

at stderr (lines added), line 1, length 0 expected, 82 got

stderr:

```diff
+ ✗ Not ported to Rust yet: export svg: text layout needs CanvasKit (render parity)
```

at file out/examples.svg (not written)

file out/examples.svg:

```diff
not written
```

### export-svg-circle

Arguments: `export rust/parity/fixtures/circle-text.fig -f svg -o out/circle-svg.svg`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 67 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/circle-svg.svg (56.9 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 82 got

stderr:

```diff
+ ✗ Not ported to Rust yet: export svg: text layout needs CanvasKit (render parity)
```

at file out/circle-svg.svg (not written)

file out/circle-svg.svg:

```diff
not written
```

### export-svg-ds

Arguments: `export rust/parity/fixtures/design-system.fig -f svg -o out/ds-svg.svg`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 62 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/ds-svg.svg (2.6 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 82 got

stderr:

```diff
+ ✗ Not ported to Rust yet: export svg: text layout needs CanvasKit (render parity)
```

at file out/ds-svg.svg (not written)

file out/ds-svg.svg:

```diff
not written
```

### export-svg-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f svg -o out/pensimple-svg.svg`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 69 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-svg.svg (7.2 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

at file out/pensimple-svg.svg (not written)

file out/pensimple-svg.svg:

```diff
not written
```

### export-svg-slots

Arguments: `export rust/parity/fixtures/slots.fig -f svg -o out/slots-svg.svg`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 65 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/slots-svg.svg (0.9 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 82 got

stderr:

```diff
+ ✗ Not ported to Rust yet: export svg: text layout needs CanvasKit (render parity)
```

at file out/slots-svg.svg (not written)

file out/slots-svg.svg:

```diff
not written
```

### export-tailwind-jsx-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f tailwind-jsx -o out/pensimple-tailwind-jsx.jsx`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 78 expected, 0 got

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-tailwind-jsx.jsx (6.6 KB)
- ✓ Target: first page
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

at file out/pensimple-tailwind-jsx.jsx (not written)

file out/pensimple-tailwind-jsx.jsx:

```diff
not written
```

### find-limit

Arguments: `find rust/parity/fixtures/pencil_simple.pen --limit 2 --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 224 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "tMcTy",
-     "name": "Step 2 Frame",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 284
-   },
-   {
-     "id": "8vM6Y",
-     "name": "table",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 284
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### find-penbutton

Arguments: `find rust/parity/fixtures/pencil_button.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 438 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "T3Um0",
-     "name": "Button/Large/Default",
-     "type": "COMPONENT",
-     "width": 78,
-     "height": 48
-   },
-   {
-     "id": "fd4qq",
-     "name": "plus",
-     "type": "FRAME",
-     "width": 24,
-     "height": 24
-   },
-   {
-     "id": "NWqkO",
-     "name": "Vector",
-     "type": "VECTOR",
-     "width": 12,
-     "height": 12
-   },
-   {
-     "id": "8RtfK",
-     "name": "Button",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### find-penimports

Arguments: `find rust/parity/fixtures/pen-imports.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 783 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "screen",
-     "name": "Screen",
-     "type": "FRAME",
-     "width": 800,
-     "height": 300
-   },
-   {
-     "id": "cta",
-     "name": "frame",
-     "type": "FRAME",
-     "width": 66,
-     "height": 31
-   },
-   {
-     "id": "cta#label",
-     "name": "ui:button",
-     "type": "TEXT",
-     "width": 50,
-     "height": 15
-   },
-   {
-     "id": "chart",
-     "name": "script",
-     "type": "FRAME",
-     "width": 240,
-     "height": 160
-   },
-   {
-     "id": "chart#label",
-     "name": "./scripts/chart.js",
-     "type": "TEXT",
-     "width": 93,
-     "height": 15
-   },
-   {
-     "id": "site",
-     "name": "browser",
-     "type": "FRAME",
-     "width": 240,
-     "height": 240
-   },
-   {
-     "id": "site#label",
-     "name": "https://example.com",
-     "type": "TEXT",
-     "width": 117,
-     "height": 15
-   }
- ]
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ rust/parity/fix…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ rust/parity/fixtures/pen-imports.pen: could not open the libraries it imports (./library/ui.lib.pen); their components read as placeholders.
- ⚠ rust/parity/fixtures/pen-imports.pen: uses node types it does not know (script, browser); they read as placeholder frames.
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### find-penlayout

Arguments: `find rust/parity/fixtures/pen-layout-defaults.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 475 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "screen",
-     "name": "Screen",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 564
-   },
-   {
-     "id": "section",
-     "name": "Omitted horizontal layout",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 564
-   },
-   {
-     "id": "fixed-child",
-     "name": "Fixed child",
-     "type": "FRAME",
-     "width": 620,
-     "height": 420
-   },
-   {
-     "id": "fill-child",
-     "name": "Fill child",
-     "type": "FRAME",
-     "width": 604,
-     "height": 420
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### find-pensimple

Arguments: `find rust/parity/fixtures/pencil_simple.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 6280 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "tMcTy",
-     "name": "Step 2 Frame",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 284
-   },
-   {
-     "id": "8vM6Y",
-     "name": "table",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 284
-   },
-   {
-     "id": "yenJQ",
-     "name": "headerRow",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 44
-   },
-   {
-     "id": "sqVKX",
-     "name": "statusHeader",
-     "type": "FRAME",
-     "width": 160,
-     "height": 44
-   },
-   {
-     "id": "lmf6z",
-     "name": "Label",
-     "type": "TEXT",
-     "width": 136,
-     "height": 20
-   },
-   {
-     "id": "ezfCh",
-     "name": "nameHeader",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "MyCud",
-     "name": "Label",
-     "type": "TEXT",
-     "width": 216,
-     "height": 20
-   },
-   {
-     "id": "0ldrD",
-     "name": "descHeader",
-     "type": "FRAME",
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "TcZUY",
-     "name": "Label",
-     "type": "TEXT",
-     "width": 776,
-     "height": 20
-   },
-   {
-     "id": "xZ35W",
-     "name": "dateHeader",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "fn6Yp",
-     "name": "Label",
-     "type": "TEXT",
-     "width": 216,
-     "height": 20
-   },
-   {
-     "id": "xQYgw",
-     "name": "row1",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "xyh1A",
-     "name": "cell1_1",
-     "type": "FRAME",
-     "width": 160,
-     "height": 60
-   },
-   {
-     "id": "7sf3L",
-     "name": "label1",
-     "type": "FRAME",
-     "width": 16,
-     "height": 36
-   },
-   {
-     "id": "hQfg7",
-     "name": "icon-Star-2",
-     "type": "FRAME",
-     "width": 16,
-     "height": 16
-   },
-   {
-     "id": "bfsaA",
-     "name": "Vector 2134",
-     "type": "VECTOR",
-     "width": 12,
-     "height": 12
-   },
-   {
-     "id": "vyafU",
-     "name": "Text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "KcWns",
-     "name": "cell1_2",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "dmRQr",
-     "name": "text1_2",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "gfjMN",
-     "name": "cell1_3",
-     "type": "FRAME",
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "C5Srv",
-     "name": "text1_3",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "eQLRn",
-     "name": "cell1_4",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "8V0iw",
-     "name": "text1_4",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "fBU8e",
-     "name": "row2",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "IXh0q",
-     "name": "cell2_1",
-     "type": "FRAME",
-     "width": 160,
-     "height": 60
-   },
-   {
-     "id": "bBwqn",
-     "name": "label2",
-     "type": "FRAME",
-     "width": 16,
-     "height": 36
-   },
-   {
-     "id": "kuVAj",
-     "name": "icon-Star-2",
-     "type": "FRAME",
-     "width": 16,
-     "height": 16
-   },
-   {
-     "id": "xpHWn",
-     "name": "Vector 2134",
-     "type": "VECTOR",
-     "width": 12,
-     "height": 12
-   },
-   {
-     "id": "f8lmB",
-     "name": "Text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "Aq6nR",
-     "name": "cell2_2",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "QcQDZ",
-     "name": "text2_2",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "op4VX",
-     "name": "cell2_3",
-     "type": "FRAME",
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "GAr4U",
-     "name": "text2_3",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "8hHaO",
-     "name": "cell2_4",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "2yr9Q",
-     "name": "text2_4",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "lCEOB",
-     "name": "row3",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "0V1hD",
-     "name": "cell3_1",
-     "type": "FRAME",
-     "width": 160,
-     "height": 60
-   },
-   {
-     "id": "m4d8M",
-     "name": "label3",
-     "type": "FRAME",
-     "width": 16,
-     "height": 36
-   },
-   {
-     "id": "xtD4B",
-     "name": "icon-Star-2",
-     "type": "FRAME",
-     "width": 16,
-     "height": 16
-   },
-   {
-     "id": "RUy24",
-     "name": "Vector 2134",
-     "type": "VECTOR",
-     "width": 12,
-     "height": 12
-   },
-   {
-     "id": "4CH4H",
-     "name": "Text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "ISiZP",
-     "name": "cell3_2",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "89Sn8",
-     "name": "text3_2",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "byVdB",
-     "name": "cell3_3",
-     "type": "FRAME",
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "OlqlE",
-     "name": "text3_3",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "i5v93",
-     "name": "cell3_4",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "XvQPg",
-     "name": "text3_4",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "vs7w0",
-     "name": "row4",
-     "type": "FRAME",
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "DuO65",
-     "name": "cell4_1",
-     "type": "FRAME",
-     "width": 160,
-     "height": 60
-   },
-   {
-     "id": "zPJ49",
-     "name": "label4",
-     "type": "FRAME",
-     "width": 16,
-     "height": 36
-   },
-   {
-     "id": "HGqBt",
-     "name": "icon-Star-2",
-     "type": "FRAME",
-     "width": 16,
-     "height": 16
-   },
-   {
-     "id": "Y9iKG",
-     "name": "Vector 2134",
-     "type": "VECTOR",
-     "width": 12,
-     "height": 12
-   },
-   {
-     "id": "VpMV3",
-     "name": "Text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "KBNRC",
-     "name": "cell4_2",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "UP7Sw",
-     "name": "text4_2",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "aXh0R",
-     "name": "cell4_3",
-     "type": "FRAME",
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "iU8Zz",
-     "name": "text4_3",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "xboou",
-     "name": "cell4_4",
-     "type": "FRAME",
-     "width": 240,
-     "height": 44
-   },
-   {
-     "id": "WWEhL",
-     "name": "text4_4",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### find-penvars

Arguments: `find rust/parity/fixtures/pen-variables.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 678 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "literal",
-     "name": "Literal values",
-     "type": "FRAME",
-     "width": 220,
-     "height": 160
-   },
-   {
-     "id": "literal-text",
-     "name": "text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "plain",
-     "name": "$name references",
-     "type": "FRAME",
-     "width": 220,
-     "height": 160
-   },
-   {
-     "id": "plain-text",
-     "name": "text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   },
-   {
-     "id": "dashed",
-     "name": "$--name references",
-     "type": "FRAME",
-     "width": 220,
-     "height": 160
-   },
-   {
-     "id": "dashed-text",
-     "name": "text",
-     "type": "TEXT",
-     "width": 0,
-     "height": 20
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### import-html

Arguments: `import rust/parity/fixtures/plain-changelog.html -o out/changelog.fig --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 152 expected, 0 got

stdout:

```diff
- {
-   "input": "rust/parity/fixtures/plain-changelog.html",
-   "output": "[CWD]/out/changelog.fig",
-   "format": "fig",
-   "pages": 1,
-   "rootElements": 1
- }
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/changelog.fig (not written)

file out/changelog.fig:

```diff
not written
```

### import-prose

Arguments: `import rust/parity/fixtures/negative-prose.txt -o out/prose.fig`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 226 expected, 0 got

stdout:

```diff
- ✓ Converted rust/parity/fixtures/negative-prose.txt → [CWD]/out/prose.fig
- [0] HTML/CSS import
-     input: rust/parity/fixtures/negative-prose.txt
-     output: [CWD]/out/prose.fig
-     format: fig
-     pages: 1
-     rootElements: 1
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/prose.fig (not written)

file out/prose.fig:

```diff
not written
```

### import-tsx

Arguments: `import rust/parity/fixtures/login-page.tsx -o out/login.fig --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 383 expected, 0 got

stdout:

```diff
- {
-   "input": "rust/parity/fixtures/login-page.tsx",
-   "output": "[CWD]/out/login.fig",
-   "format": "fig",
-   "pages": 1,
-   "rootElements": 1,
-   "report": {
-     "placeholders": 0,
-     "componentsAsFrames": 2,
-     "droppedProps": 1,
-     "approximations": 0,
-     "imagesAsPlaceholders": 0,
-     "layers": 7,
-     "variantsStripped": 1,
-     "tokensBound": 0,
-     "tokensAmbiguous": 0
-   }
- }
```

at stderr (lines added), line 1, length 0 expected, 107 got

stderr:

```diff
+ ✗ Not ported to Rust yet: fig write: Unported: text the writer shapes with CanvasKit (slice E9 .fig write)
```

at file out/login.fig (not written)

file out/login.fig:

```diff
not written
```

### lint-penbutton

Arguments: `lint rust/parity/fixtures/pencil_button.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 2212 expected, 0 got

stdout:

```diff
- {
-   "messages": [
-     {
-       "ruleId": "consistent-spacing",
-       "severity": "info",
-       "message": "gap 6px is not in spacing scale",
-       "nodeId": "T3Um0",
-       "nodeName": "Button/Large/Default",
-       "nodePath": [
-         "Button/Large/Default",
-         "Button/Large/Default"
-       ],
-       "suggest": "Use a spacing token or a multiple of 4px",
-       "data": {
-         "property": "itemSpacing",
-         "value": 6,
-         "base": 4
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "itemSpacing": 8
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "consistent-radius",
-       "severity": "info",
-       "message": "Corner radius 999px is not in scale",
-       "nodeId": "T3Um0",
-       "nodeName": "Button/Large/Default",
-       "nodePath": [
-         "Button/Large/Default",
-         "Button/Large/Default"
-       ],
-       "suggest": "Use a radius token or a scale value",
-       "data": {
-         "radius": 999
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "cornerRadius": 9999
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: 462.7680165404179, y: 258.2749319076538",
-       "nodeId": "T3Um0",
-       "nodeName": "Button/Large/Default",
-       "nodePath": [
-         "Button/Large/Default",
-         "Button/Large/Default"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": 462.7680165404179,
-         "y": 258.2749319076538
-       },
-       "fix": {
-         "kind": "set",
-         "changes": {
-           "x": 463,
-           "y": 258
-         }
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Vector\" is not descriptive",
-       "nodeId": "NWqkO",
-       "nodeName": "Vector",
-       "nodePath": [
-         "Button/Large/Default",
-         "Button/Large/Default",
-         "plus",
-         "Vector"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Vector"
-       }
-     }
-   ],
-   "errorCount": 0,
-   "warningCount": 0,
-   "infoCount": 4
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### lint-penimports

Arguments: `lint rust/parity/fixtures/pen-imports.pen --json`

at status (1→70)

status:

```diff
expected exit code 1, got exit code 70
```

at stdout (lines missing), line 1, length 2364 expected, 0 got

stdout:

```diff
- {
-   "messages": [
-     {
-       "ruleId": "prefer-auto-layout",
-       "severity": "info",
-       "message": "Frame with 3 children doesn't use auto layout",
-       "nodeId": "screen",
-       "nodeName": "Screen",
-       "nodePath": [
-         "Screen",
-         "Screen"
-       ],
-       "suggest": "Add horizontal or vertical auto layout",
-       "data": {
-         "children": 3
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"frame\" is not descriptive",
-       "nodeId": "cta",
-       "nodeName": "frame",
-       "nodePath": [
-         "Screen",
-         "Screen",
-         "frame"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "frame"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 4.34:1 is below WCAG AA",
-       "nodeId": "cta#label",
-       "nodeName": "ui:button",
-       "nodePath": [
-         "Screen",
-         "Screen",
-         "frame",
-         "ui:button"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 4.34,
-         "minRatio": 4.5,
-         "foreground": "#737373",
-         "background": "#F5F5F5"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 4.34:1 is below WCAG AA",
-       "nodeId": "chart#label",
-       "nodeName": "./scripts/chart.js",
-       "nodePath": [
-         "Screen",
-         "Screen",
-         "script",
-         "./scripts/chart.js"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 4.34,
-         "minRatio": 4.5,
-         "foreground": "#737373",
-         "background": "#F5F5F5"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 4.34:1 is below WCAG AA",
-       "nodeId": "site#label",
-       "nodeName": "https://example.com",
-       "nodePath": [
-         "Screen",
-         "Screen",
-         "browser",
-         "https://example.com"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 4.34,
-         "minRatio": 4.5,
-         "foreground": "#737373",
-         "background": "#F5F5F5"
-       }
-     }
-   ],
-   "errorCount": 3,
-   "warningCount": 0,
-   "infoCount": 2
- }
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ rust/parity/fix…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ rust/parity/fixtures/pen-imports.pen: could not open the libraries it imports (./library/ui.lib.pen); their components read as placeholders.
- ⚠ rust/parity/fixtures/pen-imports.pen: uses node types it does not know (script, browser); they read as placeholder frames.
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### lint-penlayout

Arguments: `lint rust/parity/fixtures/pen-layout-defaults.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 79 expected, 0 got

stdout:

```diff
- {
-   "messages": [],
-   "errorCount": 0,
-   "warningCount": 0,
-   "infoCount": 0
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### lint-pensimple-text

Arguments: `lint rust/parity/fixtures/pencil_simple.pen`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 6409 expected, 0 got

stdout:

```diff
- 
- Lint issues: 0 errors, 0 warnings, 25 info
- 
- [0]  ✓ info pixel-perfect Step 2 Frame / Step 2 Frame
-      message: Subpixel values: x: -342.4820139771605
-      node: Step 2 Frame (tMcTy)
-      suggest: Round to whole pixels for crisp rendering
- 
- [1]  ✓ info consistent-radius Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1
-      message: Corner radius 999px is not in scale
-      node: label1 (7sf3L)
-      suggest: Use a radius token or a scale value
- 
- [2]  ✓ info no-hidden-layers Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1 / icon-Star-2
-      message: Hidden layer detected
-      node: icon-Star-2 (hQfg7)
-      suggest: Delete if unused or keep only if required for component states
- 
- [3]  ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1 / icon-Star-2 / Vector 2134
-      message: Default layer name "Vector 2134" is not descriptive
-      node: Vector 2134 (bfsaA)
-      suggest: Rename to describe the layer purpose
- 
- [4]  ✓ info no-deeply-nested Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1 / icon-Star-2 / Vector 2134
-      message: Layer nested 7 levels deep (max 6)
-      node: Vector 2134 (bfsaA)
-      suggest: Flatten structure or extract a component
- 
- [5]  ✓ info pixel-perfect Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1 / icon-Star-2 / Vector 2134
-      message: Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852
-      node: Vector 2134 (bfsaA)
-      suggest: Round to whole pixels for crisp rendering
- 
- [6]  ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row1 / cell1_1 / label1 / Text
-      message: Default layer name "Text" is not descriptive
-      node: Text (vyafU)
-      suggest: Rename to describe the layer purpose
- 
- [7]  ✓ info consistent-radius Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2
-      message: Corner radius 999px is not in scale
-      node: label2 (bBwqn)
-      suggest: Use a radius token or a scale value
- 
- [8]  ✓ info no-hidden-layers Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2 / icon-Star-2
-      message: Hidden layer detected
-      node: icon-Star-2 (kuVAj)
-      suggest: Delete if unused or keep only if required for component states
- 
- [9]  ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2 / icon-Star-2 / Vector 2134
-      message: Default layer name "Vector 2134" is not descriptive
-      node: Vector 2134 (xpHWn)
-      suggest: Rename to describe the layer purpose
- 
- [10] ✓ info no-deeply-nested Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2 / icon-Star-2 / Vector 2134
-      message: Layer nested 7 levels deep (max 6)
-      node: Vector 2134 (xpHWn)
-      suggest: Flatten structure or extract a component
- 
- [11] ✓ info pixel-perfect Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2 / icon-Star-2 / Vector 2134
-      message: Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852
-      node: Vector 2134 (xpHWn)
-      suggest: Round to whole pixels for crisp rendering
- 
- [12] ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row2 / cell2_1 / label2 / Text
-      message: Default layer name "Text" is not descriptive
-      node: Text (f8lmB)
-      suggest: Rename to describe the layer purpose
- 
- [13] ✓ info consistent-radius Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3
-      message: Corner radius 999px is not in scale
-      node: label3 (m4d8M)
-      suggest: Use a radius token or a scale value
- 
- [14] ✓ info no-hidden-layers Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3 / icon-Star-2
-      message: Hidden layer detected
-      node: icon-Star-2 (xtD4B)
-      suggest: Delete if unused or keep only if required for component states
- 
- [15] ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3 / icon-Star-2 / Vector 2134
-      message: Default layer name "Vector 2134" is not descriptive
-      node: Vector 2134 (RUy24)
-      suggest: Rename to describe the layer purpose
- 
- [16] ✓ info no-deeply-nested Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3 / icon-Star-2 / Vector 2134
-      message: Layer nested 7 levels deep (max 6)
-      node: Vector 2134 (RUy24)
-      suggest: Flatten structure or extract a component
- 
- [17] ✓ info pixel-perfect Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3 / icon-Star-2 / Vector 2134
-      message: Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852
-      node: Vector 2134 (RUy24)
-      suggest: Round to whole pixels for crisp rendering
- 
- [18] ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row3 / cell3_1 / label3 / Text
-      message: Default layer name "Text" is not descriptive
-      node: Text (4CH4H)
-      suggest: Rename to describe the layer purpose
- 
- [19] ✓ info consistent-radius Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4
-      message: Corner radius 999px is not in scale
-      node: label4 (zPJ49)
-      suggest: Use a radius token or a scale value
- 
- [20] ✓ info no-hidden-layers Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4 / icon-Star-2
-      message: Hidden layer detected
-      node: icon-Star-2 (HGqBt)
-      suggest: Delete if unused or keep only if required for component states
- 
- [21] ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4 / icon-Star-2 / Vector 2134
-      message: Default layer name "Vector 2134" is not descriptive
-      node: Vector 2134 (Y9iKG)
-      suggest: Rename to describe the layer purpose
- 
- [22] ✓ info no-deeply-nested Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4 / icon-Star-2 / Vector 2134
-      message: Layer nested 7 levels deep (max 6)
-      node: Vector 2134 (Y9iKG)
-      suggest: Flatten structure or extract a component
- 
- [23] ✓ info pixel-perfect Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4 / icon-Star-2 / Vector 2134
-      message: Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852
-      node: Vector 2134 (Y9iKG)
-      suggest: Round to whole pixels for crisp rendering
- 
- [24] ✓ info no-default-names Step 2 Frame / Step 2 Frame / table / row4 / cell4_1 / label4 / Text
-      message: Default layer name "Text" is not descriptive
-      node: Text (VpMV3)
-      suggest: Rename to describe the layer purpose
- 
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### lint-pensimple

Arguments: `lint rust/parity/fixtures/pencil_simple.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 13396 expected, 0 got

stdout:

```diff
- {
-   "messages": [
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: -342.4820139771605",
-       "nodeId": "tMcTy",
-       "nodeName": "Step 2 Frame",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": -342.4820139771605
-       },
-       "fix": {
-         "kind": "set",
-         "changes": {
-           "x": -342
-         }
-       }
-     },
-     {
-       "ruleId": "consistent-radius",
-       "severity": "info",
-       "message": "Corner radius 999px is not in scale",
-       "nodeId": "7sf3L",
-       "nodeName": "label1",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1"
-       ],
-       "suggest": "Use a radius token or a scale value",
-       "data": {
-         "radius": 999
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "cornerRadius": 9999
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "no-hidden-layers",
-       "severity": "info",
-       "message": "Hidden layer detected",
-       "nodeId": "hQfg7",
-       "nodeName": "icon-Star-2",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1",
-         "icon-Star-2"
-       ],
-       "suggest": "Delete if unused or keep only if required for component states",
-       "suggestions": [
-         {
-           "kind": "delete"
-         }
-       ]
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Vector 2134\" is not descriptive",
-       "nodeId": "bfsaA",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Vector 2134"
-       }
-     },
-     {
-       "ruleId": "no-deeply-nested",
-       "severity": "info",
-       "message": "Layer nested 7 levels deep (max 6)",
-       "nodeId": "bfsaA",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Flatten structure or extract a component",
-       "data": {
-         "depth": 7,
-         "maxDepth": 6
-       }
-     },
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852",
-       "nodeId": "bfsaA",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": 1.8756510019302368,
-         "y": 1.89599609375,
-         "width": 12.25,
-         "height": 12.250665664672852
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Text\" is not descriptive",
-       "nodeId": "vyafU",
-       "nodeName": "Text",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row1",
-         "cell1_1",
-         "label1",
-         "Text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Text"
-       }
-     },
-     {
-       "ruleId": "consistent-radius",
-       "severity": "info",
-       "message": "Corner radius 999px is not in scale",
-       "nodeId": "bBwqn",
-       "nodeName": "label2",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2"
-       ],
-       "suggest": "Use a radius token or a scale value",
-       "data": {
-         "radius": 999
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "cornerRadius": 9999
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "no-hidden-layers",
-       "severity": "info",
-       "message": "Hidden layer detected",
-       "nodeId": "kuVAj",
-       "nodeName": "icon-Star-2",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2",
-         "icon-Star-2"
-       ],
-       "suggest": "Delete if unused or keep only if required for component states",
-       "suggestions": [
-         {
-           "kind": "delete"
-         }
-       ]
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Vector 2134\" is not descriptive",
-       "nodeId": "xpHWn",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Vector 2134"
-       }
-     },
-     {
-       "ruleId": "no-deeply-nested",
-       "severity": "info",
-       "message": "Layer nested 7 levels deep (max 6)",
-       "nodeId": "xpHWn",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Flatten structure or extract a component",
-       "data": {
-         "depth": 7,
-         "maxDepth": 6
-       }
-     },
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852",
-       "nodeId": "xpHWn",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": 1.8756510019302368,
-         "y": 1.89599609375,
-         "width": 12.25,
-         "height": 12.250665664672852
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Text\" is not descriptive",
-       "nodeId": "f8lmB",
-       "nodeName": "Text",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row2",
-         "cell2_1",
-         "label2",
-         "Text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Text"
-       }
-     },
-     {
-       "ruleId": "consistent-radius",
-       "severity": "info",
-       "message": "Corner radius 999px is not in scale",
-       "nodeId": "m4d8M",
-       "nodeName": "label3",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3"
-       ],
-       "suggest": "Use a radius token or a scale value",
-       "data": {
-         "radius": 999
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "cornerRadius": 9999
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "no-hidden-layers",
-       "severity": "info",
-       "message": "Hidden layer detected",
-       "nodeId": "xtD4B",
-       "nodeName": "icon-Star-2",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3",
-         "icon-Star-2"
-       ],
-       "suggest": "Delete if unused or keep only if required for component states",
-       "suggestions": [
-         {
-           "kind": "delete"
-         }
-       ]
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Vector 2134\" is not descriptive",
-       "nodeId": "RUy24",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Vector 2134"
-       }
-     },
-     {
-       "ruleId": "no-deeply-nested",
-       "severity": "info",
-       "message": "Layer nested 7 levels deep (max 6)",
-       "nodeId": "RUy24",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Flatten structure or extract a component",
-       "data": {
-         "depth": 7,
-         "maxDepth": 6
-       }
-     },
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852",
-       "nodeId": "RUy24",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": 1.8756510019302368,
-         "y": 1.89599609375,
-         "width": 12.25,
-         "height": 12.250665664672852
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Text\" is not descriptive",
-       "nodeId": "4CH4H",
-       "nodeName": "Text",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row3",
-         "cell3_1",
-         "label3",
-         "Text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Text"
-       }
-     },
-     {
-       "ruleId": "consistent-radius",
-       "severity": "info",
-       "message": "Corner radius 999px is not in scale",
-       "nodeId": "zPJ49",
-       "nodeName": "label4",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4"
-       ],
-       "suggest": "Use a radius token or a scale value",
-       "data": {
-         "radius": 999
-       },
-       "suggestions": [
-         {
-           "kind": "set",
-           "changes": {
-             "cornerRadius": 9999
-           }
-         }
-       ]
-     },
-     {
-       "ruleId": "no-hidden-layers",
-       "severity": "info",
-       "message": "Hidden layer detected",
-       "nodeId": "HGqBt",
-       "nodeName": "icon-Star-2",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4",
-         "icon-Star-2"
-       ],
-       "suggest": "Delete if unused or keep only if required for component states",
-       "suggestions": [
-         {
-           "kind": "delete"
-         }
-       ]
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Vector 2134\" is not descriptive",
-       "nodeId": "Y9iKG",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Vector 2134"
-       }
-     },
-     {
-       "ruleId": "no-deeply-nested",
-       "severity": "info",
-       "message": "Layer nested 7 levels deep (max 6)",
-       "nodeId": "Y9iKG",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Flatten structure or extract a component",
-       "data": {
-         "depth": 7,
-         "maxDepth": 6
-       }
-     },
-     {
-       "ruleId": "pixel-perfect",
-       "severity": "info",
-       "message": "Subpixel values: x: 1.8756510019302368, y: 1.89599609375, width: 12.25, height: 12.250665664672852",
-       "nodeId": "Y9iKG",
-       "nodeName": "Vector 2134",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4",
-         "icon-Star-2",
-         "Vector 2134"
-       ],
-       "suggest": "Round to whole pixels for crisp rendering",
-       "data": {
-         "x": 1.8756510019302368,
-         "y": 1.89599609375,
-         "width": 12.25,
-         "height": 12.250665664672852
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"Text\" is not descriptive",
-       "nodeId": "VpMV3",
-       "nodeName": "Text",
-       "nodePath": [
-         "Step 2 Frame",
-         "Step 2 Frame",
-         "table",
-         "row4",
-         "cell4_1",
-         "label4",
-         "Text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "Text"
-       }
-     }
-   ],
-   "errorCount": 0,
-   "warningCount": 0,
-   "infoCount": 25
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### lint-penvars

Arguments: `lint rust/parity/fixtures/pen-variables.pen --json`

at status (1→70)

status:

```diff
expected exit code 1, got exit code 70
```

at stdout (lines missing), line 1, length 3818 expected, 0 got

stdout:

```diff
- {
-   "messages": [
-     {
-       "ruleId": "no-hardcoded-colors",
-       "severity": "info",
-       "message": "Hardcoded fill color #4094D0 matches variable \"merk-blauw\"",
-       "nodeId": "literal",
-       "nodeName": "Literal values",
-       "nodePath": [
-         "Literal values",
-         "Literal values"
-       ],
-       "suggest": "Bind fill to \"merk-blauw\"",
-       "data": {
-         "paint": "fill",
-         "index": 0,
-         "color": "#4094D0",
-         "variableId": "[..]:5",
-         "variableName": "merk-blauw"
-       },
-       "fix": {
-         "kind": "bind-variable",
-         "path": "fills/0/color",
-         "variableId": "[..]:5",
-         "variableName": "merk-blauw"
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"text\" is not descriptive",
-       "nodeId": "literal-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "Literal values",
-         "text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "text"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 3.30:1 is below WCAG AA",
-       "nodeId": "literal-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "Literal values",
-         "text"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 3.29,
-         "minRatio": 4.5,
-         "foreground": "#FFFFFF",
-         "background": "#4094D0"
-       }
-     },
-     {
-       "ruleId": "text-style-required",
-       "severity": "info",
-       "message": "Text layer without typography variable bindings",
-       "nodeId": "literal-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "Literal values",
-         "text"
-       ],
-       "suggest": "Bind font size or font family to a shared text token when possible"
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"text\" is not descriptive",
-       "nodeId": "plain-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "$name references",
-         "text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "text"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 3.30:1 is below WCAG AA",
-       "nodeId": "plain-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "$name references",
-         "text"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 3.29,
-         "minRatio": 4.5,
-         "foreground": "#FFFFFF",
-         "background": "#4094D0"
-       }
-     },
-     {
-       "ruleId": "no-default-names",
-       "severity": "info",
-       "message": "Default layer name \"text\" is not descriptive",
-       "nodeId": "dashed-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "$--name references",
-         "text"
-       ],
-       "suggest": "Rename to describe the layer purpose",
-       "data": {
-         "name": "text"
-       }
-     },
-     {
-       "ruleId": "color-contrast",
-       "severity": "error",
-       "message": "Contrast ratio 3.30:1 is below WCAG AA",
-       "nodeId": "dashed-text",
-       "nodeName": "text",
-       "nodePath": [
-         "Literal values",
-         "$--name references",
-         "text"
-       ],
-       "suggest": "Increase contrast between text and background",
-       "data": {
-         "ratio": 3.29,
-         "minRatio": 4.5,
-         "foreground": "#FFFFFF",
-         "background": "#4094D0"
-       }
-     }
-   ],
-   "errorCount": 3,
-   "warningCount": 0,
-   "infoCount": 5
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### node-pen

Arguments: `node rust/parity/fixtures/pencil_simple.pen --id tMcTy --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 569 expected, 0 got

stdout:

```diff
- {
-   "id": "tMcTy",
-   "name": "Step 2 Frame",
-   "type": "FRAME",
-   "x": -342,
-   "y": 300,
-   "width": 1440,
-   "height": 284,
-   "visible": true,
-   "locked": false,
-   "opacity": 1,
-   "rotation": 0,
-   "fills": [],
-   "strokes": [],
-   "effects": [],
-   "blendMode": "PASS_THROUGH",
-   "layoutMode": "VERTICAL",
-   "layoutDirection": "AUTO",
-   "fontFamily": "Inter",
-   "fontSize": 14,
-   "fontWeight": 400,
-   "textDirection": "AUTO",
-   "text": null,
-   "parent": {
-     "id": "[..]:20",
-     "name": "Step 2 Frame",
-     "type": "CANVAS"
-   },
-   "children": 1,
-   "boundVariables": {}
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### query-frame

Arguments: `query rust/parity/fixtures/pencil_simple.pen '//FRAME[@width > 300]' --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 1602 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "tMcTy",
-     "name": "Step 2 Frame",
-     "type": "FRAME",
-     "x": -342,
-     "y": 300,
-     "width": 1440,
-     "height": 284
-   },
-   {
-     "id": "8vM6Y",
-     "name": "table",
-     "type": "FRAME",
-     "x": 0,
-     "y": 0,
-     "width": 1440,
-     "height": 284
-   },
-   {
-     "id": "yenJQ",
-     "name": "headerRow",
-     "type": "FRAME",
-     "x": 0,
-     "y": 0,
-     "width": 1440,
-     "height": 44
-   },
-   {
-     "id": "0ldrD",
-     "name": "descHeader",
-     "type": "FRAME",
-     "x": 400,
-     "y": 0,
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "xQYgw",
-     "name": "row1",
-     "type": "FRAME",
-     "x": 0,
-     "y": 44,
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "gfjMN",
-     "name": "cell1_3",
-     "type": "FRAME",
-     "x": 400,
-     "y": 8,
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "fBU8e",
-     "name": "row2",
-     "type": "FRAME",
-     "x": 0,
-     "y": 104,
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "op4VX",
-     "name": "cell2_3",
-     "type": "FRAME",
-     "x": 400,
-     "y": 8,
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "lCEOB",
-     "name": "row3",
-     "type": "FRAME",
-     "x": 0,
-     "y": 164,
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "byVdB",
-     "name": "cell3_3",
-     "type": "FRAME",
-     "x": 400,
-     "y": 8,
-     "width": 800,
-     "height": 44
-   },
-   {
-     "id": "vs7w0",
-     "name": "row4",
-     "type": "FRAME",
-     "x": 0,
-     "y": 224,
-     "width": 1440,
-     "height": 60
-   },
-   {
-     "id": "aXh0R",
-     "name": "cell4_3",
-     "type": "FRAME",
-     "x": 400,
-     "y": 8,
-     "width": 800,
-     "height": 44
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tool-call-render

Arguments: `tool call render rust/parity/fixtures/pencil_simple.pen --args-file -`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 94 expected, 0 got

stdout:

```diff
- {
-   "id": "[..]:80",
-   "name": "Card",
-   "type": "FRAME",
-   "children": [
-     "[..]:81"
-   ]
- }
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ Changes were no…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ Changes were not saved; pass --write or --output
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tool-call-tree

Arguments: `tool call get_page_tree rust/parity/fixtures/pencil_simple.pen --args-file -`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 15583 expected, 0 got

stdout:

```diff
- {
-   "page": "Step 2 Frame",
-   "children": [
-     {
-       "id": "tMcTy",
-       "type": "FRAME",
-       "name": "Step 2 Frame",
-       "w": 1440,
-       "h": 284,
-       "children": [
-         {
-           "id": "8vM6Y",
-           "type": "FRAME",
-           "name": "table",
-           "w": 1440,
-           "h": 284,
-           "children": [
-             {
-               "id": "yenJQ",
-               "type": "FRAME",
-               "name": "headerRow",
-               "w": 1440,
-               "h": 44,
-               "children": [
-                 {
-                   "id": "sqVKX",
-                   "type": "FRAME",
-                   "name": "statusHeader",
-                   "w": 160,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "lmf6z",
-                       "type": "TEXT",
-                       "name": "Label",
-                       "w": 136,
-                       "h": 20,
-                       "text": "Status"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "ezfCh",
-                   "type": "FRAME",
-                   "name": "nameHeader",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "MyCud",
-                       "type": "TEXT",
-                       "name": "Label",
-                       "w": 216,
-                       "h": 20,
-                       "text": "Name"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "0ldrD",
-                   "type": "FRAME",
-                   "name": "descHeader",
-                   "w": 800,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "TcZUY",
-                       "type": "TEXT",
-                       "name": "Label",
-                       "w": 776,
-                       "h": 20,
-                       "text": "Description"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "xZ35W",
-                   "type": "FRAME",
-                   "name": "dateHeader",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "fn6Yp",
-                       "type": "TEXT",
-                       "name": "Label",
-                       "w": 216,
-                       "h": 20,
-                       "text": "Return date"
-                     }
-                   ]
-                 }
-               ]
-             },
-             {
-               "id": "xQYgw",
-               "type": "FRAME",
-               "name": "row1",
-               "w": 1440,
-               "h": 60,
-               "children": [
-                 {
-                   "id": "xyh1A",
-                   "type": "FRAME",
-                   "name": "cell1_1",
-                   "w": 160,
-                   "h": 60,
-                   "children": [
-                     {
-                       "id": "7sf3L",
-                       "type": "FRAME",
-                       "name": "label1",
-                       "w": 16,
-                       "h": 36,
-                       "children": [
-                         {
-                           "id": "hQfg7",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
-                           "children": [
-                             {
-                               "id": "bfsaA",
-                               "type": "VECTOR",
-                               "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
-                             }
-                           ]
-                         },
-                         {
-                           "id": "vyafU",
-                           "type": "TEXT",
-                           "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "New"
-                         }
-                       ]
-                     }
-                   ]
-                 },
-                 {
-                   "id": "KcWns",
-                   "type": "FRAME",
-                   "name": "cell1_2",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "dmRQr",
-                       "type": "TEXT",
-                       "name": "text1_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Aurora Scout"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "gfjMN",
-                   "type": "FRAME",
-                   "name": "cell1_3",
-                   "w": 800,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "C5Srv",
-                       "type": "TEXT",
-                       "name": "text1_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Lightweight rover ideal for high-speed reconnaissance."
-                     }
-                   ]
-                 },
-                 {
-                   "id": "eQLRn",
-                   "type": "FRAME",
-                   "name": "cell1_4",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "8V0iw",
-                       "type": "TEXT",
-                       "name": "text1_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 543"
-                     }
-                   ]
-                 }
-               ]
-             },
-             {
-               "id": "fBU8e",
-               "type": "FRAME",
-               "name": "row2",
-               "w": 1440,
-               "h": 60,
-               "children": [
-                 {
-                   "id": "IXh0q",
-                   "type": "FRAME",
-                   "name": "cell2_1",
-                   "w": 160,
-                   "h": 60,
-                   "children": [
-                     {
-                       "id": "bBwqn",
-                       "type": "FRAME",
-                       "name": "label2",
-                       "w": 16,
-                       "h": 36,
-                       "children": [
-                         {
-                           "id": "kuVAj",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
-                           "children": [
-                             {
-                               "id": "xpHWn",
-                               "type": "VECTOR",
-                               "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
-                             }
-                           ]
-                         },
-                         {
-                           "id": "f8lmB",
-                           "type": "TEXT",
-                           "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Active"
-                         }
-                       ]
-                     }
-                   ]
-                 },
-                 {
-                   "id": "Aq6nR",
-                   "type": "FRAME",
-                   "name": "cell2_2",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "QcQDZ",
-                       "type": "TEXT",
-                       "name": "text2_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Curiosity-X"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "op4VX",
-                   "type": "FRAME",
-                   "name": "cell2_3",
-                   "w": 800,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "GAr4U",
-                       "type": "TEXT",
-                       "name": "text2_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Reliable all-rounder for exploration and sample collection."
-                     }
-                   ]
-                 },
-                 {
-                   "id": "8hHaO",
-                   "type": "FRAME",
-                   "name": "cell2_4",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "2yr9Q",
-                       "type": "TEXT",
-                       "name": "text2_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 527"
-                     }
-                   ]
-                 }
-               ]
-             },
-             {
-               "id": "lCEOB",
-               "type": "FRAME",
-               "name": "row3",
-               "w": 1440,
-               "h": 60,
-               "children": [
-                 {
-                   "id": "0V1hD",
-                   "type": "FRAME",
-                   "name": "cell3_1",
-                   "w": 160,
-                   "h": 60,
-                   "children": [
-                     {
-                       "id": "m4d8M",
-                       "type": "FRAME",
-                       "name": "label3",
-                       "w": 16,
-                       "h": 36,
-                       "children": [
-                         {
-                           "id": "xtD4B",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
-                           "children": [
-                             {
-                               "id": "RUy24",
-                               "type": "VECTOR",
-                               "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
-                             }
-                           ]
-                         },
-                         {
-                           "id": "4CH4H",
-                           "type": "TEXT",
-                           "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Active"
-                         }
-                       ]
-                     }
-                   ]
-                 },
-                 {
-                   "id": "ISiZP",
-                   "type": "FRAME",
-                   "name": "cell3_2",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "89Sn8",
-                       "type": "TEXT",
-                       "name": "text3_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Pathfinder Neo"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "byVdB",
-                   "type": "FRAME",
-                   "name": "cell3_3",
-                   "w": 800,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "OlqlE",
-                       "type": "TEXT",
-                       "name": "text3_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Compact model for short-range geological missions."
-                     }
-                   ]
-                 },
-                 {
-                   "id": "i5v93",
-                   "type": "FRAME",
-                   "name": "cell3_4",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "XvQPg",
-                       "type": "TEXT",
-                       "name": "text3_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 519"
-                     }
-                   ]
-                 }
-               ]
-             },
-             {
-               "id": "vs7w0",
-               "type": "FRAME",
-               "name": "row4",
-               "w": 1440,
-               "h": 60,
-               "children": [
-                 {
-                   "id": "DuO65",
-                   "type": "FRAME",
-                   "name": "cell4_1",
-                   "w": 160,
-                   "h": 60,
-                   "children": [
-                     {
-                       "id": "zPJ49",
-                       "type": "FRAME",
-                       "name": "label4",
-                       "w": 16,
-                       "h": 36,
-                       "children": [
-                         {
-                           "id": "HGqBt",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
-                           "children": [
-                             {
-                               "id": "Y9iKG",
-                               "type": "VECTOR",
-                               "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
-                             }
-                           ]
-                         },
-                         {
-                           "id": "VpMV3",
-                           "type": "TEXT",
-                           "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Maintenance"
-                         }
-                       ]
-                     }
-                   ]
-                 },
-                 {
-                   "id": "KBNRC",
-                   "type": "FRAME",
-                   "name": "cell4_2",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "UP7Sw",
-                       "type": "TEXT",
-                       "name": "text4_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Spirit-9"
-                     }
-                   ]
-                 },
-                 {
-                   "id": "aXh0R",
-                   "type": "FRAME",
-                   "name": "cell4_3",
-                   "w": 800,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "iU8Zz",
-                       "type": "TEXT",
-                       "name": "text4_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Completed mapping of Sector D-12 successfully."
-                     }
-                   ]
-                 },
-                 {
-                   "id": "xboou",
-                   "type": "FRAME",
-                   "name": "cell4_4",
-                   "w": 240,
-                   "h": 44,
-                   "children": [
-                     {
-                       "id": "WWEhL",
-                       "type": "TEXT",
-                       "name": "text4_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "—"
-                     }
-                   ]
-                 }
-               ]
-             }
-           ]
-         }
-       ]
-     }
-   ]
- }
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tree-penbutton

Arguments: `tree rust/parity/fixtures/pencil_button.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 742 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "T3Um0",
-     "name": "Button/Large/Default",
-     "type": "COMPONENT",
-     "x": 463,
-     "y": 258,
-     "width": 78,
-     "height": 48,
-     "children": [
-       {
-         "id": "fd4qq",
-         "name": "plus",
-         "type": "FRAME",
-         "x": 24,
-         "y": 12,
-         "width": 24,
-         "height": 24,
-         "children": [
-           {
-             "id": "NWqkO",
-             "name": "Vector",
-             "type": "VECTOR",
-             "x": 6,
-             "y": 6,
-             "width": 12,
-             "height": 12
-           }
-         ]
-       },
-       {
-         "id": "8RtfK",
-         "name": "Button",
-         "type": "TEXT",
-         "x": 54,
-         "y": 14,
-         "width": 0,
-         "height": 20
-       }
-     ]
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tree-penimports

Arguments: `tree rust/parity/fixtures/pen-imports.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 1403 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "screen",
-     "name": "Screen",
-     "type": "FRAME",
-     "x": 0,
-     "y": 0,
-     "width": 800,
-     "height": 300,
-     "children": [
-       {
-         "id": "cta",
-         "name": "frame",
-         "type": "FRAME",
-         "x": 24,
-         "y": 24,
-         "width": 66,
-         "height": 31,
-         "children": [
-           {
-             "id": "cta#label",
-             "name": "ui:button",
-             "type": "TEXT",
-             "x": 8,
-             "y": 8,
-             "width": 50,
-             "height": 15
-           }
-         ]
-       },
-       {
-         "id": "chart",
-         "name": "script",
-         "type": "FRAME",
-         "x": 240,
-         "y": 24,
-         "width": 240,
-         "height": 160,
-         "children": [
-           {
-             "id": "chart#label",
-             "name": "./scripts/chart.js",
-             "type": "TEXT",
-             "x": 8,
-             "y": 8,
-             "width": 93,
-             "height": 15
-           }
-         ]
-       },
-       {
-         "id": "site",
-         "name": "browser",
-         "type": "FRAME",
-         "x": 520,
-         "y": 24,
-         "width": 240,
-         "height": 240,
-         "children": [
-           {
-             "id": "site#label",
-             "name": "https://example.com",
-             "type": "TEXT",
-             "x": 8,
-             "y": 8,
-             "width": 117,
-             "height": 15
-           }
-         ]
-       }
-     ]
-   }
- ]
```

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ rust/parity/fix…", got "⟨✗⟩ Not ported to R…"

stderr:

```diff
- ⚠ rust/parity/fixtures/pen-imports.pen: could not open the libraries it imports (./library/ui.lib.pen); their components read as placeholders.
- ⚠ rust/parity/fixtures/pen-imports.pen: uses node types it does not know (script, browser); they read as placeholder frames.
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tree-penlayout

Arguments: `tree rust/parity/fixtures/pen-layout-defaults.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 812 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "screen",
-     "name": "Screen",
-     "type": "FRAME",
-     "x": 0,
-     "y": 0,
-     "width": 1440,
-     "height": 564,
-     "children": [
-       {
-         "id": "section",
-         "name": "Omitted horizontal layout",
-         "type": "FRAME",
-         "x": 0,
-         "y": 0,
-         "width": 1440,
-         "height": 564,
-         "children": [
-           {
-             "id": "fixed-child",
-             "name": "Fixed child",
-             "type": "FRAME",
-             "x": 80,
-             "y": 72,
-             "width": 620,
-             "height": 420
-           },
-           {
-             "id": "fill-child",
-             "name": "Fill child",
-             "type": "FRAME",
-             "x": 756,
-             "y": 72,
-             "width": 604,
-             "height": 420
-           }
-         ]
-       }
-     ]
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tree-pensimple

Arguments: `tree rust/parity/fixtures/pencil_simple.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 17219 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "tMcTy",
-     "name": "Step 2 Frame",
-     "type": "FRAME",
-     "x": -342,
-     "y": 300,
-     "width": 1440,
-     "height": 284,
-     "children": [
-       {
-         "id": "8vM6Y",
-         "name": "table",
-         "type": "FRAME",
-         "x": 0,
-         "y": 0,
-         "width": 1440,
-         "height": 284,
-         "children": [
-           {
-             "id": "yenJQ",
-             "name": "headerRow",
-             "type": "FRAME",
-             "x": 0,
-             "y": 0,
-             "width": 1440,
-             "height": 44,
-             "children": [
-               {
-                 "id": "sqVKX",
-                 "name": "statusHeader",
-                 "type": "FRAME",
-                 "x": 0,
-                 "y": 0,
-                 "width": 160,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "lmf6z",
-                     "name": "Label",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 136,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "ezfCh",
-                 "name": "nameHeader",
-                 "type": "FRAME",
-                 "x": 160,
-                 "y": 0,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "MyCud",
-                     "name": "Label",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 216,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "0ldrD",
-                 "name": "descHeader",
-                 "type": "FRAME",
-                 "x": 400,
-                 "y": 0,
-                 "width": 800,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "TcZUY",
-                     "name": "Label",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 776,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "xZ35W",
-                 "name": "dateHeader",
-                 "type": "FRAME",
-                 "x": 1200,
-                 "y": 0,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "fn6Yp",
-                     "name": "Label",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 216,
-                     "height": 20
-                   }
-                 ]
-               }
-             ]
-           },
-           {
-             "id": "xQYgw",
-             "name": "row1",
-             "type": "FRAME",
-             "x": 0,
-             "y": 44,
-             "width": 1440,
-             "height": 60,
-             "children": [
-               {
-                 "id": "xyh1A",
-                 "name": "cell1_1",
-                 "type": "FRAME",
-                 "x": 0,
-                 "y": 0,
-                 "width": 160,
-                 "height": 60,
-                 "children": [
-                   {
-                     "id": "7sf3L",
-                     "name": "label1",
-                     "type": "FRAME",
-                     "x": 12,
-                     "y": 12,
-                     "width": 16,
-                     "height": 36,
-                     "children": [
-                       {
-                         "id": "hQfg7",
-                         "name": "icon-Star-2",
-                         "type": "FRAME",
-                         "x": 0,
-                         "y": 0,
-                         "width": 16,
-                         "height": 16,
-                         "children": [
-                           {
-                             "id": "bfsaA",
-                             "name": "Vector 2134",
-                             "type": "VECTOR",
-                             "x": 2,
-                             "y": 2,
-                             "width": 12,
-                             "height": 12
-                           }
-                         ]
-                       },
-                       {
-                         "id": "vyafU",
-                         "name": "Text",
-                         "type": "TEXT",
-                         "x": 8,
-                         "y": 8,
-                         "width": 0,
-                         "height": 20
-                       }
-                     ]
-                   }
-                 ]
-               },
-               {
-                 "id": "KcWns",
-                 "name": "cell1_2",
-                 "type": "FRAME",
-                 "x": 160,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "dmRQr",
-                     "name": "text1_2",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "gfjMN",
-                 "name": "cell1_3",
-                 "type": "FRAME",
-                 "x": 400,
-                 "y": 8,
-                 "width": 800,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "C5Srv",
-                     "name": "text1_3",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "eQLRn",
-                 "name": "cell1_4",
-                 "type": "FRAME",
-                 "x": 1200,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "8V0iw",
-                     "name": "text1_4",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               }
-             ]
-           },
-           {
-             "id": "fBU8e",
-             "name": "row2",
-             "type": "FRAME",
-             "x": 0,
-             "y": 104,
-             "width": 1440,
-             "height": 60,
-             "children": [
-               {
-                 "id": "IXh0q",
-                 "name": "cell2_1",
-                 "type": "FRAME",
-                 "x": 0,
-                 "y": 0,
-                 "width": 160,
-                 "height": 60,
-                 "children": [
-                   {
-                     "id": "bBwqn",
-                     "name": "label2",
-                     "type": "FRAME",
-                     "x": 12,
-                     "y": 12,
-                     "width": 16,
-                     "height": 36,
-                     "children": [
-                       {
-                         "id": "kuVAj",
-                         "name": "icon-Star-2",
-                         "type": "FRAME",
-                         "x": 0,
-                         "y": 0,
-                         "width": 16,
-                         "height": 16,
-                         "children": [
-                           {
-                             "id": "xpHWn",
-                             "name": "Vector 2134",
-                             "type": "VECTOR",
-                             "x": 2,
-                             "y": 2,
-                             "width": 12,
-                             "height": 12
-                           }
-                         ]
-                       },
-                       {
-                         "id": "f8lmB",
-                         "name": "Text",
-                         "type": "TEXT",
-                         "x": 8,
-                         "y": 8,
-                         "width": 0,
-                         "height": 20
-                       }
-                     ]
-                   }
-                 ]
-               },
-               {
-                 "id": "Aq6nR",
-                 "name": "cell2_2",
-                 "type": "FRAME",
-                 "x": 160,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "QcQDZ",
-                     "name": "text2_2",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "op4VX",
-                 "name": "cell2_3",
-                 "type": "FRAME",
-                 "x": 400,
-                 "y": 8,
-                 "width": 800,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "GAr4U",
-                     "name": "text2_3",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "8hHaO",
-                 "name": "cell2_4",
-                 "type": "FRAME",
-                 "x": 1200,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "2yr9Q",
-                     "name": "text2_4",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               }
-             ]
-           },
-           {
-             "id": "lCEOB",
-             "name": "row3",
-             "type": "FRAME",
-             "x": 0,
-             "y": 164,
-             "width": 1440,
-             "height": 60,
-             "children": [
-               {
-                 "id": "0V1hD",
-                 "name": "cell3_1",
-                 "type": "FRAME",
-                 "x": 0,
-                 "y": 0,
-                 "width": 160,
-                 "height": 60,
-                 "children": [
-                   {
-                     "id": "m4d8M",
-                     "name": "label3",
-                     "type": "FRAME",
-                     "x": 12,
-                     "y": 12,
-                     "width": 16,
-                     "height": 36,
-                     "children": [
-                       {
-                         "id": "xtD4B",
-                         "name": "icon-Star-2",
-                         "type": "FRAME",
-                         "x": 0,
-                         "y": 0,
-                         "width": 16,
-                         "height": 16,
-                         "children": [
-                           {
-                             "id": "RUy24",
-                             "name": "Vector 2134",
-                             "type": "VECTOR",
-                             "x": 2,
-                             "y": 2,
-                             "width": 12,
-                             "height": 12
-                           }
-                         ]
-                       },
-                       {
-                         "id": "4CH4H",
-                         "name": "Text",
-                         "type": "TEXT",
-                         "x": 8,
-                         "y": 8,
-                         "width": 0,
-                         "height": 20
-                       }
-                     ]
-                   }
-                 ]
-               },
-               {
-                 "id": "ISiZP",
-                 "name": "cell3_2",
-                 "type": "FRAME",
-                 "x": 160,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "89Sn8",
-                     "name": "text3_2",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "byVdB",
-                 "name": "cell3_3",
-                 "type": "FRAME",
-                 "x": 400,
-                 "y": 8,
-                 "width": 800,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "OlqlE",
-                     "name": "text3_3",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "i5v93",
-                 "name": "cell3_4",
-                 "type": "FRAME",
-                 "x": 1200,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "XvQPg",
-                     "name": "text3_4",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               }
-             ]
-           },
-           {
-             "id": "vs7w0",
-             "name": "row4",
-             "type": "FRAME",
-             "x": 0,
-             "y": 224,
-             "width": 1440,
-             "height": 60,
-             "children": [
-               {
-                 "id": "DuO65",
-                 "name": "cell4_1",
-                 "type": "FRAME",
-                 "x": 0,
-                 "y": 0,
-                 "width": 160,
-                 "height": 60,
-                 "children": [
-                   {
-                     "id": "zPJ49",
-                     "name": "label4",
-                     "type": "FRAME",
-                     "x": 12,
-                     "y": 12,
-                     "width": 16,
-                     "height": 36,
-                     "children": [
-                       {
-                         "id": "HGqBt",
-                         "name": "icon-Star-2",
-                         "type": "FRAME",
-                         "x": 0,
-                         "y": 0,
-                         "width": 16,
-                         "height": 16,
-                         "children": [
-                           {
-                             "id": "Y9iKG",
-                             "name": "Vector 2134",
-                             "type": "VECTOR",
-                             "x": 2,
-                             "y": 2,
-                             "width": 12,
-                             "height": 12
-                           }
-                         ]
-                       },
-                       {
-                         "id": "VpMV3",
-                         "name": "Text",
-                         "type": "TEXT",
-                         "x": 8,
-                         "y": 8,
-                         "width": 0,
-                         "height": 20
-                       }
-                     ]
-                   }
-                 ]
-               },
-               {
-                 "id": "KBNRC",
-                 "name": "cell4_2",
-                 "type": "FRAME",
-                 "x": 160,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "UP7Sw",
-                     "name": "text4_2",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "aXh0R",
-                 "name": "cell4_3",
-                 "type": "FRAME",
-                 "x": 400,
-                 "y": 8,
-                 "width": 800,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "iU8Zz",
-                     "name": "text4_3",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               },
-               {
-                 "id": "xboou",
-                 "name": "cell4_4",
-                 "type": "FRAME",
-                 "x": 1200,
-                 "y": 8,
-                 "width": 240,
-                 "height": 44,
-                 "children": [
-                   {
-                     "id": "WWEhL",
-                     "name": "text4_4",
-                     "type": "TEXT",
-                     "x": 12,
-                     "y": 12,
-                     "width": 0,
-                     "height": 20
-                   }
-                 ]
-               }
-             ]
-           }
-         ]
-       }
-     ]
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```

### tree-penvars

Arguments: `tree rust/parity/fixtures/pen-variables.pen --json`

at status (0→70)

status:

```diff
expected exit code 0, got exit code 70
```

at stdout (lines missing), line 1, length 1010 expected, 0 got

stdout:

```diff
- [
-   {
-     "id": "literal",
-     "name": "Literal values",
-     "type": "FRAME",
-     "x": 60,
-     "y": 80,
-     "width": 220,
-     "height": 160,
-     "children": [
-       {
-         "id": "literal-text",
-         "name": "text",
-         "type": "TEXT",
-         "x": 0,
-         "y": 0,
-         "width": 0,
-         "height": 20
-       }
-     ]
-   },
-   {
-     "id": "plain",
-     "name": "$name references",
-     "type": "FRAME",
-     "x": 320,
-     "y": 80,
-     "width": 220,
-     "height": 160,
-     "children": [
-       {
-         "id": "plain-text",
-         "name": "text",
-         "type": "TEXT",
-         "x": 0,
-         "y": 0,
-         "width": 0,
-         "height": 20
-       }
-     ]
-   },
-   {
-     "id": "dashed",
-     "name": "$--name references",
-     "type": "FRAME",
-     "x": 580,
-     "y": 80,
-     "width": 220,
-     "height": 160,
-     "children": [
-       {
-         "id": "dashed-text",
-         "name": "text",
-         "type": "TEXT",
-         "x": 0,
-         "y": 0,
-         "width": 0,
-         "height": 20
-       }
-     ]
-   }
- ]
```

at stderr (lines added), line 1, length 0 expected, 75 got

stderr:

```diff
+ ✗ Not ported to Rust yet: pen text measured with CanvasKit (render parity)
```
