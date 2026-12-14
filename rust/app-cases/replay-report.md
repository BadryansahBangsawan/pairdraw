# App replay

Build: `sh rust/parity/cli-canon.sh sh rust/parity/cli-rust.sh`

Passed: 685/704

Fallback rate: 0.0% (0/704 cases answered by the original)

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 4 | `49c088c6` | `stdout` | lines missing |
| 4 | `5b873203` | `stdout $[].height` | value |
| 3 | `a5209fc3` | `stderr` | text |
| 3 | `16313d5a` | `stdout $[].width` | value |
| 2 | `71dd031a` | `status` | 2→70 |
| 2 | `160c08c3` | `file pairdraw-report/report.json` | not written |
| 2 | `c7e37d6d` | `file pairdraw-report/report.md` | not written |
| 2 | `4892d381` | `stdout` | text |
| 1 | `80d645dc` | `stdout $.clusters[].nodes[].height` | value |
| 1 | `f00c96da` | `file out/simple.fig` | text |
| 1 | `e43727c8` | `file out/pensimple-svg.svg` | text |
| 1 | `d2062a70` | `file out/changelog.fig` | text |
| 1 | `501b002f` | `file out/prose.fig` | text |
| 1 | `ff46f175` | `status` | 0→70 |
| 1 | `dae662bd` | `stderr` | lines added |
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

at stdout, line 1, column 34, char 33: expected "…out/simple.fig (⟨5⟩8.7 KB)", got "…out/simple.fig (⟨4⟩1.6 KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/simple.fig (58.7 KB)
- ✓ Target: whole document
+ ✓ Exported [CWD]/out/simple.fig (41.6 KB)
+ ✓ Target: first page
```

at file out/simple.fig, line 2, column 21, char 22: expected "…gKiwiVersion\": S⟨2⟩0S2,", got "…gKiwiVersion\": S⟨1⟩0S1,"

file out/simple.fig:

```diff
  {
-  "figKiwiVersion": S20S2,
-  "kind": "design",
-  "meta": {
-   "client_meta": {
-    "background_color": {
-     "r": 0.9599999785423279,
-     "g": 0.9599999785423279,
-     "b": 0.9599999785423279,
-     "a": S2
-    },
-    "thumbnail_size": {
-     "width": 5S22,
-     "height": S20S2
-    },
-    "render_coordinates": {
-     "x": -342.4820S23977S2605,
-     "y": 300,
-     "width": S2440,
-     "height": 284
-    }
-   },
-   "file_name": "simple",
-   "developer_related_links": []
-  },
-  "nodeChanges": [
-   {
-    "guid": {
-     "sessionID": 0,
-     "localID": 0
-    },
-    "phase": "CREATED",
-    "type": "DOCUMENT",
-    "name": "Document",
-    "visible": true,
-    "opacity": S2,
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "MITER",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "\"SS2:S2\"",
-      "key": "documentId"
-     }
-    ],
-    "documentColorProfile": "SRGB"
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 20
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 0
-     },
-     "position": "!"
-    },
-    "type": "CANVAS",
-    "name": "Step 2 Frame",
-    "visible": true,
-    "opacity": S2,
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "backgroundOpacity": S2,
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "MITER",
-    "backgroundColor": {
-     "r": 0.9599999785423279,
-     "g": 0.9599999785423279,
-     "b": 0.9599999785423279,
-     "a": S2
-    },
-    "backgroundEnabled": true,
-    "pageType": "DESIGN"
-   },
-   {
-    "guid": {
-     "sessionID": 0,
-     "localID": 2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 0
-     },
-     "position": "P"
-    },
-    "type": "CANVAS",
-    "name": "Internal Only Canvas",
-    "visible": true,
-    "opacity": S2,
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "MITER",
-    "internalOnly": true,
-    "pageType": "DESIGN"
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 5
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "!"
-    },
-    "type": "VARIABLE_SET",
-    "name": "Mode",
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetModes": [
-     {
-      "id": {
-       "sessionID": SS2,
-       "localID": 3
-      },
-      "name": "Light",
-      "sortPosition": "!"
-     },
-     {
-      "id": {
-       "sessionID": SS2,
-       "localID": 4
-      },
-      "name": "Dark",
-      "sortPosition": "\""
-     }
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 6
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "\""
-    },
-    "type": "VARIABLE",
-    "name": "--background",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.9490S296S2088S28054,
-          "g": 0.95294S2S2792755S227,
-          "b": 0.94S2S2764740943909,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.066666670S24360428,
-          "g": 0.066666670S24360428,
-          "b": 0.066666670S24360428,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 7
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "#"
-    },
-    "type": "VARIABLE",
-    "name": "--border",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.79607844352722S27,
-          "g": 0.8000000S2S2920929,
-          "b": 0.788235306739807S2,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.S280392S26S20S2S269586,
-          "g": 0.S280392S26S20S2S269586,
-          "b": 0.S280392S26S20S2S269586,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 8
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "$"
-    },
-    "type": "VARIABLE",
-    "name": "--radius-none",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "FLOAT",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "floatValue": 0
-        },
-        "dataType": "FLOAT",
-        "resolvedDataType": "FLOAT"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "floatValue": 0
-        },
-        "dataType": "FLOAT",
-        "resolvedDataType": "FLOAT"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": 9
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "%"
-    },
-    "type": "VARIABLE",
-    "name": "--muted-foreground",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.4000000059604645,
-          "g": 0.4000000059604645,
-          "b": 0.4000000059604645,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.72S25686440467834,
-          "g": 0.7254902S224404907,
-          "b": 0.7S237255072593689,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S20
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "&"
-    },
-    "type": "VARIABLE",
-    "name": "--font-primary",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "STRING",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "textValue": "JetBrains Mono"
-        },
-        "dataType": "STRING",
-        "resolvedDataType": "STRING"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "textValue": "JetBrains Mono"
-        },
-        "dataType": "STRING",
-        "resolvedDataType": "STRING"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S2S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "'"
-    },
-    "type": "VARIABLE",
-    "name": "--color-success",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.8745098S2S240S23672,
-          "g": 0.90S2960790S2573S28S2,
-          "b": 0.882352948S28878S27,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.S23333334028720856,
-          "g": 0.S2607843S29043S25948,
-          "b": 0.S24S2S276477074623S2,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S22
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "("
-    },
-    "type": "VARIABLE",
-    "name": "--radius-pill",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "FLOAT",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "floatValue": 999
-        },
-        "dataType": "FLOAT",
-        "resolvedDataType": "FLOAT"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "floatValue": 999
-        },
-        "dataType": "FLOAT",
-        "resolvedDataType": "FLOAT"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S23
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": ")"
-    },
-    "type": "VARIABLE",
-    "name": "--color-success-foreground",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0,
-          "g": 0.30S2960796S2S277826,
-          "b": 0.S20S296078568696976,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.7S237255072593689,
-          "g": S2,
-          "b": 0.807843S2487083435,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S24
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "*"
-    },
-    "type": "VARIABLE",
-    "name": "--foreground",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.066666670S24360428,
-          "g": 0.066666670S24360428,
-          "b": 0.066666670S24360428,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": S2,
-          "g": S2,
-          "b": S2,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S25
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "+"
-    },
-    "type": "VARIABLE",
-    "name": "--font-secondary",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "STRING",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "textValue": "Geist"
-        },
-        "dataType": "STRING",
-        "resolvedDataType": "STRING"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "textValue": "Geist"
-        },
-        "dataType": "STRING",
-        "resolvedDataType": "STRING"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S26
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": ","
-    },
-    "type": "VARIABLE",
-    "name": "--color-warning",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.9S237254953384399,
-          "g": 0.890S296084976S2963,
-          "b": 0.8470588326454S263,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.S2607843S29043S25948,
-          "g": 0.S2098039224743843S2,
-          "b": 0.05882352963089943,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S27
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "-"
-    },
-    "type": "VARIABLE",
-    "name": "--color-warning-foreground",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.50S29608S23999S276,
-          "g": 0.25882354378700256,
-          "b": 0,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": S2,
-          "g": 0.5S27647087574005S2,
-          "b": 0,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S28
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "."
-    },
-    "type": "VARIABLE",
-    "name": "--secondary",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.90588235855S20254,
-          "g": 0.9098039269447327,
-          "b": 0.89803922S27636S208,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.S280392S26S20S2S269586,
-          "g": 0.S280392S26S20S2S269586,
-          "b": 0.S280392S26S20S2S269586,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": SS2,
-     "localID": S29
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": 0,
-      "localID": 2
-     },
-     "position": "/"
-    },
-    "type": "VARIABLE",
-    "name": "--secondary-foreground",
-    "isPublishable": true,
-    "strokeAlign": "CENTER",
-    "strokeJoin": "BEVEL",
-    "variableSetID": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 5
-     }
-    },
-    "variableResolvedType": "COLOR",
-    "variableDataValues": {
-     "entries": [
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 3
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": 0.066666670S24360428,
-          "g": 0.066666670S24360428,
-          "b": 0.066666670S24360428,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      },
-      {
-       "modeID": {
-        "sessionID": SS2,
-        "localID": 4
-       },
-       "variableData": {
-        "value": {
-         "colorValue": {
-          "r": S2,
-          "g": S2,
-          "b": S2,
-          "a": S2
-         }
-        },
-        "dataType": "COLOR",
-        "resolvedDataType": "COLOR"
-       }
-      }
-     ]
-    },
-    "variableScopes": [
-     "ALL_SCOPES"
-    ]
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 3
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": SS2,
-      "localID": 20
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "Step 2 Frame",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 284
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": -342.482025S2464844,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 300
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "VERTICAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "MIN",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": false,
-    "stackCounterSizing": "FIXED",
-    "variableModeBySetMap": {
-     "entries": [
-      {
-       "variableSetID": {
-        "guid": {
-         "sessionID": SS2,
-         "localID": 5
-        }
-       },
-       "variableModeID": {
-        "sessionID": SS2,
-        "localID": 4
-       }
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 4
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 3
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "table",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 284
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.066666670S24360428,
-       "g": 0.066666670S24360428,
-       "b": 0.066666670S24360428,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 6
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "stackMode": "VERTICAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:6\",\"strokes/0/color\":\"SS2:7\",\"cornerRadius\":\"SS2:8\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "FIXED",
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": 8
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": 8
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 5
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "headerRow",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "borderTopWeight": 0,
-    "borderBottomWeight": S2,
-    "borderLeftWeight": 0,
-    "borderRightWeight": 0,
-    "borderStrokeWeightsIndependent": true,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:7\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 6
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 5
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "statusHeader",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S260,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 7
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 6
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "Label",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.42857S246263S22256,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Status",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": S236,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "width": 4S2.74000S26784668,
-       "lineY": 0,
-       "lineHeight": 20,
-       "lineAscent": S25.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": 6
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 8.98242S2875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.33203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S23.630859375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 2S2.492S2875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 26.072265625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 34.3505859375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.98242S2875,
-      S23.630859375,
-      2S2.492S2875,
-      26.072265625,
-      34.3505859375
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S236,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.72S25686440467834,
-       "g": 0.7254902S224404907,
-       "b": 0.7S237255072593689,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 9
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "stackChildPrimaryGrow": S2,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:9\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 8
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 5
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "nameHeader",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S260,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 9
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 8
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "Label",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.42857S246263S22256,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Name",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 2S26,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "width": 38.83000S283S205469,
-       "lineY": 0,
-       "lineHeight": 20,
-       "lineAscent": S25.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": 4
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 5,
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.7534S2796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S20.54785S25625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": S28.409S2796875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 30.67285S25625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.54785S25625,
-      S28.409S2796875,
-      30.67285S25625
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 2S26,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.72S25686440467834,
-       "g": 0.7254902S224404907,
-       "b": 0.7S237255072593689,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 9
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "stackChildPrimaryGrow": S2,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:9\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S20
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 5
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "descHeader",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 800,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 400,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackChildPrimaryGrow": S2,
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S2S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S20
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "Label",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.42857S246263S22256,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Description",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 776,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "width": 75.660003662S20938,
-       "lineY": 0,
-       "lineHeight": 20,
-       "lineAscent": S25.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": S2S2
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 8,
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.72S26796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S20.S2035S25625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": S28.265625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 25.6552734375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 33.6533203S225,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.38623046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 39.060546875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 42.45S2S27S2875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 5S2.0234375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 55.6035S25625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 58.994S240625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 67.38867S2875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.S2035S25625,
-      S28.265625,
-      25.6552734375,
-      33.6533203S225,
-      39.060546875,
-      42.45S2S27S2875,
-      5S2.0234375,
-      55.6035S25625,
-      58.994S240625,
-      67.38867S2875
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 776,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.72S25686440467834,
-       "g": 0.7254902S224404907,
-       "b": 0.7S237255072593689,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 9
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "stackChildPrimaryGrow": S2,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:9\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S22
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 5
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "dateHeader",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2200,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S23
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S22
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "Label",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.42857S246263S22256,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Return date",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 2S26,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "width": 76.55999755859375,
-       "lineY": 0,
-       "lineHeight": 20,
-       "lineAscent": S25.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": S2S2
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": S25,
-       "position": {
-        "x": 0,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.62890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 8.8046875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S26.966796875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 2S2.546875,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 29.825S2953S225,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.39208984375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 35.3S24453S225,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 43.5859375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 47.5234375,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 56.095703S225,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 63.95703S225,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.3S273828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 68.400390625,
-        "y": S25.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.8046875,
-      S26.966796875,
-      2S2.546875,
-      29.825S2953S225,
-      35.3S24453S225,
-      43.5859375,
-      47.5234375,
-      56.095703S225,
-      63.95703S225,
-      68.400390625
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 2S26,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.72S25686440467834,
-       "g": 0.7254902S224404907,
-       "b": 0.7S237255072593689,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 9
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "stackChildPrimaryGrow": S2,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:9\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S24
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "rowS2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 44
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "borderTopWeight": 0,
-    "borderBottomWeight": S2,
-    "borderLeftWeight": 0,
-    "borderRightWeight": 0,
-    "borderStrokeWeightsIndependent": true,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:7\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S25
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S24
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "cellS2_S2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S260,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S26
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S25
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "labelS2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": 36
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "cornerRadius": 999,
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S23333334028720856,
-       "g": 0.S2607843S29043S25948,
-       "b": 0.S24S2S276477074623S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S2S2
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 4,
-    "stackHorizontalPadding": 8,
-    "stackVerticalPadding": 8,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "CENTER",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 8,
-    "stackPaddingBottom": 8,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S2S2\",\"cornerRadius\":\"SS2:S22\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S27
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S26
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "icon-Star-2",
-    "visible": false,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": S26
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": false,
-      "blendMode": "NORMAL"
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": false
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S28
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S27
-     },
-     "position": "!"
-    },
-    "type": "VECTOR",
-    "name": "Vector 2S234",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S22.25,
-     "y": S22.250665664672852
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2.87565S200S29302368,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S2.89599609375
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.7S237255072593689,
-       "g": S2,
-       "b": 0.807843S2487083435,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S23
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:S23\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "vectorData": {
-     "vectorNetworkBlob": S28,
-     "normalizedSize": {
-      "x": S22.25,
-      "y": S22.250665664672852
-     }
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": S29
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S26
-     },
-     "position": "\""
-    },
-    "type": "TEXT",
-    "name": "Text",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.S242857S2939468384,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "New",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "width": 29.9099998474S22S2S2,
-       "lineY": 0,
-       "lineHeight": S26,
-       "lineAscent": S23.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": 3
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 5,
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.7534S2796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S20.54785S25625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.56494S240625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S29,
-       "position": {
-        "x": S28.45703S225,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.8S28359375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.54785S25625,
-      S28.45703S225
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 8,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.7S237255072593689,
-       "g": S2,
-       "b": 0.807843S2487083435,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S23
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S23\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 20
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S24
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "cellS2_2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S260,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 2S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 20
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "textS2_2",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "Geist",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Aurora Scout",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 86.669998S2689453S2,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": S22
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 20,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.68994S240625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 9.659S2796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S27.9375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.35986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 22.9755859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 3S2.370S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 36.640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 44.50S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 48.439453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 57.42S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 65.4S2992S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 73.8S24453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 82.0927734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "Geist",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      9.659S2796875,
-      S27.9375,
-      22.9755859375,
-      3S2.370S2S27S2875,
-      36.640625,
-      44.50S2953S225,
-      48.439453S225,
-      57.42S2875,
-      65.4S2992S2875,
-      73.8S24453S225,
-      82.0927734375
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S25\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 22
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S24
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "cellS2_3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 800,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 400,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackChildPrimaryGrow": S2,
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 23
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 22
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "textS2_3",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "Geist",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Lightweight rover ideal for high-speed reconnaissance.",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 365.30999755859375,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 54
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 2S2,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.5654296875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 7.9S260S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": S2S2.306640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": S29.892578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 28.S2708984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.34S2796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S29,
-       "position": {
-        "x": 32.9560546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.80029296875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 44.S260S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 52.322265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": 55.7S22890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": 64.298828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 72.577S2484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 77.S2572265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 8S2.0947265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S22,
-       "advance": 0.35986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 86.S2328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S23,
-       "advance": 0.580078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 24,
-       "position": {
-        "x": 94.25390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S24,
-       "advance": 0.54248046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S20S2.8486328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S25,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S2S20.0S20742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S26,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S2S25.28S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S27,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": S2S29.2S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S28,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": S222.609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S29,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S23S2.S28S2640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 20,
-       "advance": 0.5927734375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S239.48046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S247.34S2796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 22,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S250.73242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 23,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": S254.66992S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 24,
-       "advance": 0.3408203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S259.44S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 25,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S267.8359375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 26,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S273.S2064453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 27,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": S277.0439453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 28,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": S285.322265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 29,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": S288.7S22890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 30,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": S297.298828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3S2,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 27,
-       "position": {
-        "x": 205.577S2484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 32,
-       "advance": 0.4599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 2S22.0S2660S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 33,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 2S29.40625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 34,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 227.9785S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 35,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 236.S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 36,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 244.302734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 37,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 252.875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 38,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 256.8S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 39,
-       "advance": 0.35986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 26S2.8505859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 40,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 270.0S226953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4S2,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 278.0S20742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 42,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 286.4052734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 43,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 294.6767578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 44,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 302.948242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 45,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 3S20.8095703S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 46,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 3S24.200S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 47,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 32S2.58984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 48,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 328.979492S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 49,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 336.8408203S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 50,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 345.S2S223046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5S2,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 353.S2S2035S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 52,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 28,
-       "position": {
-        "x": 36S2.2724609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 53,
-       "advance": 0.2880859375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "Geist",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      7.9S260S25625,
-      S2S2.306640625,
-      S29.892578S225,
-      28.S2708984375,
-      32.9560546875,
-      44.S260S25625,
-      52.322265625,
-      55.7S22890625,
-      64.298828S225,
-      72.577S2484375,
-      77.S2572265625,
-      8S2.0947265625,
-      86.S2328S225,
-      94.25390625,
-      S20S2.8486328S225,
-      S2S20.0S20742S2875,
-      S2S25.28S225,
-      S2S29.2S2875,
-      S222.609375,
-      S23S2.S28S2640625,
-      S239.48046875,
-      S247.34S2796875,
-      S250.73242S2875,
-      S254.66992S2875,
-      S259.44S240625,
-      S267.8359375,
-      S273.S2064453S225,
-      S277.0439453S225,
-      S285.322265625,
-      S288.7S22890625,
-      S297.298828S225,
-      205.577S2484375,
-      2S22.0S2660S25625,
-      2S29.40625,
-      227.9785S25625,
-      236.S240625,
-      244.302734375,
-      252.875,
-      256.8S225,
-      26S2.8505859375,
-      270.0S226953S225,
-      278.0S20742S2875,
-      286.4052734375,
-      294.6767578S225,
-      302.948242S2875,
-      3S20.8095703S225,
-      3S24.200S2953S225,
-      32S2.58984375,
-      328.979492S2875,
-      336.8408203S225,
-      345.S2S223046875,
-      353.S2S2035S25625,
-      36S2.2724609375
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S25\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 24
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": S24
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "cellS2_4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2200,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 25
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 24
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "textS2_4",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "Geist",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Sol 543",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 50.70000076293945,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 7
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 8.98242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S27.376953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 20.767578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 29,
-       "position": {
-        "x": 24.705078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.59326S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 30,
-       "position": {
-        "x": 33.0S20742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.64599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3S2,
-       "position": {
-        "x": 42.0546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.6S2767578S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "Geist",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.98242S2875,
-      S27.376953S225,
-      20.767578S225,
-      24.705078S225,
-      33.0S20742S2875,
-      42.0546875
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S25\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S25
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 26
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "row2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S204
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "borderTopWeight": 0,
-    "borderBottomWeight": S2,
-    "borderLeftWeight": 0,
-    "borderRightWeight": 0,
-    "borderStrokeWeightsIndependent": true,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:7\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 27
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 26
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "cell2_S2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S260,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 28
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 27
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "label2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": 36
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "cornerRadius": 999,
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S2607843S29043S25948,
-       "g": 0.S2098039224743843S2,
-       "b": 0.05882352963089943,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S26
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 4,
-    "stackHorizontalPadding": 8,
-    "stackVerticalPadding": 8,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "CENTER",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 8,
-    "stackPaddingBottom": 8,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S26\",\"cornerRadius\":\"SS2:S22\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 29
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 28
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "icon-Star-2",
-    "visible": false,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": S26
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": false,
-      "blendMode": "NORMAL"
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": false
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 30
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 29
-     },
-     "position": "!"
-    },
-    "type": "VECTOR",
-    "name": "Vector 2S234",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S22.25,
-     "y": S22.250665664672852
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2.87565S200S29302368,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S2.89599609375
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": 0.5S27647087574005S2,
-       "b": 0,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S27
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:S27\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "vectorData": {
-     "vectorNetworkBlob": 32,
-     "normalizedSize": {
-      "x": S22.25,
-      "y": S22.250665664672852
-     }
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 3S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 28
-     },
-     "position": "\""
-    },
-    "type": "TEXT",
-    "name": "Text",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.S242857S2939468384,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Active",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "width": 4S2.38000S2068S2S25234,
-       "lineY": 0,
-       "lineHeight": S26,
-       "lineAscent": S23.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": 6
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 20,
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.68994S240625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 9.659S2796875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S27.6572265625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 22.2373046875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 24,
-       "position": {
-        "x": 25.6279296875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.54248046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 33.22265625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      9.659S2796875,
-      S27.6572265625,
-      22.2373046875,
-      25.6279296875,
-      33.22265625
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 8,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": 0.5S27647087574005S2,
-       "b": 0,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S27
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S27\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 32
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 26
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "cell2_2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S260,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 33
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 32
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text2_2",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Curiosity-X",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 74.S260003662S20938,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": S2S2
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 33,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.73046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": S20.2265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S28.5048828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.38623046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 23.9S22S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 27.302734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 35.697265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 43.0869S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 46.4775390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.3466796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 34,
-       "position": {
-        "x": 5S2.33S20546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.5224609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 27,
-       "position": {
-        "x": 58.6455078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.42578S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 35,
-       "position": {
-        "x": 64.6064453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.682S22890625,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.2265625,
-      S28.5048828S225,
-      23.9S22S209375,
-      27.302734375,
-      35.697265625,
-      43.0869S240625,
-      46.4775390625,
-      5S2.33S20546875,
-      58.6455078S225,
-      64.6064453S225
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 34
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 26
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "cell2_3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 800,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 400,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackChildPrimaryGrow": S2,
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 35
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 34
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text2_3",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Reliable all-rounder for exploration and sample collection.",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 380.8299865722656,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 59
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": S25,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.62890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 8.8046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S26.966796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 20.35742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 23.748046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 36,
-       "position": {
-        "x": 3S2.609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 40.S28S2640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 43.572265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 5S2.734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 55.67S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 63.533203S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 66.923828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 27,
-       "position": {
-        "x": 70.3S24453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S22,
-       "advance": 0.4599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 76.75390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S23,
-       "advance": 0.35986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 8S2.79S2992S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S24,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 90.S2865234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S25,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 98.46484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S26,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": S206.736328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S27,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S2S25.30859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S28,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S223.470703S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S29,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S228.74S22S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 20,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": S232.6787S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2S2,
-       "advance": 0.3408203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S237.450S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 22,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S245.8447265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 23,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S25S2.S2S25234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 24,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S255.052734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 25,
-       "advance": 0.560546875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 37,
-       "position": {
-        "x": S262.900390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 26,
-       "advance": 0.5458984375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": S270.54296875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 27,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S279.S2S25234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 28,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S282.505859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 29,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S290.900390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 30,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S296.S2708984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 204.0322265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 32,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 208.6S223046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 33,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 2S22.0029296875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 34,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 220.3974609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 35,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 228.6689453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 36,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 232.6064453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 37,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 240.4677734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 38,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 248.7392578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 39,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 257.3S2S25234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 40,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 26S2.2490234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4S2,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 268.63867S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 42,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": 276.5,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 43,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 288.76367S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 44,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 297.3359375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 45,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 300.7265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 46,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 308.88867S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 47,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 3S22.826S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 48,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 320.8242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 49,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 329.2S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 50,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 332.609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5S2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 336,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 52,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 344.S262S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 53,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 352.S260S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 54,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 356.740234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 55,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 360.S230859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 56,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 368.525390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 57,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 28,
-       "position": {
-        "x": 376.796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 58,
-       "advance": 0.2880859375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.8046875,
-      S26.966796875,
-      20.35742S2875,
-      23.748046875,
-      3S2.609375,
-      40.S28S2640625,
-      43.572265625,
-      5S2.734375,
-      55.67S2875,
-      63.533203S225,
-      66.923828S225,
-      70.3S24453S225,
-      76.75390625,
-      8S2.79S2992S2875,
-      90.S2865234375,
-      98.46484375,
-      S206.736328S225,
-      S2S25.30859375,
-      S223.470703S225,
-      S228.74S22S209375,
-      S232.6787S209375,
-      S237.450S2953S225,
-      S245.8447265625,
-      S25S2.S2S25234375,
-      S255.052734375,
-      S262.900390625,
-      S270.54296875,
-      S279.S2S25234375,
-      S282.505859375,
-      S290.900390625,
-      S296.S2708984375,
-      204.0322265625,
-      208.6S223046875,
-      2S22.0029296875,
-      220.3974609375,
-      228.6689453S225,
-      232.6064453S225,
-      240.4677734375,
-      248.7392578S225,
-      257.3S2S25234375,
-      26S2.2490234375,
-      268.63867S2875,
-      276.5,
-      288.76367S2875,
-      297.3359375,
-      300.7265625,
-      308.88867S2875,
-      3S22.826S27S2875,
-      320.8242S2875,
-      329.2S2875,
-      332.609375,
-      336,
-      344.S262S209375,
-      352.S260S25625,
-      356.740234375,
-      360.S230859375,
-      368.525390625,
-      376.796875
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 36
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 26
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "cell2_4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2200,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 37
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 36
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text2_4",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Sol 527",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 49.47000S2220703S225,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 7
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 8.98242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S27.376953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 20.767578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 29,
-       "position": {
-        "x": 24.705078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.59326S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 38,
-       "position": {
-        "x": 33.0S20742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.60986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 39,
-       "position": {
-        "x": 4S2.548828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.5659S2796875,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.98242S2875,
-      S27.376953S225,
-      20.767578S225,
-      24.705078S225,
-      33.0S20742S2875,
-      4S2.548828S225
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 38
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "row3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S264
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "borderTopWeight": 0,
-    "borderBottomWeight": S2,
-    "borderLeftWeight": 0,
-    "borderRightWeight": 0,
-    "borderStrokeWeightsIndependent": true,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:7\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 39
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 38
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "cell3_S2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S260,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 40
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 39
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "label3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": 36
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "cornerRadius": 999,
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S2607843S29043S25948,
-       "g": 0.S2098039224743843S2,
-       "b": 0.05882352963089943,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S26
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 4,
-    "stackHorizontalPadding": 8,
-    "stackVerticalPadding": 8,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "CENTER",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 8,
-    "stackPaddingBottom": 8,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S26\",\"cornerRadius\":\"SS2:S22\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 4S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 40
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "icon-Star-2",
-    "visible": false,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": S26
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": false,
-      "blendMode": "NORMAL"
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": false
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 42
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4S2
-     },
-     "position": "!"
-    },
-    "type": "VECTOR",
-    "name": "Vector 2S234",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S22.25,
-     "y": S22.250665664672852
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2.87565S200S29302368,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S2.89599609375
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": 0.5S27647087574005S2,
-       "b": 0,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S27
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:S27\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "vectorData": {
-     "vectorNetworkBlob": 40,
-     "normalizedSize": {
-      "x": S22.25,
-      "y": S22.250665664672852
-     }
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 43
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 40
-     },
-     "position": "\""
-    },
-    "type": "TEXT",
-    "name": "Text",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.S242857S2939468384,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Active",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "width": 4S2.38000S2068S2S25234,
-       "lineY": 0,
-       "lineHeight": S26,
-       "lineAscent": S23.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": 6
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 20,
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.68994S240625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 9.659S2796875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S27.6572265625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 22.2373046875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 24,
-       "position": {
-        "x": 25.6279296875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.54248046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 33.22265625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      9.659S2796875,
-      S27.6572265625,
-      22.2373046875,
-      25.6279296875,
-      33.22265625
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 8,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": 0.5S27647087574005S2,
-       "b": 0,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S27
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S27\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 44
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 38
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "cell3_2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S260,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 45
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 44
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text3_2",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Pathfinder Neo",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 99.55000305S27578S2,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": S24
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 4S2,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.63867S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 8.94S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S26.802734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": 2S2.3828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": 29.66S2S2328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.370S2S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 34.8427734375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 38.2333984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 46.5048828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 55.077S2484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 63.2392578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 68.509765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 5,
-       "position": {
-        "x": 72.447265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.7534S2796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 82.995S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S22,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 9S2.S2572265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S23,
-       "advance": 0.599609375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.94S240625,
-      S26.802734375,
-      2S2.3828S225,
-      29.66S2S2328S225,
-      34.8427734375,
-      38.2333984375,
-      46.5048828S225,
-      55.077S2484375,
-      63.2392578S225,
-      68.509765625,
-      72.447265625,
-      82.995S2S27S2875,
-      9S2.S2572265625
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 46
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 38
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "cell3_3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 800,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 400,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackChildPrimaryGrow": S2,
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 47
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 46
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text3_3",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Compact model for short-range geological missions.",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 347.5899963378906,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 50
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 33,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.73046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S20.2265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": S28.62S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 30.884765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.6220703S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 39.59375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 47.455078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 55.453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.327S2484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 60.033203S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": 63.970703S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 76.234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 84.62890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 93.20S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S20S2.36328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S22,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S204.75390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S23,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": S208.69S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S24,
-       "advance": 0.3408203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S2S23.462890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S25,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S22S2.85742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S26,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S227.S2279296875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S27,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": S23S2.0654296875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S28,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 23,
-       "position": {
-        "x": S238.455078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S29,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S246.7333984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 20,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S255.S2279296875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2S2,
-       "advance": 0.39208984375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S260.6S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 22,
-       "advance": 0.3076S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 27,
-       "position": {
-        "x": S264.923828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 23,
-       "advance": 0.4599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S27S2.36328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 24,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S276.6337890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 25,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": S284.495S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 26,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": S292.76660S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 27,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 20S2.3525390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 28,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 209.5S246484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 29,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": 2S23.452S2484375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 30,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 222.0380859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3S2,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 230.200S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 32,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 238.5947265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 33,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 24S2.98535S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 34,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": 250.3798828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 35,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 258.9658203S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 36,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 262.3564453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 37,
-       "advance": 0.58S20546875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 270.49S22S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 38,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 278.3525390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 39,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 28S2.743S2640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 40,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": 285.6806640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4S2,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 297.9443359375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 42,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 30S2.3349609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 43,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 308.724609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 44,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 3S26.S2S242578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 45,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 3S29.5048828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 46,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 327.8994S240625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 47,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 336.S2708984375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 48,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 28,
-       "position": {
-        "x": 343.560546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 49,
-       "advance": 0.2880859375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.2265625,
-      S28.62S209375,
-      30.884765625,
-      39.59375,
-      47.455078S225,
-      55.453S225,
-      60.033203S225,
-      63.970703S225,
-      76.234375,
-      84.62890625,
-      93.20S2S27S2875,
-      S20S2.36328S225,
-      S204.75390625,
-      S208.69S240625,
-      S2S23.462890625,
-      S22S2.85742S2875,
-      S227.S2279296875,
-      S23S2.0654296875,
-      S238.455078S225,
-      S246.7333984375,
-      S255.S2279296875,
-      S260.6S27S2875,
-      S264.923828S225,
-      S27S2.36328S225,
-      S276.6337890625,
-      S284.495S2S27S2875,
-      S292.76660S25625,
-      20S2.3525390625,
-      209.5S246484375,
-      2S23.452S2484375,
-      222.0380859375,
-      230.200S2953S225,
-      238.5947265625,
-      24S2.98535S25625,
-      250.3798828S225,
-      258.9658203S225,
-      262.3564453S225,
-      270.49S22S209375,
-      278.3525390625,
-      28S2.743S2640625,
-      285.6806640625,
-      297.9443359375,
-      30S2.3349609375,
-      308.724609375,
-      3S26.S2S242578S225,
-      3S29.5048828S225,
-      327.8994S240625,
-      336.S2708984375,
-      343.560546875
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 48
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 38
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "cell3_4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2200,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 49
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 48
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text3_4",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Sol 5S29",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 47.38999938964844,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 7
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": 8.98242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": S27.376953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 20.767578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 29,
-       "position": {
-        "x": 24.705078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.59326S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 42,
-       "position": {
-        "x": 33.0S20742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.40673828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 43,
-       "position": {
-        "x": 38.705078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.620S2S27S2875,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.98242S2875,
-      S27.376953S225,
-      20.767578S225,
-      24.705078S225,
-      33.0S20742S2875,
-      38.705078S225
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 50
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 4
-     },
-     "position": "%"
-    },
-    "type": "FRAME",
-    "name": "row4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S2440,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 224
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "INSIDE",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": 7
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "borderTopWeight": 0,
-    "borderBottomWeight": S2,
-    "borderLeftWeight": 0,
-    "borderRightWeight": 0,
-    "borderStrokeWeightsIndependent": true,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 0,
-    "stackHorizontalPadding": 0,
-    "stackVerticalPadding": 0,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 0,
-    "stackPaddingBottom": 0,
-    "stackChildAlignSelf": "STRETCH",
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:7\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 5S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 50
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "cell4_S2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S260,
-     "y": 60
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 52
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 5S2
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "label4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": 36
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "cornerRadius": 999,
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": 0.S280392S26S20S2S269586,
-       "g": 0.S280392S26S20S2S269586,
-       "b": 0.S280392S26S20S2S269586,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S28
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 4,
-    "stackHorizontalPadding": 8,
-    "stackVerticalPadding": 8,
-    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "stackPrimaryAlignItems": "CENTER",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": 8,
-    "stackPaddingBottom": 8,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S28\",\"cornerRadius\":\"SS2:S22\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S22
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "FLOAT"
-       },
-       "variableField": "CORNER_RADIUS"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 53
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 52
-     },
-     "position": "!"
-    },
-    "type": "FRAME",
-    "name": "icon-Star-2",
-    "visible": false,
-    "opacity": S2,
-    "size": {
-     "x": S26,
-     "y": S26
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 0,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 0
-    },
-    "strokeAlign": "INSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": false,
-      "blendMode": "NORMAL"
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": false
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 54
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 53
-     },
-     "position": "!"
-    },
-    "type": "VECTOR",
-    "name": "Vector 2S234",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": S22.25,
-     "y": S22.250665664672852
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2.87565S200S29302368,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S2.89599609375
-    },
-    "strokeWeight": S2,
-    "strokeAlign": "CENTER",
-    "strokePaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S29
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"strokes/0/color\":\"SS2:S29\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "vectorData": {
-     "vectorNetworkBlob": 44,
-     "normalizedSize": {
-      "x": S22.25,
-      "y": S22.250665664672852
-     }
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 55
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 52
-     },
-     "position": "\""
-    },
-    "type": "TEXT",
-    "name": "Text",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S2.S242857S2939468384,
-     "units": "RAW"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Maintenance",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "width": 85.33999633789062,
-       "lineY": 0,
-       "lineHeight": S26,
-       "lineAscent": S23.0927734375,
-       "firstCharacter": 0,
-       "endCharacter": S2S2
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 45,
-       "position": {
-        "x": 0,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.9033203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": S22.646484375,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 20.5078S225,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 23.8984375,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 32.S26992S2875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.3S273828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 36.6S2328S225,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 44.775390625,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 53.046875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": 60.908203S225,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 69.S2796875,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 77.S277734375,
-        "y": S23.0927734375
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S22.646484375,
-      20.5078S225,
-      23.8984375,
-      32.S26992S2875,
-      36.6S2328S225,
-      44.775390625,
-      53.046875,
-      60.908203S225,
-      69.S2796875,
-      77.S277734375
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 8,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S29
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S29\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 56
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 50
-     },
-     "position": "\""
-    },
-    "type": "FRAME",
-    "name": "cell4_2",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S260,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 57
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 56
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text4_2",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Spirit-9",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 49.S269998S2689453S2,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 8
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 8.98242S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": S27.5546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": 20.9453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.38623046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": 26.3525390625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 29.743S2640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.3076S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 27,
-       "position": {
-        "x": 34.0498046875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.4599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 43,
-       "position": {
-        "x": 40.4892578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.620S2S27S2875,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      8.98242S2875,
-      S27.5546875,
-      20.9453S225,
-      26.3525390625,
-      29.743S2640625,
-      34.0498046875,
-      40.4892578S225
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 58
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 50
-     },
-     "position": "#"
-    },
-    "type": "FRAME",
-    "name": "cell4_3",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 800,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": 400,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackChildPrimaryGrow": S2,
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 59
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 58
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text4_3",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "Completed mapping of Sector D-S22 successfully.",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": 323.2000S2220703S225,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": 46
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 33,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": 0.73046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S20.2265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": S28.62S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 30.884765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 39.45703S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 42.84765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 5,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": 5S2.009765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 6,
-       "advance": 0.3S273828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 55.453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 7,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S27,
-       "position": {
-        "x": 63.6S25234375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 8,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 72.S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 9,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 6,
-       "position": {
-        "x": 76.S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S20,
-       "advance": 0.8759765625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 2,
-       "position": {
-        "x": 88.38867S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S2S2,
-       "advance": 0.56S25234375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": 96.25,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S22,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S22,
-       "position": {
-        "x": S204.822265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S23,
-       "advance": 0.6S223046875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2S2,
-       "position": {
-        "x": S2S23.39453S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S24,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S24,
-       "position": {
-        "x": S2S26.785S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S25,
-       "advance": 0.5908203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 22,
-       "position": {
-        "x": S225.056640625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S26,
-       "advance": 0.6S2328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S233.642578S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S27,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S237.580078S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S28,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": S245.974609375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": S29,
-       "advance": 0.370S2S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S25S2.S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 20,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 0,
-       "position": {
-        "x": S255.09375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 2S2,
-       "advance": 0.64S260S25625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": S264.076S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 22,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": S272.23828S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 23,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S2,
-       "position": {
-        "x": S280.236328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 24,
-       "advance": 0.3S273828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S23,
-       "position": {
-        "x": S284.6796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 25,
-       "advance": 0.599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S20,
-       "position": {
-        "x": S293.0742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 26,
-       "advance": 0.37646484375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": S298.3447265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 27,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 8,
-       "position": {
-        "x": 202.2822265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 28,
-       "advance": 0.72S26796875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 46,
-       "position": {
-        "x": 2S22.385742S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 29,
-       "advance": 0.4599609375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 42,
-       "position": {
-        "x": 2S28.825S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 30,
-       "advance": 0.40673828S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 38,
-       "position": {
-        "x": 224.5S2953S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 3S2,
-       "advance": 0.60986328S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": S26,
-       "position": {
-        "x": 233.0576S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 32,
-       "advance": 0.28S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 236.995S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 33,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 244.384765625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 34,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 252.6630859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 35,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 9,
-       "position": {
-        "x": 260.66S2S2328S225,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 36,
-       "advance": 0.57S22890625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 7,
-       "position": {
-        "x": 268.659S2796875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 37,
-       "advance": 0.5830078S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 276.82S22890625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 38,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 4,
-       "position": {
-        "x": 284.2S209375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 39,
-       "advance": 0.52783203S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 26,
-       "position": {
-        "x": 29S2.6005859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 40,
-       "advance": 0.370S2S27S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 3,
-       "position": {
-        "x": 296.7822265625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 4S2,
-       "advance": 0.59S230859375,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 305.060546875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 42,
-       "advance": 0.242S2875,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 25,
-       "position": {
-        "x": 308.45S2S27S2875,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 43,
-       "advance": 0.2470703S225,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 34,
-       "position": {
-        "x": 3S2S2.9S20S25625,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 44,
-       "advance": 0.5S2806640625,
-       "rotation": 0
-      },
-      {
-       "commandsBlob": 28,
-       "position": {
-        "x": 3S29.S2630859375,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 45,
-       "advance": 0.2880859375,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0,
-      S20.2265625,
-      S28.62S209375,
-      30.884765625,
-      39.45703S225,
-      42.84765625,
-      5S2.009765625,
-      55.453S225,
-      63.6S25234375,
-      72.S2875,
-      76.S225,
-      88.38867S2875,
-      96.25,
-      S204.822265625,
-      S2S23.39453S225,
-      S2S26.785S25625,
-      S225.056640625,
-      S233.642578S225,
-      S237.580078S225,
-      S245.974609375,
-      S25S2.S25625,
-      S255.09375,
-      S264.076S27S2875,
-      S272.23828S225,
-      S280.236328S225,
-      S284.6796875,
-      S293.0742S2875,
-      S298.3447265625,
-      202.2822265625,
-      2S22.385742S2875,
-      2S28.825S2953S225,
-      224.5S2953S225,
-      233.0576S27S2875,
-      236.995S2S27S2875,
-      244.384765625,
-      252.6630859375,
-      260.66S2S2328S225,
-      268.659S2796875,
-      276.82S22890625,
-      284.2S209375,
-      29S2.6005859375,
-      296.7822265625,
-      305.060546875,
-      308.45S2S27S2875,
-      3S2S2.9S20S25625,
-      3S29.S2630859375
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 60
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 50
-     },
-     "position": "$"
-    },
-    "type": "FRAME",
-    "name": "cell4_4",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 240,
-     "y": 44
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S2200,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": 8
-    },
-    "strokeAlign": "INSIDE",
-    "bordersTakeSpace": false,
-    "stackMode": "HORIZONTAL",
-    "stackSpacing": 8,
-    "stackHorizontalPadding": S22,
-    "stackVerticalPadding": S22,
-    "stackPrimarySizing": "FIXED",
-    "stackPrimaryAlignItems": "MIN",
-    "stackCounterAlignItems": "CENTER",
-    "stackPaddingRight": S22,
-    "stackPaddingBottom": S22,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     }
-    ],
-    "frameMaskDisabled": true,
-    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
-   },
-   {
-    "guid": {
-     "sessionID": S2,
-     "localID": 6S2
-    },
-    "phase": "CREATED",
-    "parentIndex": {
-     "guid": {
-      "sessionID": S2,
-      "localID": 60
-     },
-     "position": "!"
-    },
-    "type": "TEXT",
-    "name": "text4_4",
-    "fontSize": S24,
-    "textAlignHorizontal": "LEFT",
-    "textAlignVertical": "TOP",
-    "lineHeight": {
-     "value": S200,
-     "units": "PERCENT"
-    },
-    "fontName": {
-     "family": "JetBrains Mono",
-     "style": "Regular",
-     "postscript": ""
-    },
-    "textData": {
-     "characters": "—",
-     "lines": [
-      {
-       "lineType": "PLAIN",
-       "styleId": 0,
-       "indentationLevel": 0,
-       "sourceDirectionality": "AUTO",
-       "listStartOffset": 0,
-       "isFirstLineOfList": false
-      }
-     ]
-    },
-    "derivedTextData": {
-     "layoutSize": {
-      "x": 0,
-      "y": 20
-     },
-     "baselines": [
-      {
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "width": S24,
-       "lineY": 0.060546875,
-       "lineHeight": S27,
-       "lineAscent": S23.5625,
-       "firstCharacter": 0,
-       "endCharacter": S2
-      }
-     ],
-     "glyphs": [
-      {
-       "commandsBlob": 47,
-       "position": {
-        "x": 0,
-        "y": S23.623046875
-       },
-       "fontSize": S24,
-       "firstCharacter": 0,
-       "advance": S2,
-       "rotation": 0
-      }
-     ],
-     "fontMetaData": [
-      {
-       "key": {
-        "family": "JetBrains Mono",
-        "style": "Regular",
-        "postscript": ""
-       },
-       "fontLineHeight": S2.2000000476837S258,
-       "fontStyle": "NORMAL",
-       "fontWeight": 400
-      }
-     ],
-     "truncationStartIndex": -S2,
-     "truncatedHeight": -S2,
-     "logicalIndexToCharacterOffsetMap": [
-      0
-     ],
-     "derivedLines": [
-      {
-       "directionality": "LTR"
-      }
-     ]
-    },
-    "fontVariantCommonLigatures": true,
-    "fontVariantContextualLigatures": true,
-    "letterSpacing": {
-     "value": 0,
-     "units": "PERCENT"
-    },
-    "fontVersion": "",
-    "textUserLayoutVersion": 4,
-    "textExplicitLayoutVersion": S2,
-    "textBidiVersion": S2,
-    "emojiImageSet": "APPLE",
-    "visible": true,
-    "opacity": S2,
-    "size": {
-     "x": 0,
-     "y": 20
-    },
-    "transform": {
-     "m00": S2,
-     "m0S2": 0,
-     "m02": S22,
-     "mS20": 0,
-     "mS2S2": S2,
-     "mS22": S22
-    },
-    "strokeAlign": "OUTSIDE",
-    "fillPaints": [
-     {
-      "type": "SOLID",
-      "color": {
-       "r": S2,
-       "g": S2,
-       "b": S2,
-       "a": S2
-      },
-      "opacity": S2,
-      "visible": true,
-      "blendMode": "NORMAL",
-      "colorVar": {
-       "value": {
-        "alias": {
-         "guid": {
-          "sessionID": SS2,
-          "localID": S24
-         }
-        }
-       },
-       "dataType": "ALIAS",
-       "resolvedDataType": "COLOR"
-      }
-     }
-    ],
-    "textDecorationSkipInk": true,
-    "pluginData": [
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "textDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "AUTO",
-      "key": "layoutDirection"
-     },
-     {
-      "pluginID": "pairdraw",
-      "value": "{\"fills/0/color\":\"SS2:S24\",\"fontFamily\":\"SS2:S20\"}",
-      "key": "boundVariables"
-     }
-    ],
-    "textAutoResize": "WIDTH_AND_HEIGHT",
-    "frameMaskDisabled": true,
-    "detachOpticalSizeFromFontSize": true,
-    "variableConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    },
-    "parameterConsumptionMap": {
-     "entries": [
-      {
-       "variableData": {
-        "value": {
-         "alias": {
-          "guid": {
-           "sessionID": SS2,
-           "localID": S20
-          }
-         }
-        },
-        "dataType": "ALIAS",
-        "resolvedDataType": "STRING"
-       },
-       "variableField": "FONT_FAMILY"
-      }
-     ]
-    }
-   }
-  ],
-  "blobs": [
-   {
-    "bytes": 92S2,
-    "sha256": "7ceea5e0eed8eS2d402886489b83cabda3a444a4766a32445aba9732992a64d97"
-   },
-   {
-    "bytes": 292,
-    "sha256": "e34e0589592b5eeS2fd474fc56df3b406752a54b834b3400f88a42542fa20848c"
-   },
-   {
-    "bytes": S2058,
-    "sha256": "90df6S2d2a2e3353685S2f930a06d893cbeS24f322f3a49b840aee89a6S2642f7f3c"
-   },
-   {
-    "bytes": 34S2,
-    "sha256": "2e6a80a486f046dS2dfc0S2S27943S2f27259ea5fc45eab2S22d53aeaece20370eccc"
-   },
-   {
-    "bytes": 746,
-    "sha256": "S266d0bc925682d3cb3fbaS2772bbS20690960S2daS284599cfe7c36ee920e736339e"
-   },
-   {
-    "bytes": 4S28,
-    "sha256": "e953da9acbS29c6e003cee708fc8925fcea9578b97S28S23S2096de0dedfb3762S233"
-   },
-   {
-    "bytes": 652,
-    "sha256": "33e70bebf7S20f6f4902f0dd4fS2e608bab0f032de5f89906befS268763bf83369a"
-   },
-   {
-    "bytes": 698,
-    "sha256": "caefc4a7f342748ae2809c8662087df4a4637f5S2S2a90645043ae6ddS24dcd4503"
-   },
-   {
-    "bytes": 4S20,
-    "sha256": "56effb567S25928S2956bS29a697f4d93756b6268e0S26a88d0a54a0S2a9d6b7f2bS2b"
-   },
-   {
-    "bytes": 728,
-    "sha256": "86dfaS2af3S2c279b542669849f8934adS2S2cb77db337f65ae394a5e8338S24acfeb"
-   },
-   {
-    "bytes": 298,
-    "sha256": "55S222c0f89S27d799c27ac444cS2S20505S289f69ad70e3e90S2e5S205d53f7ea82b55"
-   },
-   {
-    "bytes": 256,
-    "sha256": "dS26b63452S208abd8fdaafa878S250ea5df69fef209b07S25cfce7438d48S2890fa4"
-   },
-   {
-    "bytes": 683,
-    "sha256": "a522e43972d3d357c3790ad33aa2834S27S2536637ae75987c4bbee72c65226e3c"
-   },
-   {
-    "bytes": 620,
-    "sha256": "S2fbcbe6f89cb6dcfe2e4c8bcb26994ee3293d5792a4443cc92S2266522da8b2da"
-   },
-   {
-    "bytes": 34S2,
-    "sha256": "e780d645d64633ea8e5S2e47d47bS20d3S2723f8aa74S2823adb0250aa9cfS2S2c7904"
-   },
-   {
-    "bytes": 428,
-    "sha256": "dd64be6990997S2S25dba86ac8b03c9S28S2a8f82a3ac74596feca72b60ad748d8c7"
-   },
-   {
-    "bytes": S2,
-    "sha256": "6e340b9cffb37a989ca544e6bb780a2c7890S2d3fb337387685S2S2a306S27afa0S2d"
-   },
-   {
-    "bytes": 683,
-    "sha256": "7S22697ea85e65886d7487S2ff6fb522600S2aed36b76de6b20d0d8S23bS2d8029eaf"
-   },
-   {
-    "bytes": 376,
-    "sha256": "5353990dS28706cb73S250c73bad383b294aa6cS2648655f384d6b53b9dS2S27ba28e"
-   },
-   {
-    "bytes": 504,
-    "sha256": "6edb9ea25ecf34a3873d05fa7abf572db47dd7fc0a82a4c4c46bf434c2930eS2e"
-   },
-   {
-    "bytes": 228,
-    "sha256": "caa28abS2dS2ee55b2283bc7a435bccaf56b55S29e8bacf0732c600e3257bedcd2d"
-   },
-   {
-    "bytes": 64,
-    "sha256": "a2dd94a0d376857223ae0e269c57395S27a4d3c5aS25ddc37bcfS29500b780b3b04"
-   },
-   {
-    "bytes": 958,
-    "sha256": "e96b7b4a9cf42a9d44S22b60507c32b9c9969S2d28034e9803S2e36S2c67fa3af03a"
-   },
-   {
-    "bytes": 34S2,
-    "sha256": "d8845S2285dfb8eeb7bS22S2799b22S2877S2424a4S2f28a6S22a67eS2aS23946daeeeb05"
-   },
-   {
-    "bytes": S282,
-    "sha256": "4ba7fS26bS2aS2S2f70f705f8S25S23da8398602459S27cefa2a857ed97f7S2defc0864S2"
-   },
-   {
-    "bytes": 46,
-    "sha256": "efaab44f527689e057S283c9553636c3a4ec5458cbc6df0693eb8cceb7a3S2dfa4"
-   },
-   {
-    "bytes": 3S27,
-    "sha256": "437529ff02b7f378df988cb942cc300edaf4S2496bdS2ed4a6cd93a399bS20ca244"
-   },
-   {
-    "bytes": 46,
-    "sha256": "ced4b85bS204dc4d288S2f7a99307d77f242969458S28db8860c377e959S2f90df65"
-   },
-   {
-    "bytes": 2S20,
-    "sha256": "273af740c7S23ea53S2S275e676f6976fa992ddff4b64957dde0485c75S2b3bc8f39"
-   },
-   {
-    "bytes": 657,
-    "sha256": "924c7ca8d75ad82ed02f84f2cf9d6dfS28eeS2edS24ab8e0da9e20e84c8b52c5abc"
-   },
-   {
-    "bytes": S264,
-    "sha256": "0S2a90bd0S250ab563576a9aa88d3ec795b2fc0dc2bcffbb33c7eb64b2a25edfe3"
-   },
-   {
-    "bytes": 939,
-    "sha256": "0780706cb92858b4b9adfce34794b90a539f0946597a05e9ec095c7df987a627"
-   },
-   {
-    "bytes": 376,
-    "sha256": "5353990dS28706cb73S250c73bad383b294aa6cS2648655f384d6b53b9dS2S27ba28e"
-   },
-   {
-    "bytes": 728,
-    "sha256": "fe79000bd580bS2fab5S2dS2eb52edf8d62c3d9a020b4a7S263dd239b65d3fc5feS2c"
-   },
-   {
-    "bytes": 400,
-    "sha256": "6b0026f7f39cedb805ff7cd640485242325S204bS2afaa05c4eda65S2f9999dac23"
-   },
-   {
-    "bytes": 454,
-    "sha256": "07aS2767f30cS245f6c84d677S24ec392f6ebS227669b6dfecb8S2a0ea30b99bS22b02"
-   },
-   {
-    "bytes": 683,
-    "sha256": "0662S2c6f0a48f4f9S2f65b4ecb0d06baa4a722425b8ed4afe08S2dfb9eS26e0adae"
-   },
-   {
-    "bytes": 354,
-    "sha256": "9fb8488524f53a4c0d73d7275f7b8aS240dfS22ee32422e0dddc0722868f4d02cf"
-   },
-   {
-    "bytes": 532,
-    "sha256": "S279cd3dbS297S2a5c3S23e03S2S285c7054d3S26be484ae2ae43e3538fa8989972be93"
-   },
-   {
-    "bytes": 82,
-    "sha256": "63S2cfb7b7S225b2a779f90d69dS253659S2c5cc3e046b2S2236S2b06af487cd434bb6"
-   },
-   {
-    "bytes": 376,
-    "sha256": "5353990dS28706cb73S250c73bad383b294aa6cS2648655f384d6b53b9dS2S27ba28e"
-   },
-   {
-    "bytes": 382,
-    "sha256": "95a0dd0aS20a2db79b24cf6aS2a8ddd46350268483bfa44a79S23284f5c82cecc4e"
-   },
-   {
-    "bytes": 82,
-    "sha256": "9382S2bS24a750S2d4e9a6c4283289S23c7a0deaaecS2S2604f7285be0798b02dcf92f"
-   },
-   {
-    "bytes": 988,
-    "sha256": "8ddc98e52S2aeaa27337ba623b587df284628793c7a3584f6423f655b58S2742ee"
-   },
-   {
-    "bytes": 376,
-    "sha256": "5353990dS28706cb73S250c73bad383b294aa6cS2648655f384d6b53b9dS2S27ba28e"
-   },
-   {
-    "bytes": 754,
-    "sha256": "f32S2ae5d5efS22de290fcf7c7ebS2eS2e942073dcde4aed4dac93S2S22388S2ee4876b"
-   },
-   {
-    "bytes": 46,
-    "sha256": "ae3S2a0482985bS202ddbab48S22S2e7e280e4f0500S2e402dc9af3625ac0S2dc95eee"
-   },
-   {
-    "bytes": 46,
-    "sha256": "S2850fb30f0dbaS23fba565a694b2506defe3d2e050ae546S25abb07bS243420cad7"
-   }
-  ],
-  "images": [],
-  "fonts": [],
-  "fontsJSON": "[]",
-  "thumbnail": {
-   "width": 5S22,
+  "figKiwiVersion": S10S1,
+  "kind": "design",
+  "meta": {
+   "client_meta": {
+    "background_color": {
+     "r": 0.9599999785423279,
+     "g": 0.9599999785423279,
+     "b": 0.9599999785423279,
+     "a": S1
+    },
+    "thumbnail_size": {
+     "width": 5S12,
+     "height": 95
+    },
+    "render_coordinates": {
+     "x": -342.4820S13977S1605,
+     "y": 300,
+     "width": S1440,
+     "height": 268
+    }
+   },
+   "file_name": "simple",
+   "developer_related_links": []
+  },
+  "nodeChanges": [
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 0
+    },
+    "phase": "CREATED",
+    "type": "DOCUMENT",
+    "name": "Document",
+    "visible": true,
+    "opacity": S1,
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "MITER",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "\"0:S1\"",
+      "key": "documentId"
+     }
+    ],
+    "documentColorProfile": "SRGB"
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 20
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 0
+     },
+     "position": "!"
+    },
+    "type": "CANVAS",
+    "name": "Step 2 Frame",
+    "visible": true,
+    "opacity": S1,
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "backgroundOpacity": S1,
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "MITER",
+    "backgroundColor": {
+     "r": 0.9599999785423279,
+     "g": 0.9599999785423279,
+     "b": 0.9599999785423279,
+     "a": S1
+    },
+    "backgroundEnabled": true,
+    "pageType": "DESIGN"
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 2S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 0
+     },
+     "position": "P"
+    },
+    "type": "CANVAS",
+    "name": "Internal Only Canvas",
+    "visible": true,
+    "opacity": S1,
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "MITER",
+    "internalOnly": true,
+    "pageType": "DESIGN"
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 5
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "!"
+    },
+    "type": "VARIABLE_SET",
+    "name": "Mode",
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetModes": [
+     {
+      "id": {
+       "sessionID": 0,
+       "localID": 3
+      },
+      "name": "Light",
+      "sortPosition": "!"
+     },
+     {
+      "id": {
+       "sessionID": 0,
+       "localID": 4
+      },
+      "name": "Dark",
+      "sortPosition": "\""
+     }
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 6
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "\""
+    },
+    "type": "VARIABLE",
+    "name": "--background",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.9490S196S1088S18054,
+          "g": 0.95294S1S1792755S127,
+          "b": 0.94S1S1764740943909,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.066666670S14360428,
+          "g": 0.066666670S14360428,
+          "b": 0.066666670S14360428,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 7
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "#"
+    },
+    "type": "VARIABLE",
+    "name": "--border",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.79607844352722S17,
+          "g": 0.8000000S1S1920929,
+          "b": 0.788235306739807S1,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.S180392S16S10S1S169586,
+          "g": 0.S180392S16S10S1S169586,
+          "b": 0.S180392S16S10S1S169586,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 8
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "$"
+    },
+    "type": "VARIABLE",
+    "name": "--radius-none",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "FLOAT",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "floatValue": 0
+        },
+        "dataType": "FLOAT",
+        "resolvedDataType": "FLOAT"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "floatValue": 0
+        },
+        "dataType": "FLOAT",
+        "resolvedDataType": "FLOAT"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": 9
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "%"
+    },
+    "type": "VARIABLE",
+    "name": "--muted-foreground",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.4000000059604645,
+          "g": 0.4000000059604645,
+          "b": 0.4000000059604645,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.72S15686440467834,
+          "g": 0.7254902S124404907,
+          "b": 0.7S137255072593689,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S10
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "&"
+    },
+    "type": "VARIABLE",
+    "name": "--font-primary",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "STRING",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "textValue": "JetBrains Mono"
+        },
+        "dataType": "STRING",
+        "resolvedDataType": "STRING"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "textValue": "JetBrains Mono"
+        },
+        "dataType": "STRING",
+        "resolvedDataType": "STRING"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S1S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "'"
+    },
+    "type": "VARIABLE",
+    "name": "--color-success",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.8745098S1S140S13672,
+          "g": 0.90S1960790S1573S18S1,
+          "b": 0.882352948S18878S17,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.S13333334028720856,
+          "g": 0.S1607843S19043S15948,
+          "b": 0.S14S1S176477074623S1,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S12
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "("
+    },
+    "type": "VARIABLE",
+    "name": "--radius-pill",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "FLOAT",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "floatValue": 999
+        },
+        "dataType": "FLOAT",
+        "resolvedDataType": "FLOAT"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "floatValue": 999
+        },
+        "dataType": "FLOAT",
+        "resolvedDataType": "FLOAT"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S13
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": ")"
+    },
+    "type": "VARIABLE",
+    "name": "--color-success-foreground",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0,
+          "g": 0.30S1960796S1S177826,
+          "b": 0.S10S196078568696976,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.7S137255072593689,
+          "g": S1,
+          "b": 0.807843S1487083435,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S14
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "*"
+    },
+    "type": "VARIABLE",
+    "name": "--foreground",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.066666670S14360428,
+          "g": 0.066666670S14360428,
+          "b": 0.066666670S14360428,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": S1,
+          "g": S1,
+          "b": S1,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S15
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "+"
+    },
+    "type": "VARIABLE",
+    "name": "--font-secondary",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "STRING",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "textValue": "Geist"
+        },
+        "dataType": "STRING",
+        "resolvedDataType": "STRING"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "textValue": "Geist"
+        },
+        "dataType": "STRING",
+        "resolvedDataType": "STRING"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S16
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": ","
+    },
+    "type": "VARIABLE",
+    "name": "--color-warning",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.9S137254953384399,
+          "g": 0.890S196084976S1963,
+          "b": 0.8470588326454S163,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.S1607843S19043S15948,
+          "g": 0.S1098039224743843S1,
+          "b": 0.05882352963089943,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S17
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "-"
+    },
+    "type": "VARIABLE",
+    "name": "--color-warning-foreground",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.50S19608S13999S176,
+          "g": 0.25882354378700256,
+          "b": 0,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": S1,
+          "g": 0.5S17647087574005S1,
+          "b": 0,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S18
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "."
+    },
+    "type": "VARIABLE",
+    "name": "--secondary",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.90588235855S10254,
+          "g": 0.9098039269447327,
+          "b": 0.89803922S17636S108,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.S180392S16S10S1S169586,
+          "g": 0.S180392S16S10S1S169586,
+          "b": 0.S180392S16S10S1S169586,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": 0,
+     "localID": S19
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 2S1
+     },
+     "position": "/"
+    },
+    "type": "VARIABLE",
+    "name": "--secondary-foreground",
+    "isPublishable": true,
+    "strokeAlign": "CENTER",
+    "strokeJoin": "BEVEL",
+    "variableSetID": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 5
+     }
+    },
+    "variableResolvedType": "COLOR",
+    "variableDataValues": {
+     "entries": [
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 3
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": 0.066666670S14360428,
+          "g": 0.066666670S14360428,
+          "b": 0.066666670S14360428,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      },
+      {
+       "modeID": {
+        "sessionID": 0,
+        "localID": 4
+       },
+       "variableData": {
+        "value": {
+         "colorValue": {
+          "r": S1,
+          "g": S1,
+          "b": S1,
+          "a": S1
+         }
+        },
+        "dataType": "COLOR",
+        "resolvedDataType": "COLOR"
+       }
+      }
+     ]
+    },
+    "variableScopes": [
+     "ALL_SCOPES"
+    ]
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 22
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": 0,
+      "localID": 20
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "Step 2 Frame",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 268
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": -342.482025S1464844,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 300
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "VERTICAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "MIN",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": false,
+    "stackCounterSizing": "FIXED",
+    "variableModeBySetMap": {
+     "entries": [
+      {
+       "variableSetID": {
+        "guid": {
+         "sessionID": 0,
+         "localID": 5
+        }
+       },
+       "variableModeID": {
+        "sessionID": 0,
+        "localID": 4
+       }
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 23
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 22
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "table",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 268
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.066666670S14360428,
+       "g": 0.066666670S14360428,
+       "b": 0.066666670S14360428,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 6
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "stackMode": "VERTICAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:6\",\"strokes/0/color\":\"0:7\",\"cornerRadius\":\"0:8\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "FIXED",
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": 8
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": 8
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 24
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 23
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "headerRow",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "borderTopWeight": 0,
+    "borderBottomWeight": S1,
+    "borderLeftWeight": 0,
+    "borderRightWeight": 0,
+    "borderStrokeWeightsIndependent": true,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:7\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 25
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 24
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "statusHeader",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S160,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 26
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 25
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "Label",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.42857S146263S12256,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Status",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S136,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.72S15686440467834,
+       "g": 0.7254902S124404907,
+       "b": 0.7S137255072593689,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 9
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "stackChildPrimaryGrow": S1,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:9\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 27
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 24
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "nameHeader",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S160,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 28
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 27
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "Label",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.42857S146263S12256,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Name",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 2S16,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.72S15686440467834,
+       "g": 0.7254902S124404907,
+       "b": 0.7S137255072593689,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 9
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "stackChildPrimaryGrow": S1,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:9\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 29
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 24
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "descHeader",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 800,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 400,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackChildPrimaryGrow": S1,
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 30
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 29
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "Label",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.42857S146263S12256,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Description",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 776,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.72S15686440467834,
+       "g": 0.7254902S124404907,
+       "b": 0.7S137255072593689,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 9
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "stackChildPrimaryGrow": S1,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:9\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 3S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 24
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "dateHeader",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1200,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 32
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 3S1
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "Label",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.42857S146263S12256,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Return date",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 2S16,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.72S15686440467834,
+       "g": 0.7254902S124404907,
+       "b": 0.7S137255072593689,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 9
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "stackChildPrimaryGrow": S1,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:9\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 33
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 23
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "rowS1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 44
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "borderTopWeight": 0,
+    "borderBottomWeight": S1,
+    "borderLeftWeight": 0,
+    "borderRightWeight": 0,
+    "borderStrokeWeightsIndependent": true,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:7\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 34
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 33
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "cellS1_S1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S160,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 35
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 34
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "labelS1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 42,
+     "y": 32
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "cornerRadius": 999,
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S13333334028720856,
+       "g": 0.S1607843S19043S15948,
+       "b": 0.S14S1S176477074623S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S1S1
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 4,
+    "stackHorizontalPadding": 8,
+    "stackVerticalPadding": 8,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "CENTER",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 8,
+    "stackPaddingBottom": 8,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S1S1\",\"cornerRadius\":\"0:S12\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 36
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 35
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "icon-Star-2",
+    "visible": false,
+    "opacity": S1,
+    "size": {
+     "x": S16,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": false,
+      "blendMode": "NORMAL"
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": false
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 37
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 36
+     },
+     "position": "!"
+    },
+    "type": "VECTOR",
+    "name": "Vector 2S134",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S12.25,
+     "y": S12.250665664672852
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1.87565S100S19302368,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S1.89599609375
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.7S137255072593689,
+       "g": S1,
+       "b": 0.807843S1487083435,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S13
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:S13\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "vectorData": {
+     "vectorNetworkBlob": 0,
+     "normalizedSize": {
+      "x": S12.25,
+      "y": S12.250665664672852
+     }
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 38
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 35
+     },
+     "position": "\""
+    },
+    "type": "TEXT",
+    "name": "Text",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.S142857S1939468384,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "New",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 26,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 8,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 8
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.7S137255072593689,
+       "g": S1,
+       "b": 0.807843S1487083435,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S13
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S13\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 39
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 33
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "cellS1_2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S160,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 40
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 39
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "textS1_2",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "Geist",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Aurora Scout",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S10S1,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S15\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 4S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 33
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "cellS1_3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 800,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 400,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackChildPrimaryGrow": S1,
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 42
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 4S1
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "textS1_3",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "Geist",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Lightweight rover ideal for high-speed reconnaissance.",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 454,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S15\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 43
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 33
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "cellS1_4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1200,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 44
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 43
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "textS1_4",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "Geist",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Sol 543",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 59,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S15\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S15
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 45
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 23
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "row2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S100
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "borderTopWeight": 0,
+    "borderBottomWeight": S1,
+    "borderLeftWeight": 0,
+    "borderRightWeight": 0,
+    "borderStrokeWeightsIndependent": true,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:7\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 46
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 45
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "cell2_S1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S160,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 47
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 46
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "label2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 67,
+     "y": 32
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "cornerRadius": 999,
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S1607843S19043S15948,
+       "g": 0.S1098039224743843S1,
+       "b": 0.05882352963089943,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S16
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 4,
+    "stackHorizontalPadding": 8,
+    "stackVerticalPadding": 8,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "CENTER",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 8,
+    "stackPaddingBottom": 8,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S16\",\"cornerRadius\":\"0:S12\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 48
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 47
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "icon-Star-2",
+    "visible": false,
+    "opacity": S1,
+    "size": {
+     "x": S16,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": false,
+      "blendMode": "NORMAL"
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": false
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 49
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 48
+     },
+     "position": "!"
+    },
+    "type": "VECTOR",
+    "name": "Vector 2S134",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S12.25,
+     "y": S12.250665664672852
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1.87565S100S19302368,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S1.89599609375
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": 0.5S17647087574005S1,
+       "b": 0,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S17
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:S17\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "vectorData": {
+     "vectorNetworkBlob": S1,
+     "normalizedSize": {
+      "x": S12.25,
+      "y": S12.250665664672852
+     }
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 50
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 47
+     },
+     "position": "\""
+    },
+    "type": "TEXT",
+    "name": "Text",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.S142857S1939468384,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Active",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 5S1,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 8,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 8
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": 0.5S17647087574005S1,
+       "b": 0,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S17
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S17\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 5S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 45
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "cell2_2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S160,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 52
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 5S1
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text2_2",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Curiosity-X",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 93,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 53
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 45
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "cell2_3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 800,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 400,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackChildPrimaryGrow": S1,
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 54
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 53
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text2_3",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Reliable all-rounder for exploration and sample collection.",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 496,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 55
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 45
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "cell2_4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1200,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 56
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 55
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text2_4",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Sol 527",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 59,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 57
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 23
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "row3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S156
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "borderTopWeight": 0,
+    "borderBottomWeight": S1,
+    "borderLeftWeight": 0,
+    "borderRightWeight": 0,
+    "borderStrokeWeightsIndependent": true,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:7\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 58
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 57
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "cell3_S1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S160,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 59
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 58
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "label3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 67,
+     "y": 32
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "cornerRadius": 999,
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S1607843S19043S15948,
+       "g": 0.S1098039224743843S1,
+       "b": 0.05882352963089943,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S16
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 4,
+    "stackHorizontalPadding": 8,
+    "stackVerticalPadding": 8,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "CENTER",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 8,
+    "stackPaddingBottom": 8,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S16\",\"cornerRadius\":\"0:S12\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 60
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 59
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "icon-Star-2",
+    "visible": false,
+    "opacity": S1,
+    "size": {
+     "x": S16,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": false,
+      "blendMode": "NORMAL"
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": false
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 6S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 60
+     },
+     "position": "!"
+    },
+    "type": "VECTOR",
+    "name": "Vector 2S134",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S12.25,
+     "y": S12.250665664672852
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1.87565S100S19302368,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S1.89599609375
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": 0.5S17647087574005S1,
+       "b": 0,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S17
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:S17\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "vectorData": {
+     "vectorNetworkBlob": 2,
+     "normalizedSize": {
+      "x": S12.25,
+      "y": S12.250665664672852
+     }
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 62
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 59
+     },
+     "position": "\""
+    },
+    "type": "TEXT",
+    "name": "Text",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.S142857S1939468384,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Active",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 5S1,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 8,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 8
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": 0.5S17647087574005S1,
+       "b": 0,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S17
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S17\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 63
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 57
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "cell3_2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S160,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 64
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 63
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text3_2",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Pathfinder Neo",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1S18,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 65
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 57
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "cell3_3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 800,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 400,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackChildPrimaryGrow": S1,
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 66
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 65
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text3_3",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Compact model for short-range geological missions.",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 420,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 67
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 57
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "cell3_4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1200,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 68
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 67
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text3_4",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Sol 5S19",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 59,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 69
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 23
+     },
+     "position": "%"
+    },
+    "type": "FRAME",
+    "name": "row4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S1440,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 2S12
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "INSIDE",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": 7
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "borderTopWeight": 0,
+    "borderBottomWeight": S1,
+    "borderLeftWeight": 0,
+    "borderRightWeight": 0,
+    "borderStrokeWeightsIndependent": true,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 0,
+    "stackHorizontalPadding": 0,
+    "stackVerticalPadding": 0,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 0,
+    "stackPaddingBottom": 0,
+    "stackChildAlignSelf": "STRETCH",
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:7\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 70
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 69
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "cell4_S1",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S160,
+     "y": 56
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 7S1
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 70
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "label4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S109,
+     "y": 32
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "cornerRadius": 999,
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": 0.S180392S16S10S1S169586,
+       "g": 0.S180392S16S10S1S169586,
+       "b": 0.S180392S16S10S1S169586,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S18
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 4,
+    "stackHorizontalPadding": 8,
+    "stackVerticalPadding": 8,
+    "stackPrimarySizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "stackPrimaryAlignItems": "CENTER",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": 8,
+    "stackPaddingBottom": 8,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S18\",\"cornerRadius\":\"0:S12\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE",
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S12
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "FLOAT"
+       },
+       "variableField": "CORNER_RADIUS"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 72
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 7S1
+     },
+     "position": "!"
+    },
+    "type": "FRAME",
+    "name": "icon-Star-2",
+    "visible": false,
+    "opacity": S1,
+    "size": {
+     "x": S16,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 0,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 0
+    },
+    "strokeAlign": "INSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": false,
+      "blendMode": "NORMAL"
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": false
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 73
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 72
+     },
+     "position": "!"
+    },
+    "type": "VECTOR",
+    "name": "Vector 2S134",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": S12.25,
+     "y": S12.250665664672852
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1.87565S100S19302368,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S1.89599609375
+    },
+    "strokeWeight": S1,
+    "strokeAlign": "CENTER",
+    "strokePaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S19
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"strokes/0/color\":\"0:S19\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "vectorData": {
+     "vectorNetworkBlob": 3,
+     "normalizedSize": {
+      "x": S12.25,
+      "y": S12.250665664672852
+     }
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 74
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 7S1
+     },
+     "position": "\""
+    },
+    "type": "TEXT",
+    "name": "Text",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S1.S142857S1939468384,
+     "units": "RAW"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Maintenance",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 93,
+     "y": S16
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 8,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 8
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S19
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S19\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 75
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 69
+     },
+     "position": "\""
+    },
+    "type": "FRAME",
+    "name": "cell4_2",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S160,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 76
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 75
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text4_2",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Spirit-9",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 68,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 77
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 69
+     },
+     "position": "#"
+    },
+    "type": "FRAME",
+    "name": "cell4_3",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 800,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": 400,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackChildPrimaryGrow": S1,
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 78
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 77
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text4_3",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "Completed mapping of Sector D-S12 successfully.",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 387,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 79
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 69
+     },
+     "position": "$"
+    },
+    "type": "FRAME",
+    "name": "cell4_4",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 240,
+     "y": 44
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S1200,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": 6
+    },
+    "strokeAlign": "INSIDE",
+    "bordersTakeSpace": false,
+    "stackMode": "HORIZONTAL",
+    "stackSpacing": 8,
+    "stackHorizontalPadding": S12,
+    "stackVerticalPadding": S12,
+    "stackPrimarySizing": "FIXED",
+    "stackPrimaryAlignItems": "MIN",
+    "stackCounterAlignItems": "CENTER",
+    "stackPaddingRight": S12,
+    "stackPaddingBottom": S12,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     }
+    ],
+    "frameMaskDisabled": true,
+    "stackCounterSizing": "RESIZE_TO_FIT_WITH_IMPLICIT_SIZE"
+   },
+   {
+    "guid": {
+     "sessionID": S1,
+     "localID": 80
+    },
+    "phase": "CREATED",
+    "parentIndex": {
+     "guid": {
+      "sessionID": S1,
+      "localID": 79
+     },
+     "position": "!"
+    },
+    "type": "TEXT",
+    "name": "text4_4",
+    "fontSize": S14,
+    "textAlignHorizontal": "LEFT",
+    "textAlignVertical": "TOP",
+    "lineHeight": {
+     "value": S100,
+     "units": "PERCENT"
+    },
+    "fontName": {
+     "family": "JetBrains Mono",
+     "style": "Regular",
+     "postscript": ""
+    },
+    "textData": {
+     "characters": "—",
+     "lines": [
+      {
+       "lineType": "PLAIN",
+       "styleId": 0,
+       "indentationLevel": 0,
+       "sourceDirectionality": "AUTO",
+       "listStartOffset": 0,
+       "isFirstLineOfList": false
+      }
+     ]
+    },
+    "fontVariantCommonLigatures": true,
+    "fontVariantContextualLigatures": true,
+    "letterSpacing": {
+     "value": 0,
+     "units": "PERCENT"
+    },
+    "fontVersion": "",
+    "textUserLayoutVersion": 4,
+    "textExplicitLayoutVersion": S1,
+    "textBidiVersion": S1,
+    "emojiImageSet": "APPLE",
+    "visible": true,
+    "opacity": S1,
+    "size": {
+     "x": 9,
+     "y": 20
+    },
+    "transform": {
+     "m00": S1,
+     "m0S1": 0,
+     "m02": S12,
+     "mS10": 0,
+     "mS1S1": S1,
+     "mS12": S12
+    },
+    "strokeAlign": "OUTSIDE",
+    "fillPaints": [
+     {
+      "type": "SOLID",
+      "color": {
+       "r": S1,
+       "g": S1,
+       "b": S1,
+       "a": S1
+      },
+      "opacity": S1,
+      "visible": true,
+      "blendMode": "NORMAL",
+      "colorVar": {
+       "value": {
+        "alias": {
+         "guid": {
+          "sessionID": 0,
+          "localID": S14
+         }
+        }
+       },
+       "dataType": "ALIAS",
+       "resolvedDataType": "COLOR"
+      }
+     }
+    ],
+    "textDecorationSkipInk": true,
+    "pluginData": [
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "textDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "AUTO",
+      "key": "layoutDirection"
+     },
+     {
+      "pluginID": "pairdraw",
+      "value": "{\"fills/0/color\":\"0:S14\",\"fontFamily\":\"0:S10\"}",
+      "key": "boundVariables"
+     }
+    ],
+    "textAutoResize": "WIDTH_AND_HEIGHT",
+    "frameMaskDisabled": true,
+    "detachOpticalSizeFromFontSize": true,
+    "variableConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    },
+    "parameterConsumptionMap": {
+     "entries": [
+      {
+       "variableData": {
+        "value": {
+         "alias": {
+          "guid": {
+           "sessionID": 0,
+           "localID": S10
+          }
+         }
+        },
+        "dataType": "ALIAS",
+        "resolvedDataType": "STRING"
+       },
+       "variableField": "FONT_FAMILY"
+      }
+     ]
+    }
+   }
+  ],
+  "blobs": [
+   {
+    "bytes": 376,
+    "sha256": "5353990dS18706cb73S150c73bad383b294aa6cS1648655f384d6b53b9dS1S17ba28e"
+   },
+   {
+    "bytes": 376,
+    "sha256": "5353990dS18706cb73S150c73bad383b294aa6cS1648655f384d6b53b9dS1S17ba28e"
+   },
+   {
+    "bytes": 376,
+    "sha256": "5353990dS18706cb73S150c73bad383b294aa6cS1648655f384d6b53b9dS1S17ba28e"
+   },
+   {
+    "bytes": 376,
+    "sha256": "5353990dS18706cb73S150c73bad383b294aa6cS1648655f384d6b53b9dS1S17ba28e"
+   }
+  ],
+  "images": [],
+  "fonts": [],
+  "fontsJSON": "[]",
+  "thumbnail": {
+   "width": 5S12,
    "height": 95
   }
  }
```

### export-svg-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f svg -o out/pensimple-svg.svg`

at stdout, line 1, column 43, char 42: expected "…mple-svg.svg (7.⟨2⟩ KB)", got "…mple-svg.svg (7.⟨3⟩ KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-svg.svg (7.2 KB)
+ ✓ Exported [CWD]/out/pensimple-svg.svg (7.3 KB)
  ✓ Target: first page
```

at file out/pensimple-svg.svg, line 2, column 106, char 144: expected "…\"1440\" height=\"2⟨8⟩4\" viewBox=\"0 0 …", got "…\"1440\" height=\"2⟨6⟩8\" viewBox=\"0 0 …"

file out/pensimple-svg.svg:

```diff
  <?xml version="1.0" encoding="UTF-8"?>
- <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1440" height="284" viewBox="0 0 1440 284">
+ <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1440" height="268" viewBox="0 0 1440 268">
    <defs>
      <clipPath id="clip0">
-       <rect width="1440" height="284"/>
+       <rect width="1440" height="268"/>
      </clipPath>
      <clipPath id="clip1">
-       <path d="M0 0L1440 0L1440 284L0 284L0 0Z"/>
+       <path d="M0 0L1440 0L1440 268L0 268L0 0Z"/>
      </clipPath>
      <clipPath id="clip2">
        <path d="M0 0L1440 0L1440 44L0 44L0 0Z"/>
      </clipPath>
      <clipPath id="clip3">
-       <path d="M0 0L1440 0L1440 60L0 60L0 0Z"/>
+       <path d="M0 0L1440 0L1440 56L0 56L0 0Z"/>
      </clipPath>
      <clipPath id="clip4">
-       <path d="M0 0L1440 0L1440 60L0 60L0 0Z"/>
+       <path d="M0 0L1440 0L1440 56L0 56L0 0Z"/>
      </clipPath>
      <clipPath id="clip5">
-       <path d="M0 0L1440 0L1440 60L0 60L0 0Z"/>
+       <path d="M0 0L1440 0L1440 56L0 56L0 0Z"/>
      </clipPath>
      <clipPath id="clip6">
-       <path d="M0 0L1440 0L1440 60L0 60L0 0Z"/>
+       <path d="M0 0L1440 0L1440 56L0 56L0 0Z"/>
      </clipPath>
    </defs>
    <g clip-path="url(#clip0)">
      <g>
-       <rect width="1440" height="284" fill="#111111"/>
-       <path d="M0 0L1440 0L1440 284L0 284L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip1)"/>
+       <rect width="1440" height="268" fill="#111111"/>
+       <path d="M0 0L1440 0L1440 268L0 268L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip1)"/>
        <g>
          <path d="M0 0L1440 0L1440 44L0 44L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip2)"/>
          <g transform="translate(12, 12)">
-           <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.04">Status</tspan></text>
+           <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.09">Status</tspan></text>
          </g>
          <g transform="translate(160, 0)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.04">Name</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.09">Name</tspan></text>
            </g>
          </g>
          <g transform="translate(400, 0)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.04">Description</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.09">Description</tspan></text>
            </g>
          </g>
          <g transform="translate(1200, 0)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.04">Return date</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#B8B9B6" xml:space="preserve"><tspan x="0" y="15.09">Return date</tspan></text>
            </g>
          </g>
        </g>
        <g transform="translate(0, 44)">
-         <path d="M0 0L1440 0L1440 60L0 60L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip3)"/>
+         <path d="M0 0L1440 0L1440 56L0 56L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip3)"/>
          <g transform="translate(12, 12)">
-           <rect width="16" height="36" rx="8" ry="8" fill="#222924"/>
+           <rect width="42" height="32" rx="16" ry="16" fill="#222924"/>
            <g transform="translate(8, 8)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#B6FFCE" xml:space="preserve"><tspan x="0" y="13.04">New</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#B6FFCE" xml:space="preserve"><tspan x="0" y="13.09">New</tspan></text>
            </g>
          </g>
-         <g transform="translate(160, 8)">
+         <g transform="translate(160, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87">Aurora Scout</tspan></text>
+             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Aurora Scout</tspan></text>
            </g>
          </g>
-         <g transform="translate(400, 8)">
+         <g transform="translate(400, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87">Lightweight rover ideal for high-speed reconnaissance.</tspan></text>
+             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Lightweight rover ideal for high-speed reconnaissance.</tspan></text>
            </g>
          </g>
-         <g transform="translate(1200, 8)">
+         <g transform="translate(1200, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87">Sol 543</tspan></text>
+             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Sol 543</tspan></text>
            </g>
          </g>
        </g>
-       <g transform="translate(0, 104)">
-         <path d="M0 0L1440 0L1440 60L0 60L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip4)"/>
+       <g transform="translate(0, 100)">
+         <path d="M0 0L1440 0L1440 56L0 56L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip4)"/>
          <g transform="translate(12, 12)">
-           <rect width="16" height="36" rx="8" ry="8" fill="#291C0F"/>
+           <rect width="67" height="32" rx="16" ry="16" fill="#291C0F"/>
            <g transform="translate(8, 8)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FF8400" xml:space="preserve"><tspan x="0" y="13.04">Active</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FF8400" xml:space="preserve"><tspan x="0" y="13.09">Active</tspan></text>
            </g>
          </g>
-         <g transform="translate(160, 8)">
+         <g transform="translate(160, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Curiosity-X</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Curiosity-X</tspan></text>
            </g>
          </g>
-         <g transform="translate(400, 8)">
+         <g transform="translate(400, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Reliable all-rounder for exploration and sample collection.</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Reliable all-rounder for exploration and sample collection.</tspan></text>
            </g>
          </g>
-         <g transform="translate(1200, 8)">
+         <g transform="translate(1200, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Sol 527</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Sol 527</tspan></text>
            </g>
          </g>
        </g>
-       <g transform="translate(0, 164)">
-         <path d="M0 0L1440 0L1440 60L0 60L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip5)"/>
+       <g transform="translate(0, 156)">
+         <path d="M0 0L1440 0L1440 56L0 56L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip5)"/>
          <g transform="translate(12, 12)">
-           <rect width="16" height="36" rx="8" ry="8" fill="#291C0F"/>
+           <rect width="67" height="32" rx="16" ry="16" fill="#291C0F"/>
            <g transform="translate(8, 8)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FF8400" xml:space="preserve"><tspan x="0" y="13.04">Active</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FF8400" xml:space="preserve"><tspan x="0" y="13.09">Active</tspan></text>
            </g>
          </g>
-         <g transform="translate(160, 8)">
+         <g transform="translate(160, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Pathfinder Neo</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Pathfinder Neo</tspan></text>
            </g>
          </g>
-         <g transform="translate(400, 8)">
+         <g transform="translate(400, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Compact model for short-range geological missions.</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Compact model for short-range geological missions.</tspan></text>
            </g>
          </g>
-         <g transform="translate(1200, 8)">
+         <g transform="translate(1200, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Sol 519</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Sol 519</tspan></text>
            </g>
          </g>
        </g>
-       <g transform="translate(0, 224)">
-         <path d="M0 0L1440 0L1440 60L0 60L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip6)"/>
+       <g transform="translate(0, 212)">
+         <path d="M0 0L1440 0L1440 56L0 56L0 0Z" fill="none" stroke="#2E2E2E" stroke-width="2" clip-path="url(#clip6)"/>
          <g transform="translate(12, 12)">
-           <rect width="16" height="36" rx="8" ry="8" fill="#2E2E2E"/>
+           <rect width="109" height="32" rx="16" ry="16" fill="#2E2E2E"/>
            <g transform="translate(8, 8)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.04">Maintenance</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.09">Maintenance</tspan></text>
            </g>
          </g>
-         <g transform="translate(160, 8)">
+         <g transform="translate(160, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Spirit-9</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Spirit-9</tspan></text>
            </g>
          </g>
-         <g transform="translate(400, 8)">
+         <g transform="translate(400, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">Completed mapping of Sector D-12 successfully.</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">Completed mapping of Sector D-12 successfully.</tspan></text>
            </g>
          </g>
-         <g transform="translate(1200, 8)">
+         <g transform="translate(1200, 6)">
            <g transform="translate(12, 12)">
-             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.8">—</tspan></text>
+             <text font-family="JetBrains Mono" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.62">—</tspan></text>
            </g>
          </g>
        </g>
  ⋮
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

at file out/changelog.fig, line 51, column 18, char 867: expected "…    \"value\": \"\\\"⟨S⟩1:1\\\"\",", got "…    \"value\": \"\\\"⟨0⟩:1\\\"\","

file out/changelog.fig:

```diff
  ⋮
     "pluginData": [
      {
       "pluginID": "pairdraw",
-      "value": "\"S1:1\"",
+      "value": "\"0:1\"",
       "key": "documentId"
      }
     ],
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 2
     },
     "phase": "CREATED",
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 3
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 2
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 4
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 5
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "\""
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 6
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "#"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 7
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "$"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 8
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 7
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 9
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 7
      },
      "position": "\""
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 10
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "%"
  ⋮
      "entries": [
       {
        "id": {
-        "sessionID": S1,
+        "sessionID": 0,
         "localID": 2130706432
        },
        "position": "!"
       },
       {
        "id": {
-        "sessionID": S1,
+        "sessionID": 0,
         "localID": 2130706433
        },
        "position": "\""
  ⋮
      "entries": [
       {
        "id": {
-        "sessionID": S1,
+        "sessionID": 0,
         "localID": 2130706432
        },
        "trackSize": {
  ⋮
       },
       {
        "id": {
-        "sessionID": S1,
+        "sessionID": 0,
         "localID": 2130706433
        },
        "trackSize": {
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 11
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 10
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 12
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 11
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 13
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 10
      },
      "position": "\""
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 14
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 13
      },
      "position": "!"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 15
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 3
      },
      "position": "&"
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 16
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 15
      },
      "position": "!"
  ⋮
   "fontsJSON": "[]",
   "thumbnail": {
    "width": 512,
-   "height": 336
+   "height": 302
   }
  }
```

### import-prose

Arguments: `import rust/parity/fixtures/negative-prose.txt -o out/prose.fig`

at file out/prose.fig, line 51, column 18, char 865: expected "…    \"value\": \"\\\"⟨S⟩1:1\\\"\",", got "…    \"value\": \"\\\"⟨0⟩:1\\\"\","

file out/prose.fig:

```diff
  ⋮
     "pluginData": [
      {
       "pluginID": "pairdraw",
-      "value": "\"S1:1\"",
+      "value": "\"0:1\"",
       "key": "documentId"
      }
     ],
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 2
     },
     "phase": "CREATED",
  ⋮
    },
    {
     "guid": {
-     "sessionID": S1,
+     "sessionID": 0,
      "localID": 3
     },
     "phase": "CREATED",
     "parentIndex": {
      "guid": {
-      "sessionID": S1,
+      "sessionID": 0,
       "localID": 2
      },
      "position": "!"
  ⋮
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
