"""WiseMann logo set: friendly geometric owl, wordmark, lockups, app icons."""
import os, sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
NUNITO800 = "/home/claude/build/npm/fontsource-nunito-5.0.18/package/files/nunito-latin-800-normal.woff2"

TEAL, TEAL_DARK, SUN, CORAL, CREAM, INK, WHITE = "#0E9F8E", "#0A7A6D", "#FFC83D", "#FF7A59", "#FFF9F0", "#17302F", "#FFFFFF"

# Owl on a 64 grid: a scholar owl with round reading glasses, holding an open book.
BODY = ("M12.5 23 L12 10.5 Q12.1 8.9 13.6 9.6 L22.5 14 Q32 11.2 41.5 14 L50.4 9.6 Q51.9 8.9 52 10.5 L51.5 23 "
        "Q55 29 55 37 L55 46 Q55 58 32 58 Q9 58 9 46 L9 37 Q9 29 12.5 23 Z")
FACE = "M14.5 30 Q14.5 19 32 19.5 Q49.5 19 49.5 30 Q49.5 39 32 40.5 Q14.5 39 14.5 30 Z"
EYE_L, EYE_R = (23, 28.5), (41, 28.5)
BEAK = "M29.4 34.2 L34.6 34.2 Q35 34.2 34.7 34.6 L32.4 38.2 Q32 38.8 31.6 38.2 L29.3 34.6 Q29 34.2 29.4 34.2 Z"
COVER = "M10.5 44.5 Q21 40.5 32 44.2 Q43 40.5 53.5 44.5 L53.5 57.2 Q43 53.6 32 57.6 Q21 53.6 10.5 57.2 Z"
PAGE_L = "M12.8 45.2 Q22 42.2 31 45.4 L31 55.4 Q22 52.4 12.8 55.4 Z"
PAGE_R = "M33 45.4 Q42 42.2 51.2 45.2 L51.2 55.4 Q42 52.4 33 55.4 Z"
LINES = ("M16 48 Q21.5 46.4 27.5 48 M16 51 Q21.5 49.4 27.5 51 "
         "M36.5 48 Q42.5 46.4 48 48 M36.5 51 Q42.5 49.4 45 50.4")

def owl(body=TEAL, belly=None, eye_white=WHITE, iris=SUN, pupil=INK, beak=CORAL, feet=CORAL, wink=False,
        face="#5CC6B8", frame=INK, cover=CORAL, page=None, wing=None):
    page = page or CREAM
    wing = wing or TEAL_DARK
    p = [f'<path d="{BODY}" fill="{body}"/>', f'<path d="{FACE}" fill="{face}"/>']
    for (cx, cy) in (EYE_L, EYE_R):
        p.append(f'<circle cx="{cx}" cy="{cy}" r="6.6" fill="{eye_white}"/>')
        p.append(f'<circle cx="{cx + 0.6}" cy="{cy + 0.4}" r="3.6" fill="{iris}"/>')
        p.append(f'<circle cx="{cx + 0.8}" cy="{cy + 0.6}" r="2.1" fill="{pupil}"/>')
        p.append(f'<circle cx="{cx + 1.6}" cy="{cy - 0.4}" r="0.8" fill="{WHITE}"/>')
    # round reading glasses: two lenses, a bridge, little temples
    p.append(f'<g fill="none" stroke="{frame}" stroke-width="2.2" stroke-linecap="round">'
             f'<circle cx="{EYE_L[0]}" cy="{EYE_L[1]}" r="8.2"/><circle cx="{EYE_R[0]}" cy="{EYE_R[1]}" r="8.2"/>'
             f'<path d="M30.6 27.4 Q32 25.9 33.4 27.4"/><path d="M14.9 27 L11.2 25.4 M49.1 27 L52.8 25.4"/></g>')
    p.append(f'<path d="{BEAK}" fill="{beak}"/>')
    # open book held by the wings
    p.append(f'<path d="{COVER}" fill="{cover}"/>')
    p.append(f'<path d="M42.6 43.4 L42.6 60.6 L44.4 59 L46.2 60.6 L46.2 43.2 Z" fill="{SUN}"/>')
    p.append(f'<path d="{PAGE_L}" fill="{page}"/><path d="{PAGE_R}" fill="{page}"/>')
    p.append(f'<path d="{LINES}" stroke="{body}" stroke-width="1.3" stroke-linecap="round" fill="none" opacity="0.55"/>')
    p.append(f'<path d="M32 45 L32 56.8" stroke="{wing}" stroke-width="1.2" stroke-linecap="round"/>')
    p.append(f'<ellipse cx="11.2" cy="49" rx="3.6" ry="5.6" fill="{wing}"/><ellipse cx="52.8" cy="49" rx="3.6" ry="5.6" fill="{wing}"/>')
    return "".join(p)

def owl_mono(fill, cut):
    # one-colour: silhouette, lens rings cut out with pupils, book pages cut out
    lens = "".join(f'<circle cx="{cx}" cy="{cy}" r="7.4" fill="{cut}"/><circle cx="{cx + 0.8}" cy="{cy + 0.6}" r="2.6" fill="{fill}"/>' for cx, cy in (EYE_L, EYE_R))
    return (f'<path d="{BODY}" fill="{fill}"/>{lens}<path d="{BEAK}" fill="{cut}"/>'
            f'<path d="{PAGE_L}" fill="{cut}"/><path d="{PAGE_R}" fill="{cut}"/>'
            f'<path d="M30.6 27.4 Q32 25.9 33.4 27.4" stroke="{cut}" stroke-width="1.4" fill="none" stroke-linecap="round"/>')

def svg(w, h, body, vb=None, title="WiseMann"):
    vb = vb or f"0 0 {w} {h}"
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{vb}"><title>{title}</title>{body}</svg>\n'

def text_path(text, font_path, size):
    font = TTFont(font_path); gs = font.getGlyphSet(); cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm; hmtx = font["hmtx"]; s = size / upm; asc = font["hhea"].ascent
    x, parts = 0.0, []
    for ch in text:
        g = cmap[ord(ch)]; pen = SVGPathPen(gs)
        gs[g].draw(TransformPen(pen, (s, 0, 0, -s, x, asc * s)))
        if pen.getCommands(): parts.append(pen.getCommands())
        x += hmtx[g][0] * s - size * 0.01
    return " ".join(parts), x, asc * s, font["OS/2"].sCapHeight * s

def w(name, text):
    open(os.path.join(OUT, name), "w").write(text)

w("wisemann-mark.svg", svg(64, 64, owl()))
w("wisemann-mark-mono.svg", svg(64, 64, owl_mono(INK, WHITE)))
w("wisemann-mark-mono-light.svg", svg(64, 64, owl_mono(WHITE, INK)))

d, wd, asc, cap = text_path("WiseMann", NUNITO800, 46)
H = 64; y_off = (H - cap) / 2 - (asc - cap)
# "Wise" in ink, "Mann" in teal-dark: two-tone wordmark
d1, w1, _, _ = text_path("Wise", NUNITO800, 46)
d2, w2, _, _ = text_path("Mann", NUNITO800, 46)
def wordmark(c1, c2):
    return svg(round(wd, 1), H, f'<g transform="translate(0 {y_off:.2f})"><path fill="{c1}" d="{d1}"/><g transform="translate({w1:.2f} 0)"><path fill="{c2}" d="{d2}"/></g></g>')
w("wisemann-wordmark.svg", wordmark(INK, TEAL_DARK))
w("wisemann-wordmark-light.svg", wordmark(WHITE, SUN))
def lockup(c1, c2, mark):
    gap = 12; total = 64 + gap + wd
    return svg(round(total, 1), 64, mark + f'<g transform="translate({64 + gap} {y_off:.2f})"><path fill="{c1}" d="{d1}"/><g transform="translate({w1:.2f} 0)"><path fill="{c2}" d="{d2}"/></g></g>')
w("wisemann-lockup.svg", lockup(INK, TEAL_DARK, owl()))
w("wisemann-lockup-light.svg", lockup(WHITE, SUN, owl()))

# App icon: sunshine tile, soft cream sun disc, teal owl
icon = (f'<rect width="64" height="64" rx="14" fill="{SUN}"/>'
        f'<circle cx="32" cy="35" r="24" fill="#FFE08A"/>'
        f'<g transform="translate(32 33) scale(0.82) translate(-32 -31)">{owl()}</g>')
w("wisemann-app-icon.svg", svg(1024, 1024, icon, vb="0 0 64 64"))
small = (f'<rect width="64" height="64" rx="14" fill="{SUN}"/>'
         f'<g transform="translate(32 33) scale(0.9) translate(-32 -31)">{owl()}</g>')
w("wisemann-app-icon-small.svg", svg(32, 32, small, vb="0 0 64 64"))
# Menu bar template (black on transparent, macOS tints it)
mask = ('<mask id="m"><rect width="64" height="64" fill="#fff"/>' + "".join(f'<circle cx="{cx}" cy="{cy}" r="7.4" fill="#000"/>' for cx, cy in (EYE_L, EYE_R)) + f'<path d="{BEAK}" fill="#000"/><path d="{PAGE_L}" fill="#000"/><path d="{PAGE_R}" fill="#000"/></mask>')
tmpl = mask + f'<g mask="url(#m)"><path d="{BODY}" fill="#000"/></g>' + "".join(f'<circle cx="{cx + 0.8}" cy="{cy + 0.6}" r="2.6" fill="#000"/>' for cx, cy in (EYE_L, EYE_R))
w("wisemann-menubar-template.svg", svg(22, 22, tmpl, vb="0 0 64 64"))
print("ok", round(wd, 1))
