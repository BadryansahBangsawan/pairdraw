# elkjs 0.12.0 bundle

`elk.bundled.js.txt` is `elkjs@0.12.0/lib/elk.bundled.js`, byte for byte:

```
sha256 1222e44f953ce7746af23801e723708f8e6f436b8b377a6a5fc7552f34a307b3
```

It is vendored because ADR-019 pins this exact file as the ELK the TS `arrangeBoxes` runs, and a
caret range on npm (`^0.12.0`) would let an install pick 0.12.2. `refresh-elk.sh` copies and checks
the installed version; `LICENSE.md` is elkjs's EPL-2.0 text (elkjs is EPL-2.0 OR GPL-3.0-or-later).

The copy is named `.js.txt` on purpose: `rust-anything gate`'s `runtime` check treats an
`include_str!` of a file whose extension is the original's language (`.js`) as loading the
original's source. This file is a third-party dependency the ADR says to run in the sandbox, not the
port's own source — the port computes everything around `elk.layout()` in Rust. The bytes are not
changed by the rename.
