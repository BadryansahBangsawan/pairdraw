# App replay

Build: `sh rust/parity/cli-canon.sh sh rust/parity/cli-rust.sh`

Passed: 677/704

Fallback rate: 0.0% (0/704 cases answered by the original)

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 14 | `49c088c6` | `stdout` | lines missing |
| 11 | `ff46f175` | `status` | 0→70 |
| 11 | `dae662bd` | `stderr` | lines added |
| 4 | `5b873203` | `stdout $[].height` | value |
| 3 | `a5209fc3` | `stderr` | text |
| 3 | `16313d5a` | `stdout $[].width` | value |
| 2 | `71dd031a` | `status` | 2→70 |
| 2 | `160c08c3` | `file pairdraw-report/report.json` | not written |
| 2 | `c7e37d6d` | `file pairdraw-report/report.md` | not written |
| 2 | `4892d381` | `stdout` | text |
| 1 | `80d645dc` | `stdout $.clusters[].nodes[].height` | value |
| 1 | `dde4f77d` | `file out/simple.fig` | not written |
| 1 | `7bd91b71` | `file out/node.fig` | text |
| 1 | `731c8513` | `file out/slots-node.fig` | text |
| 1 | `056961fc` | `file out/page.fig` | not written |
| 1 | `d6b74b47` | `file out/ds-page.fig` | not written |
| 1 | `3a88ba2b` | `file out/examples.svg` | not written |
| 1 | `1cd85aac` | `file out/circle-svg.svg` | not written |
| 1 | `1d50f6c3` | `file out/ds-svg.svg` | not written |
| 1 | `658376fd` | `file out/pensimple-svg.svg` | not written |
| 1 | `558946c4` | `file out/slots-svg.svg` | not written |
| 1 | `cd69f674` | `file out/changelog.fig` | not written |
| 1 | `9b33b7fc` | `file out/prose.fig` | not written |
| 1 | `c7d8f446` | `file out/login.fig` | not written |
| 1 | `224de552` | `stdout $.height` | value |
| 1 | `5fd922fc` | `status` | 0→1 |
| 1 | `9abc9bf4` | `stdout $.children[].h` | value |
| 1 | `e5053e7d` | `stdout $[].children[].width` | value |

## Failing cases

### analyze-clusters-pensimple

Arguments: `analyze clusters rust/parity/fixtures/pencil_simple.pen --json`

at stdout $.clusters[2].nodes[0].height (value): expected 60, got 56

stdout:

```diff
  ⋮
            "name": "row1",
            "type": "FRAME",
            "width": 1440,
-           "height": 60,
+           "height": 56,
            "childCount": 4
          },
          {
  ⋮
            "name": "row2",
            "type": "FRAME",
            "width": 1440,
-           "height": 60,
+           "height": 56,
            "childCount": 4
          },
          {
  ⋮
            "name": "row3",
            "type": "FRAME",
            "width": 1440,
-           "height": 60,
+           "height": 56,
            "childCount": 4
          },
          {
  ⋮
            "name": "row4",
            "type": "FRAME",
            "width": 1440,
-           "height": 60,
+           "height": 56,
            "childCount": 4
          }
        ]
  ⋮
            "name": "cell1_1",
            "type": "FRAME",
            "width": 160,
-           "height": 60,
+           "height": 56,
            "childCount": 1
          },
          {
  ⋮
            "name": "cell2_1",
            "type": "FRAME",
            "width": 160,
-           "height": 60,
+           "height": 56,
            "childCount": 1
          },
          {
  ⋮
            "name": "cell3_1",
            "type": "FRAME",
            "width": 160,
-           "height": 60,
+           "height": 56,
            "childCount": 1
          },
          {
  ⋮
            "name": "cell4_1",
            "type": "FRAME",
            "width": 160,
-           "height": 60,
+           "height": 56,
            "childCount": 1
+         }
+       ]
+     },
+     {
+       "signature": "FRAME:70x30|FRAME:1,TEXT:1",
+       "nodes": [
+         {
+           "id": "bBwqn",
+           "name": "label2",
+           "type": "FRAME",
+           "width": 67,
+           "height": 32,
+           "childCount": 2
+         },
+         {
+           "id": "m4d8M",
+           "name": "label3",
+           "type": "FRAME",
+           "width": 67,
+           "height": 32,
+           "childCount": 2
          }
        ]
      }
  ⋮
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

at stderr (lines added), line 1, length 0 expected, 82 got

stderr:

```diff
+ ✗ Not ported to Rust yet: export svg: text layout needs CanvasKit (render parity)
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

### find-limit

Arguments: `find rust/parity/fixtures/pencil_simple.pen --limit 2 --json`

at stdout $[0].height (value): expected 284, got 268

stdout:

```diff
  ⋮
      "name": "Step 2 Frame",
      "type": "FRAME",
      "width": 1440,
-     "height": 284
+     "height": 268
    },
    {
      "id": "8vM6Y",
      "name": "table",
      "type": "FRAME",
      "width": 1440,
-     "height": 284
+     "height": 268
    }
  ]
```

### find-penbutton

Arguments: `find rust/parity/fixtures/pencil_button.pen --json`

at stdout $[0].width (value): expected 78, got 129

stdout:

```diff
  ⋮
      "id": "T3Um0",
      "name": "Button/Large/Default",
      "type": "COMPONENT",
-     "width": 78,
+     "width": 129,
      "height": 48
    },
    {
  ⋮
      "id": "8RtfK",
      "name": "Button",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 51,
+     "height": 22
    }
  ]
```

### find-pensimple

Arguments: `find rust/parity/fixtures/pencil_simple.pen --json`

at stdout $[0].height (value): expected 284, got 268

stdout:

```diff
  ⋮
      "name": "Step 2 Frame",
      "type": "FRAME",
      "width": 1440,
-     "height": 284
+     "height": 268
    },
    {
      "id": "8vM6Y",
      "name": "table",
      "type": "FRAME",
      "width": 1440,
-     "height": 284
+     "height": 268
    },
    {
      "id": "yenJQ",
  ⋮
      "name": "row1",
      "type": "FRAME",
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "xyh1A",
      "name": "cell1_1",
      "type": "FRAME",
      "width": 160,
-     "height": 60
+     "height": 56
    },
    {
      "id": "7sf3L",
      "name": "label1",
      "type": "FRAME",
-     "width": 16,
-     "height": 36
+     "width": 42,
+     "height": 32
    },
    {
      "id": "hQfg7",
  ⋮
      "id": "vyafU",
      "name": "Text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 26,
+     "height": 16
    },
    {
      "id": "KcWns",
  ⋮
      "id": "dmRQr",
      "name": "text1_2",
      "type": "TEXT",
-     "width": 0,
+     "width": 101,
      "height": 20
    },
    {
  ⋮
      "id": "C5Srv",
      "name": "text1_3",
      "type": "TEXT",
-     "width": 0,
+     "width": 454,
      "height": 20
    },
    {
  ⋮
      "id": "8V0iw",
      "name": "text1_4",
      "type": "TEXT",
-     "width": 0,
+     "width": 59,
      "height": 20
    },
    {
  ⋮
      "name": "row2",
      "type": "FRAME",
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "IXh0q",
      "name": "cell2_1",
      "type": "FRAME",
      "width": 160,
-     "height": 60
+     "height": 56
    },
    {
      "id": "bBwqn",
      "name": "label2",
      "type": "FRAME",
-     "width": 16,
-     "height": 36
+     "width": 67,
+     "height": 32
    },
    {
      "id": "kuVAj",
  ⋮
      "id": "f8lmB",
      "name": "Text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 51,
+     "height": 16
    },
    {
      "id": "Aq6nR",
  ⋮
      "id": "QcQDZ",
      "name": "text2_2",
      "type": "TEXT",
-     "width": 0,
+     "width": 93,
      "height": 20
    },
    {
  ⋮
      "id": "GAr4U",
      "name": "text2_3",
      "type": "TEXT",
-     "width": 0,
+     "width": 496,
      "height": 20
    },
    {
  ⋮
      "id": "2yr9Q",
      "name": "text2_4",
      "type": "TEXT",
-     "width": 0,
+     "width": 59,
      "height": 20
    },
    {
  ⋮
      "name": "row3",
      "type": "FRAME",
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "0V1hD",
      "name": "cell3_1",
      "type": "FRAME",
      "width": 160,
-     "height": 60
+     "height": 56
    },
    {
      "id": "m4d8M",
      "name": "label3",
      "type": "FRAME",
-     "width": 16,
-     "height": 36
+     "width": 67,
+     "height": 32
    },
    {
      "id": "xtD4B",
  ⋮
      "id": "4CH4H",
      "name": "Text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 51,
+     "height": 16
    },
    {
      "id": "ISiZP",
  ⋮
      "id": "89Sn8",
      "name": "text3_2",
      "type": "TEXT",
-     "width": 0,
+     "width": 118,
      "height": 20
    },
    {
  ⋮
      "id": "OlqlE",
      "name": "text3_3",
      "type": "TEXT",
-     "width": 0,
+     "width": 420,
      "height": 20
    },
    {
  ⋮
      "id": "XvQPg",
      "name": "text3_4",
      "type": "TEXT",
-     "width": 0,
+     "width": 59,
      "height": 20
    },
    {
  ⋮
      "name": "row4",
      "type": "FRAME",
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "DuO65",
      "name": "cell4_1",
      "type": "FRAME",
      "width": 160,
-     "height": 60
+     "height": 56
    },
    {
      "id": "zPJ49",
      "name": "label4",
      "type": "FRAME",
-     "width": 16,
-     "height": 36
+     "width": 109,
+     "height": 32
    },
    {
      "id": "HGqBt",
  ⋮
      "id": "VpMV3",
      "name": "Text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 93,
+     "height": 16
    },
    {
      "id": "KBNRC",
  ⋮
      "id": "UP7Sw",
      "name": "text4_2",
      "type": "TEXT",
-     "width": 0,
+     "width": 68,
      "height": 20
    },
    {
  ⋮
      "id": "iU8Zz",
      "name": "text4_3",
      "type": "TEXT",
-     "width": 0,
+     "width": 387,
      "height": 20
    },
    {
  ⋮
      "id": "WWEhL",
      "name": "text4_4",
      "type": "TEXT",
-     "width": 0,
+     "width": 9,
      "height": 20
    }
  ]
```

### find-penvars

Arguments: `find rust/parity/fixtures/pen-variables.pen --json`

at stdout $[1].width (value): expected 0, got 172

stdout:

```diff
  ⋮
      "id": "literal-text",
      "name": "text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 172,
+     "height": 31
    },
    {
      "id": "plain",
  ⋮
      "id": "plain-text",
      "name": "text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 172,
+     "height": 31
    },
    {
      "id": "dashed",
  ⋮
      "id": "dashed-text",
      "name": "text",
      "type": "TEXT",
-     "width": 0,
-     "height": 20
+     "width": 172,
+     "height": 31
    }
  ]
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

### node-pen

Arguments: `node rust/parity/fixtures/pencil_simple.pen --id tMcTy --json`

at stdout $.height (value): expected 284, got 268

stdout:

```diff
  ⋮
    "x": -342,
    "y": 300,
    "width": 1440,
-   "height": 284,
+   "height": 268,
    "visible": true,
    "locked": false,
    "opacity": 1,
  ⋮
```

### query-frame

Arguments: `query rust/parity/fixtures/pencil_simple.pen '//FRAME[@width > 300]' --json`

at stdout $[0].height (value): expected 284, got 268

stdout:

```diff
  ⋮
      "x": -342,
      "y": 300,
      "width": 1440,
-     "height": 284
+     "height": 268
    },
    {
      "id": "8vM6Y",
  ⋮
      "x": 0,
      "y": 0,
      "width": 1440,
-     "height": 284
+     "height": 268
    },
    {
      "id": "yenJQ",
  ⋮
      "x": 0,
      "y": 44,
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "gfjMN",
      "name": "cell1_3",
      "type": "FRAME",
      "x": 400,
-     "y": 8,
+     "y": 6,
      "width": 800,
      "height": 44
    },
  ⋮
      "name": "row2",
      "type": "FRAME",
      "x": 0,
-     "y": 104,
+     "y": 100,
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "op4VX",
      "name": "cell2_3",
      "type": "FRAME",
      "x": 400,
-     "y": 8,
+     "y": 6,
      "width": 800,
      "height": 44
    },
  ⋮
      "name": "row3",
      "type": "FRAME",
      "x": 0,
-     "y": 164,
+     "y": 156,
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "byVdB",
      "name": "cell3_3",
      "type": "FRAME",
      "x": 400,
-     "y": 8,
+     "y": 6,
      "width": 800,
      "height": 44
    },
  ⋮
      "name": "row4",
      "type": "FRAME",
      "x": 0,
-     "y": 224,
+     "y": 212,
      "width": 1440,
-     "height": 60
+     "height": 56
    },
    {
      "id": "aXh0R",
      "name": "cell4_3",
      "type": "FRAME",
      "x": 400,
-     "y": 8,
+     "y": 6,
      "width": 800,
      "height": 44
    }
  ⋮
```

### tool-call-render

Arguments: `tool call render rust/parity/fixtures/pencil_simple.pen --args-file -`

at status (0→1)

status:

```diff
expected exit code 0, got exit code 1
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

at stderr, line 1, column 1, char 0: expected "⟨⚠⟩ Changes were no…", got "⟨✗⟩ InvalidOp: unkn…"

stderr:

```diff
- ⚠ Changes were not saved; pass --write or --output
+ ✗ InvalidOp: unknown tool "render"
```

### tool-call-tree

Arguments: `tool call get_page_tree rust/parity/fixtures/pencil_simple.pen --args-file -`

at stdout $.children[0].h (value): expected 284, got 268

stdout:

```diff
  {
-   "page": "Step 2 Frame",
    "children": [
      {
-       "id": "tMcTy",
-       "type": "FRAME",
-       "name": "Step 2 Frame",
-       "w": 1440,
-       "h": 284,
        "children": [
          {
-           "id": "8vM6Y",
-           "type": "FRAME",
-           "name": "table",
-           "w": 1440,
-           "h": 284,
            "children": [
              {
-               "id": "yenJQ",
-               "type": "FRAME",
-               "name": "headerRow",
-               "w": 1440,
-               "h": 44,
                "children": [
                  {
-                   "id": "sqVKX",
-                   "type": "FRAME",
-                   "name": "statusHeader",
-                   "w": 160,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "lmf6z",
-                       "type": "TEXT",
                        "name": "Label",
-                       "w": 136,
-                       "h": 20,
-                       "text": "Status"
+                       "text": "Status",
+                       "type": "TEXT",
+                       "w": 136
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "sqVKX",
+                   "name": "statusHeader",
+                   "type": "FRAME",
+                   "w": 160
                  },
                  {
-                   "id": "ezfCh",
-                   "type": "FRAME",
-                   "name": "nameHeader",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "MyCud",
-                       "type": "TEXT",
                        "name": "Label",
-                       "w": 216,
-                       "h": 20,
-                       "text": "Name"
+                       "text": "Name",
+                       "type": "TEXT",
+                       "w": 216
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "ezfCh",
+                   "name": "nameHeader",
+                   "type": "FRAME",
+                   "w": 240
                  },
                  {
-                   "id": "0ldrD",
-                   "type": "FRAME",
-                   "name": "descHeader",
-                   "w": 800,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "TcZUY",
-                       "type": "TEXT",
                        "name": "Label",
-                       "w": 776,
-                       "h": 20,
-                       "text": "Description"
+                       "text": "Description",
+                       "type": "TEXT",
+                       "w": 776
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "0ldrD",
+                   "name": "descHeader",
+                   "type": "FRAME",
+                   "w": 800
                  },
                  {
-                   "id": "xZ35W",
-                   "type": "FRAME",
-                   "name": "dateHeader",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "fn6Yp",
-                       "type": "TEXT",
                        "name": "Label",
-                       "w": 216,
-                       "h": 20,
-                       "text": "Return date"
+                       "text": "Return date",
+                       "type": "TEXT",
+                       "w": 216
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "xZ35W",
+                   "name": "dateHeader",
+                   "type": "FRAME",
+                   "w": 240
                  }
-               ]
+               ],
+               "h": 44,
+               "id": "yenJQ",
+               "name": "headerRow",
+               "type": "FRAME",
+               "w": 1440
              },
              {
-               "id": "xQYgw",
-               "type": "FRAME",
-               "name": "row1",
-               "w": 1440,
-               "h": 60,
                "children": [
                  {
-                   "id": "xyh1A",
-                   "type": "FRAME",
-                   "name": "cell1_1",
-                   "w": 160,
-                   "h": 60,
                    "children": [
                      {
-                       "id": "7sf3L",
-                       "type": "FRAME",
-                       "name": "label1",
-                       "w": 16,
-                       "h": 36,
                        "children": [
                          {
-                           "id": "hQfg7",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
                            "children": [
                              {
+                               "h": 12.250665664672852,
                                "id": "bfsaA",
-                               "type": "VECTOR",
                                "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
+                               "type": "VECTOR",
+                               "w": 12.25
                              }
-                           ]
+                           ],
+                           "h": 16,
+                           "id": "hQfg7",
+                           "name": "icon-Star-2",
+                           "type": "FRAME",
+                           "w": 16
                          },
                          {
+                           "h": 16,
                            "id": "vyafU",
-                           "type": "TEXT",
                            "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "New"
+                           "text": "New",
+                           "type": "TEXT",
+                           "w": 26
                          }
-                       ]
+                       ],
+                       "h": 32,
+                       "id": "7sf3L",
+                       "name": "label1",
+                       "type": "FRAME",
+                       "w": 42
                      }
-                   ]
+                   ],
+                   "h": 56,
+                   "id": "xyh1A",
+                   "name": "cell1_1",
+                   "type": "FRAME",
+                   "w": 160
                  },
                  {
-                   "id": "KcWns",
-                   "type": "FRAME",
-                   "name": "cell1_2",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "dmRQr",
-                       "type": "TEXT",
                        "name": "text1_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Aurora Scout"
+                       "text": "Aurora Scout",
+                       "type": "TEXT",
+                       "w": 101
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "KcWns",
+                   "name": "cell1_2",
+                   "type": "FRAME",
+                   "w": 240
                  },
                  {
-                   "id": "gfjMN",
-                   "type": "FRAME",
-                   "name": "cell1_3",
-                   "w": 800,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "C5Srv",
-                       "type": "TEXT",
                        "name": "text1_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Lightweight rover ideal for high-speed reconnaissance."
+                       "text": "Lightweight rover ideal for high-speed reconnaissance.",
+                       "type": "TEXT",
+                       "w": 454
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "gfjMN",
+                   "name": "cell1_3",
+                   "type": "FRAME",
+                   "w": 800
                  },
                  {
-                   "id": "eQLRn",
-                   "type": "FRAME",
-                   "name": "cell1_4",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "8V0iw",
-                       "type": "TEXT",
                        "name": "text1_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 543"
+                       "text": "Sol 543",
+                       "type": "TEXT",
+                       "w": 59
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "eQLRn",
+                   "name": "cell1_4",
+                   "type": "FRAME",
+                   "w": 240
                  }
-               ]
+               ],
+               "h": 56,
+               "id": "xQYgw",
+               "name": "row1",
+               "type": "FRAME",
+               "w": 1440
              },
              {
-               "id": "fBU8e",
-               "type": "FRAME",
-               "name": "row2",
-               "w": 1440,
-               "h": 60,
                "children": [
                  {
-                   "id": "IXh0q",
-                   "type": "FRAME",
-                   "name": "cell2_1",
-                   "w": 160,
-                   "h": 60,
                    "children": [
                      {
-                       "id": "bBwqn",
-                       "type": "FRAME",
-                       "name": "label2",
-                       "w": 16,
-                       "h": 36,
                        "children": [
                          {
-                           "id": "kuVAj",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
                            "children": [
                              {
+                               "h": 12.250665664672852,
                                "id": "xpHWn",
-                               "type": "VECTOR",
                                "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
+                               "type": "VECTOR",
+                               "w": 12.25
                              }
-                           ]
+                           ],
+                           "h": 16,
+                           "id": "kuVAj",
+                           "name": "icon-Star-2",
+                           "type": "FRAME",
+                           "w": 16
                          },
                          {
+                           "h": 16,
                            "id": "f8lmB",
-                           "type": "TEXT",
                            "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Active"
+                           "text": "Active",
+                           "type": "TEXT",
+                           "w": 51
                          }
-                       ]
+                       ],
+                       "h": 32,
+                       "id": "bBwqn",
+                       "name": "label2",
+                       "type": "FRAME",
+                       "w": 67
                      }
-                   ]
+                   ],
+                   "h": 56,
+                   "id": "IXh0q",
+                   "name": "cell2_1",
+                   "type": "FRAME",
+                   "w": 160
                  },
                  {
-                   "id": "Aq6nR",
-                   "type": "FRAME",
-                   "name": "cell2_2",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "QcQDZ",
-                       "type": "TEXT",
                        "name": "text2_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Curiosity-X"
+                       "text": "Curiosity-X",
+                       "type": "TEXT",
+                       "w": 93
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "Aq6nR",
+                   "name": "cell2_2",
+                   "type": "FRAME",
+                   "w": 240
                  },
                  {
-                   "id": "op4VX",
-                   "type": "FRAME",
-                   "name": "cell2_3",
-                   "w": 800,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "GAr4U",
-                       "type": "TEXT",
                        "name": "text2_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Reliable all-rounder for exploration and sample collection."
+                       "text": "Reliable all-rounder for exploration and sample collection.",
+                       "type": "TEXT",
+                       "w": 496
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "op4VX",
+                   "name": "cell2_3",
+                   "type": "FRAME",
+                   "w": 800
                  },
                  {
-                   "id": "8hHaO",
-                   "type": "FRAME",
-                   "name": "cell2_4",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "2yr9Q",
-                       "type": "TEXT",
                        "name": "text2_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 527"
+                       "text": "Sol 527",
+                       "type": "TEXT",
+                       "w": 59
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "8hHaO",
+                   "name": "cell2_4",
+                   "type": "FRAME",
+                   "w": 240
                  }
-               ]
+               ],
+               "h": 56,
+               "id": "fBU8e",
+               "name": "row2",
+               "type": "FRAME",
+               "w": 1440
              },
              {
-               "id": "lCEOB",
-               "type": "FRAME",
-               "name": "row3",
-               "w": 1440,
-               "h": 60,
                "children": [
                  {
-                   "id": "0V1hD",
-                   "type": "FRAME",
-                   "name": "cell3_1",
-                   "w": 160,
-                   "h": 60,
                    "children": [
                      {
-                       "id": "m4d8M",
-                       "type": "FRAME",
-                       "name": "label3",
-                       "w": 16,
-                       "h": 36,
                        "children": [
                          {
-                           "id": "xtD4B",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
                            "children": [
                              {
+                               "h": 12.250665664672852,
                                "id": "RUy24",
-                               "type": "VECTOR",
                                "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
+                               "type": "VECTOR",
+                               "w": 12.25
                              }
-                           ]
+                           ],
+                           "h": 16,
+                           "id": "xtD4B",
+                           "name": "icon-Star-2",
+                           "type": "FRAME",
+                           "w": 16
                          },
                          {
+                           "h": 16,
                            "id": "4CH4H",
-                           "type": "TEXT",
                            "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Active"
+                           "text": "Active",
+                           "type": "TEXT",
+                           "w": 51
                          }
-                       ]
+                       ],
+                       "h": 32,
+                       "id": "m4d8M",
+                       "name": "label3",
+                       "type": "FRAME",
+                       "w": 67
                      }
-                   ]
+                   ],
+                   "h": 56,
+                   "id": "0V1hD",
+                   "name": "cell3_1",
+                   "type": "FRAME",
+                   "w": 160
                  },
                  {
-                   "id": "ISiZP",
-                   "type": "FRAME",
-                   "name": "cell3_2",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "89Sn8",
-                       "type": "TEXT",
                        "name": "text3_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Pathfinder Neo"
+                       "text": "Pathfinder Neo",
+                       "type": "TEXT",
+                       "w": 118
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "ISiZP",
+                   "name": "cell3_2",
+                   "type": "FRAME",
+                   "w": 240
                  },
                  {
-                   "id": "byVdB",
-                   "type": "FRAME",
-                   "name": "cell3_3",
-                   "w": 800,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "OlqlE",
-                       "type": "TEXT",
                        "name": "text3_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Compact model for short-range geological missions."
+                       "text": "Compact model for short-range geological missions.",
+                       "type": "TEXT",
+                       "w": 420
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "byVdB",
+                   "name": "cell3_3",
+                   "type": "FRAME",
+                   "w": 800
                  },
                  {
-                   "id": "i5v93",
-                   "type": "FRAME",
-                   "name": "cell3_4",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "XvQPg",
-                       "type": "TEXT",
                        "name": "text3_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Sol 519"
+                       "text": "Sol 519",
+                       "type": "TEXT",
+                       "w": 59
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "i5v93",
+                   "name": "cell3_4",
+                   "type": "FRAME",
+                   "w": 240
                  }
-               ]
+               ],
+               "h": 56,
+               "id": "lCEOB",
+               "name": "row3",
+               "type": "FRAME",
+               "w": 1440
              },
              {
-               "id": "vs7w0",
-               "type": "FRAME",
-               "name": "row4",
-               "w": 1440,
-               "h": 60,
                "children": [
                  {
-                   "id": "DuO65",
-                   "type": "FRAME",
-                   "name": "cell4_1",
-                   "w": 160,
-                   "h": 60,
                    "children": [
                      {
-                       "id": "zPJ49",
-                       "type": "FRAME",
-                       "name": "label4",
-                       "w": 16,
-                       "h": 36,
                        "children": [
                          {
-                           "id": "HGqBt",
-                           "type": "FRAME",
-                           "name": "icon-Star-2",
-                           "w": 16,
-                           "h": 16,
                            "children": [
                              {
+                               "h": 12.250665664672852,
                                "id": "Y9iKG",
-                               "type": "VECTOR",
                                "name": "Vector 2134",
-                               "w": 12.25,
-                               "h": 12.250665664672852
+                               "type": "VECTOR",
+                               "w": 12.25
                              }
-                           ]
+                           ],
+                           "h": 16,
+                           "id": "HGqBt",
+                           "name": "icon-Star-2",
+                           "type": "FRAME",
+                           "w": 16
                          },
                          {
+                           "h": 16,
                            "id": "VpMV3",
-                           "type": "TEXT",
                            "name": "Text",
-                           "w": 0,
-                           "h": 20,
-                           "text": "Maintenance"
+                           "text": "Maintenance",
+                           "type": "TEXT",
+                           "w": 93
                          }
-                       ]
+                       ],
+                       "h": 32,
+                       "id": "zPJ49",
+                       "name": "label4",
+                       "type": "FRAME",
+                       "w": 109
                      }
-                   ]
+                   ],
+                   "h": 56,
+                   "id": "DuO65",
+                   "name": "cell4_1",
+                   "type": "FRAME",
+                   "w": 160
                  },
                  {
-                   "id": "KBNRC",
-                   "type": "FRAME",
-                   "name": "cell4_2",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "UP7Sw",
-                       "type": "TEXT",
                        "name": "text4_2",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Spirit-9"
+                       "text": "Spirit-9",
+                       "type": "TEXT",
+                       "w": 68
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "KBNRC",
+                   "name": "cell4_2",
+                   "type": "FRAME",
+                   "w": 240
                  },
                  {
-                   "id": "aXh0R",
-                   "type": "FRAME",
-                   "name": "cell4_3",
-                   "w": 800,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "iU8Zz",
-                       "type": "TEXT",
                        "name": "text4_3",
-                       "w": 0,
-                       "h": 20,
-                       "text": "Completed mapping of Sector D-12 successfully."
+                       "text": "Completed mapping of Sector D-12 successfully.",
+                       "type": "TEXT",
+                       "w": 387
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "aXh0R",
+                   "name": "cell4_3",
+                   "type": "FRAME",
+                   "w": 800
                  },
                  {
-                   "id": "xboou",
-                   "type": "FRAME",
-                   "name": "cell4_4",
-                   "w": 240,
-                   "h": 44,
                    "children": [
                      {
+                       "h": 20,
                        "id": "WWEhL",
-                       "type": "TEXT",
                        "name": "text4_4",
-                       "w": 0,
-                       "h": 20,
-                       "text": "—"
+                       "text": "—",
+                       "type": "TEXT",
+                       "w": 9
                      }
-                   ]
+                   ],
+                   "h": 44,
+                   "id": "xboou",
+                   "name": "cell4_4",
+                   "type": "FRAME",
+                   "w": 240
                  }
-               ]
+               ],
+               "h": 56,
+               "id": "vs7w0",
+               "name": "row4",
+               "type": "FRAME",
+               "w": 1440
              }
-           ]
+           ],
+           "h": 268,
+           "id": "8vM6Y",
+           "name": "table",
+           "type": "FRAME",
+           "w": 1440
          }
-       ]
+       ],
+       "h": 268,
+       "id": "tMcTy",
+       "name": "Step 2 Frame",
+       "type": "FRAME",
+       "w": 1440
      }
-   ]
+   ],
+   "page": "Step 2 Frame"
  }
```

### tree-penbutton

Arguments: `tree rust/parity/fixtures/pencil_button.pen --json`

at stdout $[0].width (value): expected 78, got 129

stdout:

```diff
  ⋮
      "type": "COMPONENT",
      "x": 463,
      "y": 258,
-     "width": 78,
+     "width": 129,
      "height": 48,
      "children": [
        {
  ⋮
          "name": "Button",
          "type": "TEXT",
          "x": 54,
-         "y": 14,
-         "width": 0,
-         "height": 20
+         "y": 13,
+         "width": 51,
+         "height": 22
        }
      ]
    }
  ⋮
```

### tree-pensimple

Arguments: `tree rust/parity/fixtures/pencil_simple.pen --json`

at stdout $[0].height (value): expected 284, got 268

stdout:

```diff
  ⋮
      "x": -342,
      "y": 300,
      "width": 1440,
-     "height": 284,
+     "height": 268,
      "children": [
        {
          "id": "8vM6Y",
  ⋮
          "x": 0,
          "y": 0,
          "width": 1440,
-         "height": 284,
+         "height": 268,
          "children": [
            {
              "id": "yenJQ",
  ⋮
              "x": 0,
              "y": 44,
              "width": 1440,
-             "height": 60,
+             "height": 56,
              "children": [
                {
                  "id": "xyh1A",
  ⋮
                  "x": 0,
                  "y": 0,
                  "width": 160,
-                 "height": 60,
+                 "height": 56,
                  "children": [
                    {
                      "id": "7sf3L",
  ⋮
                      "type": "FRAME",
                      "x": 12,
                      "y": 12,
-                     "width": 16,
-                     "height": 36,
+                     "width": 42,
+                     "height": 32,
                      "children": [
                        {
                          "id": "hQfg7",
  ⋮
                          "type": "TEXT",
                          "x": 8,
                          "y": 8,
-                         "width": 0,
-                         "height": 20
+                         "width": 26,
+                         "height": 16
                        }
                      ]
                    }
  ⋮
                  "name": "cell1_2",
                  "type": "FRAME",
                  "x": 160,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 101,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell1_3",
                  "type": "FRAME",
                  "x": 400,
-                 "y": 8,
+                 "y": 6,
                  "width": 800,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 454,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell1_4",
                  "type": "FRAME",
                  "x": 1200,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 59,
                      "height": 20
                    }
                  ]
  ⋮
              "name": "row2",
              "type": "FRAME",
              "x": 0,
-             "y": 104,
+             "y": 100,
              "width": 1440,
-             "height": 60,
+             "height": 56,
              "children": [
                {
                  "id": "IXh0q",
  ⋮
                  "x": 0,
                  "y": 0,
                  "width": 160,
-                 "height": 60,
+                 "height": 56,
                  "children": [
                    {
                      "id": "bBwqn",
  ⋮
                      "type": "FRAME",
                      "x": 12,
                      "y": 12,
-                     "width": 16,
-                     "height": 36,
+                     "width": 67,
+                     "height": 32,
                      "children": [
                        {
                          "id": "kuVAj",
  ⋮
                          "type": "TEXT",
                          "x": 8,
                          "y": 8,
-                         "width": 0,
-                         "height": 20
+                         "width": 51,
+                         "height": 16
                        }
                      ]
                    }
  ⋮
                  "name": "cell2_2",
                  "type": "FRAME",
                  "x": 160,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 93,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell2_3",
                  "type": "FRAME",
                  "x": 400,
-                 "y": 8,
+                 "y": 6,
                  "width": 800,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 496,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell2_4",
                  "type": "FRAME",
                  "x": 1200,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 59,
                      "height": 20
                    }
                  ]
  ⋮
              "name": "row3",
              "type": "FRAME",
              "x": 0,
-             "y": 164,
+             "y": 156,
              "width": 1440,
-             "height": 60,
+             "height": 56,
              "children": [
                {
                  "id": "0V1hD",
  ⋮
                  "x": 0,
                  "y": 0,
                  "width": 160,
-                 "height": 60,
+                 "height": 56,
                  "children": [
                    {
                      "id": "m4d8M",
  ⋮
                      "type": "FRAME",
                      "x": 12,
                      "y": 12,
-                     "width": 16,
-                     "height": 36,
+                     "width": 67,
+                     "height": 32,
                      "children": [
                        {
                          "id": "xtD4B",
  ⋮
                          "type": "TEXT",
                          "x": 8,
                          "y": 8,
-                         "width": 0,
-                         "height": 20
+                         "width": 51,
+                         "height": 16
                        }
                      ]
                    }
  ⋮
                  "name": "cell3_2",
                  "type": "FRAME",
                  "x": 160,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 118,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell3_3",
                  "type": "FRAME",
                  "x": 400,
-                 "y": 8,
+                 "y": 6,
                  "width": 800,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 420,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell3_4",
                  "type": "FRAME",
                  "x": 1200,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 59,
                      "height": 20
                    }
                  ]
  ⋮
              "name": "row4",
              "type": "FRAME",
              "x": 0,
-             "y": 224,
+             "y": 212,
              "width": 1440,
-             "height": 60,
+             "height": 56,
              "children": [
                {
                  "id": "DuO65",
  ⋮
                  "x": 0,
                  "y": 0,
                  "width": 160,
-                 "height": 60,
+                 "height": 56,
                  "children": [
                    {
                      "id": "zPJ49",
  ⋮
                      "type": "FRAME",
                      "x": 12,
                      "y": 12,
-                     "width": 16,
-                     "height": 36,
+                     "width": 109,
+                     "height": 32,
                      "children": [
                        {
                          "id": "HGqBt",
  ⋮
                          "type": "TEXT",
                          "x": 8,
                          "y": 8,
-                         "width": 0,
-                         "height": 20
+                         "width": 93,
+                         "height": 16
                        }
                      ]
                    }
  ⋮
                  "name": "cell4_2",
                  "type": "FRAME",
                  "x": 160,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 68,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell4_3",
                  "type": "FRAME",
                  "x": 400,
-                 "y": 8,
+                 "y": 6,
                  "width": 800,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 387,
                      "height": 20
                    }
                  ]
  ⋮
                  "name": "cell4_4",
                  "type": "FRAME",
                  "x": 1200,
-                 "y": 8,
+                 "y": 6,
                  "width": 240,
                  "height": 44,
                  "children": [
  ⋮
                      "type": "TEXT",
                      "x": 12,
                      "y": 12,
-                     "width": 0,
+                     "width": 9,
                      "height": 20
                    }
                  ]
  ⋮
```

### tree-penvars

Arguments: `tree rust/parity/fixtures/pen-variables.pen --json`

at stdout $[0].children[0].width (value): expected 0, got 172

stdout:

```diff
  ⋮
          "type": "TEXT",
          "x": 0,
          "y": 0,
-         "width": 0,
-         "height": 20
+         "width": 172,
+         "height": 31
        }
      ]
    },
  ⋮
          "type": "TEXT",
          "x": 0,
          "y": 0,
-         "width": 0,
-         "height": 20
+         "width": 172,
+         "height": 31
        }
      ]
    },
  ⋮
          "type": "TEXT",
          "x": 0,
          "y": 0,
-         "width": 0,
-         "height": 20
+         "width": 172,
+         "height": 31
        }
      ]
    }
  ⋮
```
