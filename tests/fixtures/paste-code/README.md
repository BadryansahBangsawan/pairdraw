# Paste code fixtures

Inputs the paste-code path is designed and tested against. `feat-paste-code.SPEC.md` names the
expected layer tree for each.

| File                                                                   | Source                                               | Provenance                                                                                                                                                                                                                                |
| ---------------------------------------------------------------------- | ---------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `card-usage.tsx`                                                       | https://ui.shadcn.com/docs/components/card           | Captured 2026-11-25: the docs page's usage snippet, wrapped in `CardDemo` so it is a pasteable component.                                                                                                                                 |
| `card-source.tsx`                                                      | https://ui.shadcn.com/r/styles/new-york-v4/card.json | Captured 2026-11-25: the registry's `card.tsx` verbatim. Its `cn()`, `{...props}`, `React.ComponentProps` are the realistic degradation case.                                                                                             |
| `login-page.tsx`                                                       | https://ui.shadcn.com/blocks                         | Captured 2026-11-25, `login` block: real shadcn + Tailwind v4 code with an unknown `LoginForm` component and a lucide icon.                                                                                                               |
| `theme-shadcn-globals.css`                                             | https://ui.shadcn.com/docs/theming                   | Captured 2026-11-25 verbatim: the shadcn `globals.css` whose `@theme inline` gives `bg-card`, `bg-primary`, and the radius scale their meaning. Without it those classes compile to nothing.                                              |
| `v0-pricing-cards.tsx`                                                 | —                                                    | Written from the v0/shadcn output idiom (`@/components/ui/*`, `cn()`, a `Plan[]` constant, `map()` over it, a `usePlans()` hook with no source). No verbatim v0 capture: v0 needs an account, and its editor is not readable without one. |
| `plain-changelog.html`                                                 | —                                                    | Written: a plain HTML + CSS fragment with a `<style>` block, flex, grid, an `<img>`, and a link, for the path that needs no Tailwind.                                                                                                     |
| `paper-tailwind.tsx`                                                   | —                                                    | Paper "Copy as Tailwind" shape, derived. See the evidence gap below.                                                                                                                                                                      |
| `paper-react-css.tsx`                                                  | —                                                    | Paper "Copy as React CSS" shape, derived. See the evidence gap below.                                                                                                                                                                     |
| `negative-prose.txt` `negative-typescript.txt` `negative-css-only.css` | —                                                    | Text that must keep pasting as a text layer.                                                                                                                                                                                              |

## Evidence gap: Paper's own output

Paper publishes the contract but not a sample: the docs say a selection copies as "React with CSS"
or as "Tailwind" (`docs/support`, `⌥R` / `⌥T`), and their MCP `get_jsx({ nodeId, format:
"tailwind" })` "returns JSX as a string" (documented in `paper.design/docs/mcp` and quoted by
https://piazr.github.io/the-agentic-designer/chapters/12.html). Every public example of the output
is a screenshot or a video, and the editor needs an account.

The two Paper fixtures therefore follow the documented shape — JSX with Tailwind utility classes,
and JSX with computed CSS in `style={{…}}` objects, both with exact pixel values from the canvas —
not a captured export. Phase 2 must re-check them against a real Paper copy if one becomes
available; a mismatch changes sizes, not the pipeline.

The same gap applies to Lovable: `login-page.tsx` is real, published, Tailwind v4 code in
the idiom Lovable emits (shadcn components, `bg-muted`, `bg-primary`, `max-w-sm`), and stands in for
a Lovable hero.
