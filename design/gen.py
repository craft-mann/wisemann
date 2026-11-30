"""WiseMann design tokens: single source of truth -> every output format.

Outputs (under OUT):
  tokens/tokens.json        Design System artifact list format
  tokens/tokens.dtcg.json   W3C Design Tokens (DTCG) format
  css/tokens.css            CSS custom properties, light + dark
  css/components.css        wm-* component classes
  rust/tokens.rs            Rust constants (palettes, spacing, radius, type, motion)
  rust/icons.rs             Icon SVG bodies as Rust consts + helper
  icons/*.svg               24px stroke icon set
"""
import json, os, sys, colorsys

OUT = sys.argv[1]
for d in ["tokens", "css", "rust", "icons"]:
    os.makedirs(os.path.join(OUT, d), exist_ok=True)

# ---------------------------------------------------------------- colour
# name: (light, dark, usage)
COLORS = [
    ("bg-canvas",          "#FFF9F0", "#0F1F24", "Window background: warm cream, deep teal-navy in dark."),
    ("bg-surface",         "#FFFFFF", "#152A30", "Cards, answer panel, source panel, inputs."),
    ("bg-subtle",          "#FFF1DD", "#1C353C", "Hovered rows, wells, disabled fields."),
    ("bg-sidebar",         "#FFFFFF", "#132629", "The sidebar: light in light theme."),
    ("bg-sidebar-hover",   "#FFF4E3", "#1C353C", "Hovered sidebar item."),
    ("bg-sidebar-active",  "#DDF4F0", "#20434A", "Selected sidebar item: teal tint."),
    ("border-default",     "#F0E3CF", "#26414A", "Hairlines around cards, tables, panels."),
    ("border-strong",      "#86928F", "#67858C", "Input and button outlines (3:1 on surface)."),
    ("text-primary",       "#17302F", "#EEF6F4", "Body text and headings."),
    ("text-secondary",     "#44504F", "#B8CBC8", "Supporting text, descriptions."),
    ("text-muted",         "#5A6665", "#93A9A6", "Captions, metadata, placeholders."),
    ("text-on-sidebar",    "#17302F", "#EEF6F4", "Text on bg-sidebar."),
    ("text-on-sidebar-muted", "#5A6665", "#A3B8B5", "Counts and labels on bg-sidebar."),
    ("brand-teal",         "#0E9F8E", "#2BC2AC", "The owl and illustrations. Not for text on light grounds."),
    ("accent",             "#08776B", "#3CCFB9", "Primary actions, links, focus, citation markers."),
    ("accent-hover",       "#086559", "#67DCC9", "Hover and pressed state of accent."),
    ("accent-soft",        "#DDF4F0", "#133F3E", "Citation chips, selected rows, question bubbles."),
    ("accent-text",        "#075F55", "#8DE8DA", "Text and icons on accent-soft."),
    ("on-accent",          "#FFFFFF", "#0F1F24", "Text and icons on accent."),
    ("sun",                "#FFC83D", "#FFD15C", "Sunshine: owl eyes, highlights, celebratory moments."),
    ("sun-soft",           "#FFF2C7", "#3A3113", "Sunny tiles and tips."),
    ("sun-text",           "#7A5200", "#FFDF8A", "Text on sun-soft."),
    ("coral",              "#FF7A59", "#FF9A80", "Coral: illustrations, new-item dots. Not for body text."),
    ("coral-soft",         "#FFE5DC", "#40231C", "Coral tiles and badges."),
    ("coral-text",         "#A8381B", "#FFB8A6", "Text on coral-soft."),
    ("success",            "#1E7A45", "#6FDCA2", "Up to date, indexed, saved."),
    ("success-soft",       "#E2F5EA", "#123526", "Background of success badges and banners."),
    ("warning",            "#8A4B00", "#FFC861", "Needs attention: OCR needed, slow model."),
    ("warning-soft",       "#FFF0CC", "#3A2C0B", "Background of warning badges and banners."),
    ("danger",             "#B42318", "#FF9B90", "Errors, failed files, destructive actions."),
    ("danger-soft",        "#FDE4E1", "#43191A", "Background of error badges and banners."),
    ("highlight",          "#FFE58A", "#5C4A14", "The cited passage inside a source preview."),
    ("scrim",              "#17302F66", "#000000A6", "Behind dialogs."),
]

def hex_to_rgb(h):
    h = h.lstrip("#")[:6]
    return tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))

def lum(h):
    def ch(c):
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (ch(c) for c in hex_to_rgb(h))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b

def contrast(a, b):
    la, lb = sorted([lum(a), lum(b)], reverse=True)
    return (la + 0.05) / (lb + 0.05)

C = {n: {"light": l, "dark": d} for n, l, d, _ in COLORS}

# (fg, bg, minimum) pairs the UI actually uses
PAIRS = [
    ("text-primary", "bg-canvas", 4.5), ("text-primary", "bg-surface", 4.5), ("text-primary", "bg-subtle", 4.5),
    ("text-secondary", "bg-surface", 4.5), ("text-secondary", "bg-canvas", 4.5), ("text-secondary", "bg-subtle", 4.5),
    ("text-muted", "bg-surface", 4.5), ("text-muted", "bg-canvas", 4.5), ("text-muted", "bg-subtle", 4.5),
    ("text-on-sidebar", "bg-sidebar", 4.5), ("text-on-sidebar", "bg-sidebar-active", 4.5),
    ("text-on-sidebar-muted", "bg-sidebar", 4.5), ("text-on-sidebar-muted", "bg-sidebar-active", 4.5),
    ("brand-teal", "bg-canvas", 3.0), ("sun-text", "sun-soft", 4.5), ("coral-text", "coral-soft", 4.5),
    ("text-primary", "sun-soft", 4.5), ("text-primary", "accent-soft", 4.5), ("accent", "accent-soft", 4.5),
    ("accent", "bg-surface", 4.5), ("accent", "bg-canvas", 4.5),
    ("on-accent", "accent", 4.5), ("on-accent", "accent-hover", 4.5),
    ("accent-text", "accent-soft", 4.5),
    ("success", "success-soft", 4.5), ("warning", "warning-soft", 4.5), ("danger", "danger-soft", 4.5),
    ("success", "bg-surface", 4.5), ("warning", "bg-surface", 4.5), ("danger", "bg-surface", 4.5),
    ("text-primary", "highlight", 4.5),
    ("border-strong", "bg-surface", 3.0),
]

report = []
fail = False
for fg, bg, mn in PAIRS:
    for th in ("light", "dark"):
        r = contrast(C[fg][th], C[bg][th])
        ok = r >= mn
        fail |= not ok
        report.append(f"{'OK ' if ok else 'FAIL'} {th:5} {fg:22} on {bg:18} {r:5.2f} (min {mn})")
open(os.path.join(OUT, "tokens", "contrast-report.txt"), "w").write("\n".join(report) + "\n")

# ---------------------------------------------------------------- type
FONTS = {
    "display": "\"Nunito\", \"Nunito Sans\", system-ui, sans-serif",
    "sans": "\"Nunito Sans\", system-ui, -apple-system, \"Segoe UI\", sans-serif",
    "mono": "\"JetBrains Mono\", ui-monospace, \"SF Mono\", Consolas, monospace",
}
# name, family, size, line, weight, letterSpacing, usage, sample
TYPE = [
    ("Display", "display", [
        ("display", 34, 42, 800, "-0.01em", "Welcome and empty-state titles.", "Your documents, answered"),
        ("title", 26, 34, 800, "-0.01em", "Screen title: the collection name.", "Contracts 2026"),
        ("heading", 18, 26, 700, "0", "Section headings inside a screen.", "Sources"),
    ]),
    ("Text", "sans", [
        ("subheading", 16, 24, 700, "0", "Card titles, model names.", "Qwen3 14B"),
        ("body-lg", 16, 26, 400, "0", "Answers and long reading text.", "Two contracts leave liability uncapped."),
        ("body", 15, 24, 400, "0", "Default UI text.", "Watch this folder for changes"),
        ("label", 15, 22, 600, "0", "Buttons, nav items, form labels.", "Add folder"),
        ("small", 13, 20, 400, "0", "Helper text, table metadata.", "Page 14 · Section 9.2"),
        ("caption", 12, 16, 400, "0", "Timestamps, counts, footnotes.", "Updated 2 minutes ago"),
        ("overline", 12, 16, 700, "0.06em", "Sidebar group labels, uppercase.", "COLLECTIONS"),
    ]),
    ("Code", "mono", [
        ("mono", 13, 20, 400, "0", "Paths, model files, shortcuts.", "~/Documents/Legal/Contracts"),
    ]),
]

SPACE = [("space-0", 0, "No gap."), ("space-1", 4, "Icon to label."), ("space-2", 8, "Inside chips; between buttons."),
         ("space-3", 12, "Card inner gap; list item padding."), ("space-4", 16, "Card padding (compact)."),
         ("space-5", 20, "Card padding."), ("space-6", 24, "Between sections in a panel."),
         ("space-8", 32, "Screen side padding."), ("space-10", 40, "Large section gap."),
         ("space-12", 48, "Empty-state breathing room.")]
RADIUS = [("radius-sm", 8, "Badges, citation chips, kbd."), ("radius-md", 12, "Buttons, inputs, nav items."),
          ("radius-lg", 16, "Cards, source cards, banners."), ("radius-xl", 20, "Composer, chat bubbles."),
          ("radius-2xl", 24, "Dialogs."), ("radius-full", 999, "Pills, avatars, status dots.")]
SIZE = [("control-sm", "36px", "Compact buttons and inputs in tables."), ("control-md", "44px", "Default buttons and inputs."),
        ("control-lg", "52px", "Primary call to action, composer send."), ("sidebar-width", "248px", "Sidebar, expanded."),
        ("sidebar-collapsed", "64px", "Sidebar, collapsed to icons."), ("source-panel-width", "340px", "Right-hand source panel."),
        ("content-max", "760px", "Max width of the answer column."), ("icon-sm", "16px", "Icons in chips and small buttons."),
        ("icon-md", "20px", "Default icon size."), ("icon-lg", "24px", "Empty states and nav.")]
SHADOW = [("shadow-card", {"light": "0 1px 2px rgba(23,48,47,0.06), 0 4px 14px rgba(23,48,47,0.06)", "dark": "0 1px 2px rgba(0,0,0,0.3)"}, "Cards: a soft lift."),
          ("shadow-popover", {"light": "0 8px 24px rgba(23,48,47,0.14), 0 2px 6px rgba(23,48,47,0.08)",
                              "dark": "0 8px 24px rgba(0,0,0,0.5), 0 2px 6px rgba(0,0,0,0.4)"}, "Menus, tooltips, toasts."),
          ("shadow-dialog", {"light": "0 24px 64px rgba(23,48,47,0.20)", "dark": "0 24px 64px rgba(0,0,0,0.6)"}, "Dialogs.")]
MOTION = [("duration-fast", "120ms", "Hover, press."), ("duration-base", "180ms", "Panels, toggles."),
          ("duration-slow", "280ms", "Dialogs, sidebar collapse."),
          ("ease-standard", "cubic-bezier(0.2, 0, 0, 1)", "Most transitions."),
          ("ease-exit", "cubic-bezier(0.3, 0, 1, 1)", "Elements leaving.")]
ZINDEX = [("z-sidebar", "10", "Sidebar."), ("z-popover", "40", "Menus and tooltips."), ("z-dialog", "50", "Dialogs."), ("z-toast", "60", "Toasts.")]

FONT_FILES = []
for fam, slug, weights, subsets in [("Nunito Sans", "nunito-sans", [400, 600, 700], ["latin", "latin-ext", "vietnamese"]),
                                    ("Nunito", "nunito", [700, 800], ["latin", "latin-ext", "vietnamese"]),
                                    ("JetBrains Mono", "jetbrains-mono", [400], ["latin", "vietnamese"])]:
    for w in weights:
        for s in subsets:
            FONT_FILES.append((fam, f"{slug}-{s}-{w}-normal.woff2", w, s))
UNICODE = {
    "latin": "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+2074, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD",
    "latin-ext": "U+0100-02AF, U+0304, U+0308, U+0329, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF",
    "vietnamese": "U+0102-0103, U+0110-0111, U+0128-0129, U+0168-0169, U+01A0-01A1, U+01AF-01B0, U+0300-0301, U+0303-0304, U+0308-0309, U+0323, U+0329, U+1EA0-1EF9, U+20AB",
}

# ---------------------------------------------------------------- tokens.json (artifact list form)
ds = {
    "name": "WiseMann", "version": 1,
    "meta": {"source": "design/gen.py", "note": "Generated. Edit gen.py, not this file."},
    "color": {"themes": [{"id": "light", "name": "Light"}, {"id": "dark", "name": "Dark"}],
              "tokens": [{"name": n, "value": {"light": l.lower(), "dark": d.lower()}, "usage": u} for n, l, d, u in COLORS]},
    "type": {
        "fonts": [],
        "families": FONTS,
        "groups": [{"name": g, "family": fam, "styles": [
            {"name": n, "fontSize": f"{s}px", "lineHeight": f"{lh}px", "fontWeight": w,
             "letterSpacing": ls, "usage": u, "sample": smp} for n, s, lh, w, ls, u, smp in styles]}
            for g, fam, styles in TYPE],
    },
    "spacing": {"tokens": [{"name": n, "value": f"{v}px", "usage": u} for n, v, u in SPACE]},
    "radius": {"tokens": [{"name": n, "value": f"{v}px", "usage": u} for n, v, u in RADIUS]},
    "shadow": {"tokens": [{"name": n, "value": v, "usage": u} for n, v, u in SHADOW]},
    "size": {"tokens": [{"name": n, "value": v, "usage": u} for n, v, u in SIZE]},
    "zIndex": {"tokens": [{"name": n, "value": v, "usage": u} for n, v, u in ZINDEX]},
}
json.dump(ds, open(os.path.join(OUT, "tokens", "tokens.json"), "w"), indent=2, ensure_ascii=False)

# ---------------------------------------------------------------- DTCG
def dtcg():
    out = {"$description": "WiseMann design tokens (W3C DTCG). Generated by gen.py.",
           "color": {"light": {}, "dark": {}}, "font": {"family": {}}, "typography": {},
           "space": {}, "radius": {}, "size": {}, "shadow": {"light": {}, "dark": {}}, "motion": {}, "z": {}}
    for n, l, d, u in COLORS:
        out["color"]["light"][n] = {"$type": "color", "$value": l, "$description": u}
        out["color"]["dark"][n] = {"$type": "color", "$value": d, "$description": u}
    for k, v in FONTS.items():
        out["font"]["family"][k] = {"$type": "fontFamily", "$value": v}
    for g, fam, styles in TYPE:
        for n, s, lh, w, ls, u, _ in styles:
            out["typography"][n] = {"$type": "typography", "$description": u, "$value": {
                "fontFamily": "{font.family.%s}" % fam, "fontSize": f"{s}px", "lineHeight": f"{lh}px",
                "fontWeight": w, "letterSpacing": ls}}
    for n, v, u in SPACE: out["space"][n] = {"$type": "dimension", "$value": f"{v}px", "$description": u}
    for n, v, u in RADIUS: out["radius"][n] = {"$type": "dimension", "$value": f"{v}px", "$description": u}
    for n, v, u in SIZE: out["size"][n] = {"$type": "dimension", "$value": v, "$description": u}
    for n, v, u in SHADOW:
        out["shadow"]["light"][n] = {"$type": "shadow", "$value": v["light"], "$description": u}
        out["shadow"]["dark"][n] = {"$type": "shadow", "$value": v["dark"], "$description": u}
    for n, v, u in MOTION:
        out["motion"][n] = {"$type": "duration" if n.startswith("duration") else "cubicBezier", "$value": v, "$description": u}
    for n, v, u in ZINDEX: out["z"][n] = {"$type": "number", "$value": int(v), "$description": u}
    return out
json.dump(dtcg(), open(os.path.join(OUT, "tokens", "tokens.dtcg.json"), "w"), indent=2, ensure_ascii=False)

# ---------------------------------------------------------------- tokens.css
def css_tokens():
    L = ["/* WiseMann — generated from gen.py. Do not edit by hand. */", ""]
    for fam, f, w, sub in FONT_FILES:
        L.append(f"@font-face {{ font-family: \"{fam}\"; font-style: normal; font-weight: {w}; font-display: swap; "
                 f"src: url(\"../fonts/{f}\") format(\"woff2\"); unicode-range: {UNICODE[sub]}; }}")
    L += ["", ":root, [data-theme=\"light\"] {", "  color-scheme: light;"]
    L += [f"  --wm-{n}: {l};" for n, l, d, u in COLORS]
    L += [f"  --wm-{n}: {v['light']};" for n, v, u in SHADOW]
    L += ["}", "", "[data-theme=\"dark\"] {", "  color-scheme: dark;"]
    L += [f"  --wm-{n}: {d};" for n, l, d, u in COLORS]
    L += [f"  --wm-{n}: {v['dark']};" for n, v, u in SHADOW]
    L += ["}", "", "@media (prefers-color-scheme: dark) {", "  :root:not([data-theme=\"light\"]) {", "    color-scheme: dark;"]
    L += [f"    --wm-{n}: {d};" for n, l, d, u in COLORS]
    L += [f"    --wm-{n}: {v['dark']};" for n, v, u in SHADOW]
    L += ["  }", "}", "", ":root {"]
    L += [f"  --wm-font-{k}: {v};" for k, v in FONTS.items()]
    L += [f"  --wm-{n}: {v}px;" for n, v, u in SPACE]
    L += [f"  --wm-{n}: {v}px;" for n, v, u in RADIUS]
    L += [f"  --wm-{n}: {v};" for n, v, u in SIZE]
    L += [f"  --wm-{n}: {v};" for n, v, u in MOTION]
    L += [f"  --wm-{n}: {v};" for n, v, u in ZINDEX]
    L += ["}", "", "@media (prefers-reduced-motion: reduce) {", "  :root { --wm-duration-fast: 0ms; --wm-duration-base: 0ms; --wm-duration-slow: 0ms; }", "}", ""]
    L.append("/* Type styles: apply one class per text element. */")
    for g, fam, styles in TYPE:
        for n, s, lh, w, ls, u, _ in styles:
            extra = " text-transform: uppercase;" if n == "overline" else ""
            L.append(f".wm-text-{n} {{ font-family: var(--wm-font-{fam}); font-size: {s}px; line-height: {lh}px; "
                     f"font-weight: {w}; letter-spacing: {ls};{extra} }}")
    return "\n".join(L) + "\n"
open(os.path.join(OUT, "css", "tokens.css"), "w").write(css_tokens())

# ---------------------------------------------------------------- Rust
def rs_ident(n):
    return n.replace("-", "_").upper()

def rust_tokens():
    fields = [n.replace("-", "_") for n, *_ in COLORS]
    L = ["//! WiseMann design tokens. Generated by design/gen.py — do not edit by hand.",
         "//! The UI reads tokens as CSS custom properties (`--wm-*`, see css/tokens.css).",
         "//! Use these constants only where Rust needs a value directly: native window",
         "//! background, tray icon tint, canvas drawing, tests, or a non-webview renderer.",
         "", "#![allow(dead_code)]", "",
         "#[derive(Debug, Clone, Copy, PartialEq, Eq)]",
         "pub enum Theme { Light, Dark }", "",
         "impl Theme {",
         "    /// Value for the `data-theme` attribute on the root element.",
         "    pub const fn attr(self) -> &'static str { match self { Theme::Light => \"light\", Theme::Dark => \"dark\" } }",
         "    pub const fn palette(self) -> &'static Palette { match self { Theme::Light => &LIGHT, Theme::Dark => &DARK } }",
         "}", "",
         "/// Every colour token as a hex string (`#RRGGBB` or `#RRGGBBAA`).",
         "#[derive(Debug, Clone, Copy)]", "pub struct Palette {"]
    for (n, l, d, u) in COLORS:
        L.append(f"    /// {u}")
        L.append(f"    pub {n.replace('-', '_')}: &'static str,")
    L.append("}")
    for name, idx in (("LIGHT", 1), ("DARK", 2)):
        L += ["", f"pub const {name}: Palette = Palette {{"]
        L += [f"    {c[0].replace('-', '_')}: \"{c[idx]}\"," for c in COLORS]
        L.append("};")
    L += ["", "/// CSS variable name for a colour token, e.g. `var_name(\"accent\")` -> `--wm-accent`.",
          "pub fn var_name(token: &str) -> String { format!(\"--wm-{token}\") }", "",
          "pub mod space {", "    //! Spacing scale in px (4 px base)."]
    L += [f"    pub const {rs_ident(n.replace('space-', 'S'))}: u16 = {v}; // {u}" for n, v, u in SPACE]
    L += ["}", "", "pub mod radius {", "    //! Corner radii in px."]
    L += [f"    pub const {rs_ident(n.replace('radius-', '').replace('2xl', 'xxl'))}: u16 = {v}; // {u}" for n, v, u in RADIUS]
    L += ["}", "", "pub mod size {", "    //! Component sizes in px."]
    for n, v, u in SIZE:
        L.append(f"    pub const {rs_ident(n)}: u16 = {int(v.rstrip('px'))}; // {u}")
    L += ["}", "", "pub mod motion {", "    //! Durations in ms; easing as CSS strings."]
    for n, v, u in MOTION:
        if v.endswith("ms"):
            L.append(f"    pub const {rs_ident(n)}: u32 = {int(v[:-2])}; // {u}")
        else:
            L.append(f"    pub const {rs_ident(n)}: &str = \"{v}\"; // {u}")
    L += ["}", "", "pub mod font {", "    //! Font stacks. Ship the woff2 files in assets/fonts (OFL-1.1); never load from a CDN."]
    L += [f"    pub const {rs_ident(k)}: &str = r#\"{v}\"#;" for k, v in FONTS.items()]
    L += ["}", "", "pub mod text {", "    //! Type styles: (font stack, size px, line height px, weight). CSS class: `wm-text-<name>`.",
          "    pub struct Style { pub family: &'static str, pub size: u16, pub line_height: u16, pub weight: u16, pub class: &'static str }"]
    for g, fam, styles in TYPE:
        for n, s, lh, w, ls, u, _ in styles:
            L.append(f"    pub const {rs_ident(n)}: Style = Style {{ family: super::font::{rs_ident(fam)}, size: {s}, line_height: {lh}, weight: {w}, class: \"wm-text-{n}\" }}; // {u}")
    L += ["}", ""]
    return "\n".join(L)
open(os.path.join(OUT, "rust", "tokens.rs"), "w").write(rust_tokens())

# ---------------------------------------------------------------- icons
# 24x24, stroke 1.75, round caps/joins, no fill unless noted. currentColor.
OWL_24 = None
ICONS = {
    "owl": '<g transform="scale(0.375)" fill="currentColor" stroke="none"><path fill-rule="evenodd" d="M12.5 23 L12 10.5 Q12.1 8.9 13.6 9.6 L22.5 14 Q32 11.2 41.5 14 L50.4 9.6 Q51.9 8.9 52 10.5 L51.5 23 Q55 29 55 37 L55 46 Q55 58 32 58 Q9 58 9 46 L9 37 Q9 29 12.5 23 Z M15.6 28.5a7.4 7.4 0 1 0 14.8 0a7.4 7.4 0 1 0 -14.8 0Z M33.6 28.5a7.4 7.4 0 1 0 14.8 0a7.4 7.4 0 1 0 -14.8 0Z M12.8 45.2 Q22 42.2 31 45.4 L31 55.4 Q22 52.4 12.8 55.4 Z M33 45.4 Q42 42.2 51.2 45.2 L51.2 55.4 Q42 52.4 33 55.4 Z M29.4 34.2 L34.6 34.2 Q35 34.2 34.7 34.6 L32.4 38.2 Q32 38.8 31.6 38.2 L29.3 34.6 Q29 34.2 29.4 34.2 Z"/><circle cx="23.8" cy="29.1" r="2.6"/><circle cx="41.8" cy="29.1" r="2.6"/></g>',
    "search": '<circle cx="11" cy="11" r="7"/><path d="M20 20l-4.2-4.2"/>',
    "send": '<path d="M12 19V5"/><path d="M6 11l6-6 6 6"/>',
    "message": '<path d="M5 5h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-6l-4 3v-3H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z"/>',
    "history": '<path d="M4 12a8 8 0 1 0 2.3-5.7L4 8.5"/><path d="M4 4v4.5h4.5"/><path d="M12 8v4l3 2"/>',
    "folder": '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
    "folder-plus": '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M12 10.5v5M9.5 13h5"/>',
    "file": '<path d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M14 3v5h5"/>',
    "file-text": '<path d="M7 3h7l5 5v11a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"/><path d="M14 3v5h5"/><path d="M9 13h6M9 17h6"/>',
    "collection": '<path d="M4 7.5l8-4 8 4-8 4z"/><path d="M4 12l8 4 8-4"/><path d="M4 16.5l8 4 8-4"/>',
    "database": '<ellipse cx="12" cy="6" rx="7" ry="3"/><path d="M5 6v12c0 1.7 3.1 3 7 3s7-1.3 7-3V6"/><path d="M5 12c0 1.7 3.1 3 7 3s7-1.3 7-3"/>',
    "quote": '<path d="M5 7h5v5c0 3-1.6 5-4.5 6"/><path d="M14 7h5v5c0 3-1.6 5-4.5 6"/>',
    "external-link": '<path d="M14 4h6v6"/><path d="M20 4l-9 9"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>',
    "copy": '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
    "download": '<path d="M12 4v11"/><path d="M7 10l5 5 5-5"/><path d="M5 20h14"/>',
    "upload": '<path d="M12 20V9"/><path d="M7 14l5-5 5 5"/><path d="M5 4h14"/>',
    "compare": '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/>',
    "filter": '<path d="M4 5h16l-6 8v5l-4 2v-7z"/>',
    "calendar": '<rect x="4" y="5" width="16" height="15" rx="2"/><path d="M8 3v4M16 3v4M4 10h16"/>',
    "settings": '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    "chip": '<rect x="7" y="7" width="10" height="10" rx="1.5"/><path d="M10 3v4M14 3v4M10 17v4M14 17v4M3 10h4M3 14h4M17 10h4M17 14h4"/>',
    "memory": '<rect x="3" y="7" width="18" height="10" rx="1.5"/><path d="M7 17v3M11 17v3M15 17v3M7 11h2M11 11h2M15 11h2"/>',
    "gauge": '<path d="M4 16a8 8 0 1 1 16 0"/><path d="M12 16l4-5"/>',
    "server": '<rect x="4" y="4" width="16" height="7" rx="1.5"/><rect x="4" y="13" width="16" height="7" rx="1.5"/><path d="M8 7.5h.01M8 16.5h.01"/>',
    "plug": '<path d="M9 3v5M15 3v5"/><path d="M7 8h10v3a5 5 0 0 1-10 0z"/><path d="M12 16v5"/>',
    "terminal": '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 9l3 3-3 3"/><path d="M12 15h5"/>',
    "book": '<path d="M5 4h10a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z"/><path d="M5 17a3 3 0 0 1 3-3h10"/>',
    "scan": '<path d="M4 8V6a2 2 0 0 1 2-2h2M16 4h2a2 2 0 0 1 2 2v2M20 16v2a2 2 0 0 1-2 2h-2M8 20H6a2 2 0 0 1-2-2v-2"/><path d="M8 10h8M8 14h5"/>',
    "check": '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    "x": '<path d="M6 6l12 12M18 6L6 18"/>',
    "plus": '<path d="M12 5v14M5 12h14"/>',
    "minus": '<path d="M5 12h14"/>',
    "chevron-down": '<path d="M6 9l6 6 6-6"/>',
    "chevron-up": '<path d="M6 15l6-6 6 6"/>',
    "chevron-left": '<path d="M15 6l-6 6 6 6"/>',
    "chevron-right": '<path d="M9 6l6 6-6 6"/>',
    "arrow-left": '<path d="M19 12H5"/><path d="M11 6l-6 6 6 6"/>',
    "refresh": '<path d="M20 11a8 8 0 0 0-14.5-4.5L4 8"/><path d="M4 4v4h4"/><path d="M4 13a8 8 0 0 0 14.5 4.5L20 16"/><path d="M20 20v-4h-4"/>',
    "eye": '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
    "eye-off": '<path d="M3 3l18 18"/><path d="M10.6 5.6A9 9 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a16 16 0 0 1-2.9 3.6M6.6 6.6C4 8.3 2.5 12 2.5 12S6 18.5 12 18.5a8.7 8.7 0 0 0 4.4-1.2"/><path d="M9.9 9.9a3 3 0 0 0 4.2 4.2"/>',
    "lock": '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
    "shield": '<path d="M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z"/>',
    "shield-check": '<path d="M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z"/><path d="M9 12l2 2 4-4"/>',
    "offline": '<path d="M3 3l18 18"/><path d="M8.5 16.5a5 5 0 0 1 7 0"/><path d="M5 12.5a10 10 0 0 1 4.2-2.5M14.8 10a10 10 0 0 1 4.2 2.5"/><path d="M2 8.8a15 15 0 0 1 4.6-3M10.5 5.1A15 15 0 0 1 22 8.8"/><path d="M12 20h.01"/>',
    "alert-triangle": '<path d="M12 4l9 16H3z"/><path d="M12 10v4"/><path d="M12 17h.01"/>',
    "info": '<circle cx="12" cy="12" r="9"/><path d="M12 11v5"/><path d="M12 8h.01"/>',
    "help": '<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 0 1 4.9.6c0 1.6-2.4 2-2.4 3.4"/><path d="M12 17h.01"/>',
    "check-circle": '<circle cx="12" cy="12" r="9"/><path d="M8 12.5l3 3 5-6"/>',
    "x-circle": '<circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/>',
    "trash": '<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="M6 7l1 13h10l1-13"/><path d="M10 11v6M14 11v6"/>',
    "edit": '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>',
    "more": '<circle cx="6" cy="12" r="1.25" fill="currentColor"/><circle cx="12" cy="12" r="1.25" fill="currentColor"/><circle cx="18" cy="12" r="1.25" fill="currentColor"/>',
    "pin": '<path d="M9 4h6l-1 5 3 3v2H7v-2l3-3z"/><path d="M12 14v6"/>',
    "sun": '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
    "moon": '<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>',
    "monitor": '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
    "globe": '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z"/>',
    "keyboard": '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h.01M11 10h.01M15 10h.01M7 14h10"/>',
    "sidebar": '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/>',
    "play": '<path d="M8 5l11 7-11 7z"/>',
    "pause": '<path d="M8 5v14M16 5v14"/>',
    "stop": '<rect x="6" y="6" width="12" height="12" rx="1.5"/>',
    "loader": '<path d="M12 3a9 9 0 1 0 9 9"/>',
}
CATEGORIES = {
    "Brand": ["owl"],
    "Ask": ["search", "send", "message", "history", "quote", "copy", "compare", "external-link"],
    "Knowledge": ["folder", "folder-plus", "file", "file-text", "collection", "database", "scan", "book", "filter", "calendar"],
    "Models and system": ["chip", "memory", "gauge", "server", "plug", "terminal", "download", "upload", "keyboard"],
    "Privacy": ["lock", "shield", "shield-check", "offline", "eye", "eye-off"],
    "Status": ["check", "check-circle", "x-circle", "alert-triangle", "info", "help", "loader"],
    "Actions": ["plus", "minus", "x", "edit", "trash", "refresh", "more", "pin", "play", "pause", "stop"],
    "Navigation": ["chevron-down", "chevron-up", "chevron-left", "chevron-right", "arrow-left", "sidebar", "settings"],
    "Appearance": ["sun", "moon", "monitor", "globe"],
}
assert sorted(sum(CATEGORIES.values(), [])) == sorted(ICONS), set(ICONS) ^ set(sum(CATEGORIES.values(), []))

def icon_svg(name, body):
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" '
            'stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" '
            f'aria-hidden="true" data-icon="{name}">{body}</svg>\n')

for n, b in ICONS.items():
    open(os.path.join(OUT, "icons", f"{n}.svg"), "w").write(icon_svg(n, b))

def rust_icons():
    L = ["//! WiseMann icon set. Generated by design/gen.py — do not edit by hand.",
         "//! 24x24 grid, 1.75 stroke, round caps and joins, `currentColor`.",
         "//! Render with `icon_svg(Icon::Search, 20)` and set it as inner HTML, or embed the",
         "//! files in icons/ directly. Icons are decorative (aria-hidden); give icon-only",
         "//! buttons an `aria-label`.", "",
         "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]", "pub enum Icon {"]
    def camel(n): return "".join(p.capitalize() for p in n.split("-"))
    L += [f"    {camel(n)}," for n in ICONS]
    L += ["}", "", "impl Icon {", "    pub const ALL: &'static [Icon] = &["]
    L += [f"        Icon::{camel(n)}," for n in ICONS]
    L += ["    ];", "", "    /// File stem, e.g. `chevron-down`.", "    pub const fn name(self) -> &'static str {", "        match self {"]
    L += [f"            Icon::{camel(n)} => \"{n}\"," for n in ICONS]
    L += ["        }", "    }", "", "    /// Inner SVG markup (paths only, no <svg> wrapper).", "    pub const fn body(self) -> &'static str {", "        match self {"]
    L += [f"            Icon::{camel(n)} => r##\"{b}\"##," for n, b in ICONS.items()]
    L += ["        }", "    }", "}", "",
          "/// Full `<svg>` element at `size` px, stroked in `currentColor`.",
          "pub fn icon_svg(icon: Icon, size: u16) -> String {",
          "    format!(",
          "        r#\"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.75\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" class=\"wm-icon\" data-icon=\"{name}\">{body}</svg>\"#,",
          "        size = size, name = icon.name(), body = icon.body()",
          "    )", "}", ""]
    return "\n".join(L)
open(os.path.join(OUT, "rust", "icons.rs"), "w").write(rust_icons())
json.dump(CATEGORIES, open(os.path.join(OUT, "icons", "categories.json"), "w"), indent=2)

print(f"colors {len(COLORS)}, icons {len(ICONS)}, contrast {'FAIL' if fail else 'all pass'}")
