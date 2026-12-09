# App replay

Build: `sh rust/parity/ts-cli.sh`

Passed: 725/731

Fallback rate: not reported by this build

## Distinct differences

| Cases | Id | Where | Kind |
| ---: | --- | --- | --- |
| 2 | `4892d381` | `stdout` | text |
| 1 | `5e450b53` | `file out/simple.fig` | binary |
| 1 | `e43727c8` | `file out/pensimple-svg.svg` | text |
| 1 | `4c9c9905` | `file out/changelog.fig` | binary |
| 1 | `dce0cfca` | `file out/prose.fig` | binary |
| 1 | `9a02bfb3` | `file out/paper.fig` | binary |
| 1 | `462688e8` | `file out/login.fig` | binary |

## Failing cases

### export-fig-from-pen

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f fig -o out/simple.fig`

at stdout, line 1, column 37, char 36: expected "…/simple.fig (58.⟨7⟩ KB)", got "…/simple.fig (58.⟨8⟩ KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/simple.fig (58.7 KB)
+ ✓ Exported [CWD]/out/simple.fig (58.8 KB)
  ✓ Target: whole document
```

at file out/simple.fig (binary), length 60137 expected, 60175 got

file out/simple.fig:

```diff
binary content differs (60137 bytes expected, 60175 bytes got)
```

### export-svg-pensimple

Arguments: `export rust/parity/fixtures/pencil_simple.pen -f svg -o out/pensimple-svg.svg`

at stdout, line 1, column 41, char 40: expected "…simple-svg.svg (⟨7⟩.2 KB)", got "…simple-svg.svg (⟨8⟩.3 KB)"

stdout:

```diff
- ✓ Exported [CWD]/out/pensimple-svg.svg (7.2 KB)
+ ✓ Exported [CWD]/out/pensimple-svg.svg (8.3 KB)
  ✓ Target: first page
```

at file out/pensimple-svg.svg, line 61, column 112, char 2823: expected "… x=\"0\" y=\"13.87\"⟨>⟩Aurora Scout</ts…", got "… x=\"0\" y=\"13.87\"⟨ ⟩font-family=\"Gei…"

file out/pensimple-svg.svg:

```diff
  ⋮
          </g>
          <g transform="translate(160, 8)">
            <g transform="translate(12, 12)">
-             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87">Aurora Scout</tspan></text>
+             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87" font-family="Geist">Aur</tspan><tspan x="22.43" y="13.87">o</tspan><tspan x="30.45" y="13.87" font-family="Geist">ra</tspan><tspan x="42.91" y="13.87"> S</tspan><tspan x="55.37" y="13.87" font-family="Geist">c</tspan><tspan x="63.01" y="13.87">o</tspan><tspan x="71.04" y="13.87" font-family="Geist">ut</tspan></text>
            </g>
          </g>
          <g transform="translate(400, 8)">
            <g transform="translate(12, 12)">
-             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87">Lightweight rover ideal for high-speed reconnaissance.</tspan></text>
+             <text font-family="Geist" font-size="14" fill="#FFFFFF" xml:space="preserve"><tspan x="0" y="13.87" font-family="Geist">Lightweight</tspan><tspan x="74.98" y="13.87"> </tspan><tspan x="78.48" y="13.87" font-family="Geist">r</tspan><tspan x="83.79" y="13.87">o</tspan><tspan x="91.81" y="13.87" font-family="Geist">ver</tspan><tspan x="111.97" y="13.87"> </tspan><tspan x="115.47" y="13.87" font-family="Geist">idea</tspan><tspan x="142.56" y="13.87">l </tspan><tspan x="149.8" y="13.87" font-family="Geist">f</tspan><tspan x="155.33" y="13.87">o</tspan><tspan x="163.35" y="13.87" font-family="Geist">r</tspan><tspan x="168.66" y="13.87"> </tspan><tspan x="172.16" y="13.87" font-family="Geist">high-speed</tspan><tspan x="244.68" y="13.87"> </tspan><tspan x="248.18" y="13.87" font-family="Geist">rec</tspan><tspan x="268.28" y="13.87">o</tspan><tspan x="276.3" y="13.87" font-family="Geist">nnaissance.</tspan></text>
            </g>
          </g>
          <g transform="translate(1200, 8)">
  ⋮
```

### import-html

Arguments: `import rust/parity/fixtures/plain-changelog.html -o out/changelog.fig --json`

at file out/changelog.fig (binary), length 56928 expected, 56927 got

file out/changelog.fig:

```diff
binary content differs (56928 bytes expected, 56927 bytes got)
```

### import-prose

Arguments: `import rust/parity/fixtures/negative-prose.txt -o out/prose.fig`

at file out/prose.fig (binary), length 30179 expected, 30182 got

file out/prose.fig:

```diff
binary content differs (30179 bytes expected, 30182 bytes got)
```

### import-tsx-tailwind

Arguments: `import rust/parity/fixtures/paper-tailwind.tsx -o out/paper.fig --json`

at file out/paper.fig (binary), length 44710 expected, 44712 got

file out/paper.fig:

```diff
binary content differs (44710 bytes expected, 44712 bytes got)
```

### import-tsx

Arguments: `import rust/parity/fixtures/login-page.tsx -o out/login.fig --json`

at file out/login.fig (binary), length 35820 expected, 35819 got

file out/login.fig:

```diff
binary content differs (35820 bytes expected, 35819 bytes got)
```
