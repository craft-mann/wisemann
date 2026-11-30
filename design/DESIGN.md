# WiseMann design system

WiseMann is a free, open-source desktop app from the [CraftMann](https://www.craftmann.app/) studio. You give it your documents, ask questions in plain words, and get answers that show exactly where each fact came from. It runs entirely on your computer. This is its brand book and UI contract: every screen, and every line of UI code Claude Code writes, follows it.

**Who it's for.** People in back offices (finance, HR, legal assistants, operations, admin) who work with piles of documents and aren't technical. They should feel welcome, never tested. Anything that sounds like engineering (models, indexes, tokens) is explained in everyday words or kept in Settings.

**The name.** "Wise" says what it does; "Mann" marks it as part of the CraftMann family, alongside CaptureMann. The owl, in reading glasses with a book open, is the wise friend who has read all your files.

## Principles

1. **Friendly first.** Warm colours, round shapes, big readable text, and a helpful owl. A first-time user should know what to do within five seconds of any screen.
2. **Cited or silent.** Every claim links to the exact passage it came from. When the documents don't answer, WiseMann says "Not found in your documents" kindly and suggests a next step. It never guesses.
3. **Sunny, not noisy.** Cream backgrounds and teal actions do the work; sunshine and coral bring joy in small doses (the owl's eyes, tips, celebrations, illustrations). One bright accent per area, never a rainbow.
4. **Private and calm.** Everything stays on the computer. Say so once, plainly; don't decorate it with warnings.
5. **Plain words.** Short sentences, everyday verbs, no jargon on the main screens.

## Logo

| File | Use |
| --- | --- |
| `logo/wisemann-lockup.svg` | Owl + wordmark ("Wise" in ink, "Mann" in deep teal). Default for headers and docs. |
| `logo/wisemann-lockup-light.svg` | On dark grounds ("Mann" in sunshine). |
| `logo/wisemann-mark.svg` | The full-colour owl. Sidebar, about box, empty states. |
| `logo/wisemann-mark-mono.svg` / `-mono-light.svg` | One-colour owl for print, stamps, small sizes on busy grounds. |
| `logo/wisemann-wordmark.svg` / `-light.svg` | Wordmark alone, outlined Nunito 800. |
| `logo/wisemann-app-icon.svg` | App icon, 1024 master: sunshine tile, soft sun disc, teal owl. |
| `logo/wisemann-app-icon-small.svg` | 16–32 px: no sun disc, bigger owl. Favicon, Dock at small sizes. |
| `logo/wisemann-menubar-template.svg` | macOS menu bar template image (black, the system tints it). |

- The owl is a scholar: a rounded teal body with soft ear tufts, round ink reading glasses over sunshine eyes, a small coral beak, and an open book held in both wings with a sunshine bookmark. No feet, no spread wings: that keeps it clearly apart from other owl mascots (Duolingo in particular). Never redraw, recolour, stretch, or add effects.
- Clear space around the owl is half its width. Minimum size: 16 px (mark), 120 px wide (lockup).
- The wordmark is always "WiseMann": one word, capital W and M.
- The owl may appear as a small helper in empty states and tips; it never talks in speech bubbles and never covers content.

## Colour

Two themes, `light` and `dark`, switched by `data-theme` on the root element (System follows the OS through `prefers-color-scheme`).

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `bg-canvas` | #FFF9F0 | #0F1F24 | Window background (warm cream) |
| `bg-surface` | #FFFFFF | #152A30 | Cards, panels, inputs |
| `bg-subtle` | #FFF1DD | #1C353C | Hover rows, wells |
| `bg-sidebar` / `-active` | #FFFFFF / #DDF4F0 | #132629 / #20434A | Light sidebar, teal selection |
| `text-primary` | #17302F | #EEF6F4 | Body and headings |
| `text-secondary` | #44504F | #B8CBC8 | Descriptions |
| `text-muted` | #5A6665 | #93A9A6 | Captions, placeholders |
| `brand-teal` | #0E9F8E | #2BC2AC | The owl, illustrations, composer border. Not for text |
| `accent` | #08776B | #3CCFB9 | Buttons, links, focus, citations (AA with white text) |
| `accent-soft` / `accent-text` | #DDF4F0 / #075F55 | #133F3E / #8DE8DA | Citation chips, question bubbles, selected rows |
| `sun` / `sun-soft` / `sun-text` | #FFC83D / #FFF2C7 / #7A5200 | #FFD15C / #3A3113 / #FFDF8A | Highlights, tips, celebrations, owl eyes |
| `coral` / `coral-soft` / `coral-text` | #FF7A59 / #FFE5DC / #A8381B | #FF9A80 / #40231C / #FFB8A6 | Illustrations, "new" dots, playful tiles |
| `success` / `-soft` | #1E7A45 / #E2F5EA | #6FDCA2 / #123526 | Ready, up to date |
| `warning` / `-soft` | #8A4B00 / #FFF0CC | #FFC861 / #3A2C0B | Needs attention |
| `danger` / `-soft` | #B42318 / #FDE4E1 | #FF9B90 / #43191A | Errors, destructive actions |
| `highlight` | #FFE58A | #5C4A14 | The cited passage in a source |

The full list (33 tokens with usage notes) is in `tokens.json`. Rules:

- Use tokens, never hex values, in UI code: `var(--wm-accent)`.
- Teal means "do this" or "this is a source". Sunshine means "good news" or "tip". Coral is decoration only, never a status.
- Bright `brand-teal`, `sun` and `coral` fail text contrast on cream; use their `-text` partners for words.
- A state colour always comes with a word or icon.
- Every text pair used in the UI meets WCAG AA (4.5:1) in both themes; control borders and icons meet 3:1. `tokens/contrast-report.txt` in the code package checks 64 pairs.

## Typography

| Family | Stack | Use |
| --- | --- | --- |
| Display | Nunito 700–800 | Screen titles, headings, the wordmark: rounded and friendly |
| Sans | Nunito Sans 400–700 | All UI and reading text |
| Mono | JetBrains Mono 400 | File paths and shortcuts only |

All three are SIL OFL 1.1 and cover Vietnamese. **Ship the font files with the app** (`fonts/`, subset per script with `unicode-range`); never load fonts from a CDN.

| Style | Size / line | Weight | Use |
| --- | --- | --- | --- |
| `display` | 34 / 42 | 800 | Welcome and empty-state titles |
| `title` | 26 / 34 | 800 | Screen title (collection name) |
| `heading` | 18 / 26 | 700 | Section headings |
| `subheading` | 16 / 24 | 700 | Card titles |
| `body-lg` | 16 / 26 | 400 | Answers |
| `body` | 15 / 24 | 400 | Default UI text (a size up for comfortable reading) |
| `label` | 15 / 22 | 600 | Buttons, nav, form labels |
| `small` | 13 / 20 | 400 | Helper text, metadata |
| `caption` | 12 / 16 | 400 | Counts, timestamps |
| `overline` | 12 / 16 | 700, +0.06em, uppercase | Sidebar group labels |
| `mono` | 13 / 20 | 400 | Paths, shortcuts |

Each style is a CSS class `wm-text-<name>`. Vietnamese gets 2 px more line height on body styles (`:lang(vi)`). Set `lang` on the root element.

## Space, shape, size

- **Spacing**: 4 px scale, `space-1` 4 to `space-12` 48.
- **Radius** (rounder for friendliness): `radius-sm` 8 · `radius-md` 12 (buttons, inputs) · `radius-lg` 16 (cards) · `radius-xl` 20 (composer, bubbles) · `radius-2xl` 24 (dialogs) · `radius-full`.
- **Controls** (bigger targets): 36 px compact · 44 px default · 52 px primary call to action.
- **Layout**: light sidebar 248 px (64 collapsed), source panel 340 px, answer column max 760 px, screen padding 32 px. Minimum window 960 × 640.
- **Elevation**: soft. Cards carry `shadow-card`, a gentle lift; menus and toasts `shadow-popover`; dialogs `shadow-dialog`.
- **Motion**: 120 ms hover, 180 ms toggles, 280 ms dialogs, `ease-standard`. Small celebratory moments (first answer, collection ready) may use a 400 ms bounce on the owl, once. Respect `prefers-reduced-motion`.

## Iconography

63 icons on a 24 px grid, 1.75 stroke, round caps and joins, `currentColor`; the brand icon is a solid one-colour `owl` (glasses and book cut out). Files: `icons/*.svg`; in Rust: `icons::Icon` and `icon_svg(Icon::Search, 20)`.

- Sizes: 16 px in chips, 20 px default, 24 px in navigation and empty states.
- Icons in coloured tiles (`wm-tile`, `--sun`, `--coral`) make cards friendlier: use them for hardware, stats, and empty states.
- Icon-only buttons need an `aria-label` and a tooltip.

## Components

Every component is a CSS class in `components.css`, built only from tokens.

| Component | Class | Notes |
| --- | --- | --- |
| App shell | `wm-app`, `wm-main`, `wm-main__header`, `wm-main__body` | Sidebar + main + optional source panel |
| Sidebar | `wm-sidebar`, `wm-nav-item`, `wm-sidebar__label`, `wm-sidebar__footer` | Light; current item teal tint, `aria-current="page"` |
| Button | `wm-btn` + `--primary` `--sun` `--ghost` `--danger` `--sm` `--lg` `--icon` | One primary per screen; `--sun` for celebratory actions only |
| Field | `wm-field`, `wm-input`, `wm-select`, `wm-textarea`, `wm-search` | Error: `aria-invalid="true"` + `wm-field__error` |
| Switch, radio card, segmented | `wm-switch`, `wm-radio-card`, `wm-segmented` | Settings, model picker, theme and language |
| Badge | `wm-badge` + `--accent` `--success` `--warning` `--danger` `--sun` `--coral` | Always a word |
| Tile | `wm-tile` + `--sun` `--coral` | 40 px icon tile on cards |
| Tip | `wm-tip` | Sunny hint box with the owl or a lightbulb icon |
| Citation | `wm-citation` | Numbered chip inline in an answer |
| Question / answer | `wm-question`, `wm-answer`, `wm-answer--not-found` | Question bubble teal-tinted; streaming: `aria-busy="true"` |
| Composer | `wm-composer` | Teal border, Enter sends |
| Source card | `wm-source` | Cited passage highlighted in `<mark>` |
| Banner, progress, empty state | `wm-banner`, `wm-progress`, `wm-spinner`, `wm-skeleton`, `wm-empty` | Empty states show the owl or a sunny icon tile |
| Table, tabs, dialog, menu, toast, tooltip | `wm-table`, `wm-tabs`, `wm-dialog`, `wm-menu`, `wm-toast`, `wm-tooltip` | |

## Voice and content

- **Talk like a helpful colleague.** "Ask anything about Contracts 2026", "I couldn't find that in your documents", "All set! Your files are ready."
- **Everyday words on main screens**: "AI model" not "LLM", "reading your files" not "indexing", "search helper" not "embedding model". Technical names may appear in Settings › Models.
- **Sentence case**, verbs first on buttons, no "please", no "successfully", at most one exclamation mark per screen and only for good news.
- **Errors** say what happened and what to do, kindly: "WiseMann needs a bit more memory. Close a few apps, or switch to the lighter model."
- **English and Vietnamese** ship from day one (`i18n/en`, `i18n/vi`, Fluent). Vietnamese runs 20–30% longer: never truncate labels or fix widths on text.

## Accessibility

- Real elements: `<button>`, `<a href>`, `<label for>`, `<input>`.
- Keyboard reaches everything; visible 2 px teal focus ring.
- Answers stream into an `aria-live="polite"` region; a citation is a link to its source card.
- AA contrast for text, 3:1 for borders and icons, in both themes; colour never carries meaning alone.
- Respect reduced motion and the OS text size.
