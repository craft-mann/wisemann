# WiseMann design package

Drop this folder into the WiseMann repo as `design/`, and copy `CLAUDE.md` to the repo root (or merge it into yours). Claude Code then has everything it needs to build UI that matches the design system.

```
design/
  DESIGN.md                 brand book and UI contract (start here)
  CLAUDE.md                 short rules for Claude Code (copy to repo root)
  gen.py                    single source of truth → regenerates everything below
  logo.py                   regenerates logo SVGs (needs fonttools + Space Grotesk woff2)
  tokens/tokens.json        tokens, Claude Design System list format
  tokens/tokens.dtcg.json   tokens, W3C Design Tokens format (Style Dictionary, Figma Tokens…)
  tokens/contrast-report.txt  54 WCAG checks, light + dark
  css/tokens.css            --wm-* variables, light/dark/system, @font-face, type classes
  css/components.css        wm-* component classes
  rust/tokens.rs            Palette (LIGHT/DARK), space, radius, size, motion, font, text
  rust/icons.rs             Icon enum (63) + icon_svg(icon, size)
  icons/*.svg               63 icons, 24 px grid, 1.75 stroke, currentColor
  icons/categories.json     icon groups
  logo/*.svg                mark, wordmark, lockup (ink + paper), app icon (1024 + small)
  fonts/*.woff2             Nunito, Nunito Sans, JetBrains Mono — latin + vietnamese (OFL 1.1)
  i18n/en/main.ftl          English UI strings (Fluent)
  i18n/vi/main.ftl          Vietnamese UI strings (Fluent)
  examples/                 Leptos and Dioxus snippets using the classes
```

## Regenerate

```sh
python3 design/gen.py design      # tokens.css, tokens.rs, icons.rs, icons/, tokens/*.json, contrast report
```

The script stops nothing on a contrast failure but writes `FAIL` lines to `tokens/contrast-report.txt`; check it after any colour change.

## App icon for Tauri

```sh
cargo tauri icon design/logo/wisemann-app-icon.svg   # writes icons/ for every platform
```

For tray and 16–32 px uses, use `wisemann-app-icon-small.svg`.

## Licences

Code and tokens: Apache-2.0, like the rest of CraftMann. Fonts: SIL Open Font License 1.1 (see `fonts/LICENSE-*.txt`). The owl mark and the WiseMann name are the project's identity; keep them unmodified.
