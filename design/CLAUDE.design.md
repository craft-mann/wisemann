# WiseMann UI rules for Claude Code

Read `design/DESIGN.md` before changing any UI. These rules are the short version.

## Where things are

| Path | What |
| --- | --- |
| `design/DESIGN.md` | Brand book: principles, colour, type, components, voice |
| `design/css/tokens.css` | All `--wm-*` variables, light + dark, `@font-face` (generated) |
| `design/css/components.css` | `wm-*` component classes (hand-written, tokens only) |
| `design/rust/tokens.rs` | Same tokens as Rust consts (generated) |
| `design/rust/icons.rs` | `Icon` enum + `icon_svg()` (generated) |
| `design/icons/*.svg` | 63 icons (owl + 62 stroke icons), 24 px |
| `design/logo/*.svg` | Mark, wordmark, lockup, app icon |
| `design/fonts/*.woff2` | Nunito, Nunito Sans, JetBrains Mono (OFL), latin + vietnamese subsets |
| `design/i18n/{en,vi}/main.ftl` | Every UI string (Fluent) |
| `design/tokens/*.json` | Token sources for tools (artifact list format + W3C DTCG) |
| `design/gen.py` | Generates tokens.css, tokens.rs, icons.rs, icons, JSON. Edit this, then `python3 design/gen.py design` |

## Rules

1. **Tokens only.** Never write a hex colour, px font size or ad-hoc spacing in a view. Use a class from `components.css` or a `var(--wm-*)`. If something is missing, add a token in `gen.py` and regenerate; don't inline a one-off.
2. **Components first.** Build screens from `wm-*` classes. A new component gets a class in `components.css` and a row in the component table in `DESIGN.md`.
3. **No hard-coded strings.** Every visible string comes from `i18n/*/main.ftl` through Fluent (`fluent-bundle` / `fluent-templates`). Add the key to **both** `en` and `vi` in the same change.
4. **Theme** is `data-theme="light|dark"` on `<html>`, or removed for System. The sidebar is light in light theme and deep teal in dark. Test every screen in both themes.
5. **Language** is `lang="en|vi"` on `<html>`. Vietnamese is longer: no fixed widths on text, let rows wrap.
6. **Icons** come from `icons.rs` (`icon_svg(Icon::Folder, 20)`). Icon-only buttons need `aria-label`.
7. **Accessibility**: real `<button>`/`<a>`/`<label>`; state through `aria-*` attributes (`aria-current`, `aria-selected`, `aria-busy`, `aria-invalid`, `aria-checked`), which the CSS already styles.
8. **Offline**: fonts and icons are bundled. Never add a CDN, web font or remote image.
9. **Citations**: an answer without citations renders as `wm-answer--not-found` with the "not found" copy. Never show uncited model text as an answer.
10. **Don't edit generated files** (`tokens.css`, `tokens.rs`, `icons.rs`, `icons/*.svg`, `tokens/*.json`). Change `gen.py`.

## Loading the CSS

Tauri serves the frontend from `dist/`. Copy `design/css`, `design/fonts` into it (Trunk: `<link data-trunk rel="css" href="design/css/tokens.css"/>` then `components.css`; Dioxus: `asset!("/design/css/tokens.css")`). `tokens.css` points at fonts as `../fonts/<file>`, so keep `css/` and `fonts/` side by side.
