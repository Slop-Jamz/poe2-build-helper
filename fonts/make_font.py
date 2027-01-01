"""Draws the Thornwrought font: worn, thorny gothic small capitals. Needs only Python and numpy.

    python make_font.py thornwrought.ttf

Every letter is built here from pen strokes, worn down with noise, and traced into outlines.
Units: 1000 to an em, baseline at 0, y up."""
import math, struct, sys
import numpy as np

NAME = 'Thornwrought'
VERSION = '1.0'
CAP, SMALL, DIGIT = 720, 560, 660     # capitals, the small capitals used for lowercase, and numbers
ASCENT, DESCENT = 880, -250

# ---- Strokes ----

def brush(path, width, n=30):
    """The outline of a pen that follows path(t) and is width(t) wide, for t from 0 to 1."""
    left, right = [], []
    for k in range(n + 1):
        t = k / n; (x, y), (x0, y0), (x1, y1) = path(t), path(max(0, t - .01)), path(min(1, t + .01))
        l = math.hypot(x1 - x0, y1 - y0) or 1; nx, ny = -(y1 - y0) / l * width(t) / 2, (x1 - x0) / l * width(t) / 2
        left.append((x + nx, y + ny)); right.append((x - nx, y - ny))
    return left + right[::-1]

def curve(pts):
    """A smooth path through points."""
    p = [pts[0]] + list(pts) + [pts[-1]]; n = len(pts) - 1
    def at(t):
        i = min(int(t * n), n - 1); u = t * n - i; a, b, c, d = p[i:i + 4]
        return tuple(.5 * (2 * b[k] + (c[k] - a[k]) * u + (2 * a[k] - 5 * b[k] + 4 * c[k] - d[k]) * u * u + (3 * b[k] - a[k] - 3 * c[k] + d[k]) * u ** 3) for k in (0, 1))
    return at

def line(x0, y0, x1, y1): return lambda t: (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
def shear(poly, dx, low, top): return [(x + dx * (y - low) / (top - low), y) for x, y in poly]
def flip(poly, cx): return [(2 * cx - x, y) for x, y in poly]
def upend(poly, cy): return [(x, 2 * cy - y) for x, y in poly]
def gem(cx, cy, rw, rh): return [(cx - rw, cy), (cx, cy + rh), (cx + rw, cy), (cx, cy - rh)]
def spike(x0, y0, x1, y1, w):
    """A blade, widest a third of the way along."""
    return brush(line(x0, y0, x1, y1), lambda t: w * (t / .3 if t < .3 else (1 - t) / .7) + 3, 12)

class Pen:
    def __init__(s, H, w): s.H, s.w, s.thin, s.f, s.t, s.x, s.m = H, w, w * .60, w * .30, w * .60 * .42, w * .92, H * .5

    def stem(s, x, top=None, low=0, wide=None):
        """Flares into a chiselled end: a long point on one side, a short one on the other, a hollow between."""
        H, f, w = s.H, s.f, wide or s.w; top = H if top is None else top; b = x + w
        side = lambda t: f * abs(2 * t - 1) ** 7
        ys = [low + (top - low) * k / 16 for k in range(17)]
        l = [(x - side(k / 16), y) for k, y in enumerate(ys)]; r = [(b + side(k / 16), y) for k, y in enumerate(ys)]
        return l + [(x - f * 2.3, top + H * .075), (x + w * .42, top - H * .045), (b + f * 1.9, top + H * .035)] + r[::-1] + [(b + f * 2.3, low - H * .075), (x + w * .58, low + H * .045), (x - f * 1.9, low - H * .035)]

    def thorn(s, x, y, side=-1, size=1.0):
        w = s.w
        return [(x - side * w * .2, y - w * .42 * size), (x + side * w * .62 * size, y + w * .34 * size), (x - side * w * .2, y + w * .30 * size)]

    def arm(s, x, y, long, up):
        """A thin arm that swells into a hooked point."""
        w, t, e = s.w, s.thin / 2, x + long
        a = [(x, -t), (x, t), (e - w * .55, t * .8), (e + w * .04, t + w * 1.15), (e + w * .42, -t * .5), (e + w * .04, -t * .9), (e - w * .55, -t * .8)]
        return [(px, y + py * up) for px, py in a]

    def ring(s, cx, cy, rx, ry, a0, a1, p=1.36, heavy=None):
        """Part of a ring from angle a0 to a1 in half turns, with pointed sides like a gothic arch."""
        q, heavy = 2 / p, heavy or s.w * 1.08; thin = s.thin * .85
        def path(t):
            a = math.pi * (a0 + (a1 - a0) * t); c, d = math.cos(a), math.sin(a)
            return cx + rx * math.copysign(abs(c) ** q, c), cy + ry * math.copysign(abs(d) ** q, d)
        return brush(path, lambda t: thin + (heavy - thin) * abs(math.cos(math.pi * (a0 + (a1 - a0) * t))) ** 1.6)

    def bowl(s, x, y0, y1, out, heavy=None): return s.ring(x, (y0 + y1) / 2, out, (y1 - y0) / 2, .5, -.5, 1.36, heavy)
    def oval(s, cx, cy, rx, ry, p=1.55, heavy=None): return [s.ring(cx, cy, rx, ry, .56, -.56, p, heavy), s.ring(cx, cy, rx, ry, .44, 1.56, p, heavy)]
    def slab(s, pts, a=.6, b=1.0, end=.25):
        """A curved stroke, thick in the middle, with sharp ends."""
        return brush(curve(pts), lambda t: s.w * (a + (b - a) * math.sin(math.pi * t) ** 1.4) * min(1, .12 + t / end, .12 + (1 - t) / end), 44)

def letter(c, H, w):
    """How wide a letter is, and its shapes."""
    s = Pen(H, w); x, m, t, thin, f = s.x, s.m, s.t, s.thin, s.f; stem, thorn, arm, bowl = s.stem, s.thorn, s.arm, s.bowl
    main = [stem(x), thorn(x, m)]
    if c == 'A':
        h = H * .27; b = x + 2 * h
        return b + w + x * .8, [shear(stem(x, wide=w * .72), h * 1.12, 0, H), shear(stem(b), -h * .88, 0, H), brush(line(x + h * .5, H * .30, b + w * .3, H * .32), lambda k: thin * .85), gem(x + h + w * .42, H * .31, thin * .7, thin * 1.5), thorn(x + h * .55, H * .52)]
    if c == 'B': return x + H * .66, [stem(x), thorn(x, H * .53), bowl(x + w * .5, H * .53, H - t, H * .40), bowl(x + w * .5, t, H * .53, H * .50)]
    if c == 'C': return x * .8 + H * .72, [s.ring(x + H * .33, m, H * .34, m - t, .30, 1.70, 1.5, w * 1.15), spike(x + H * .42, H * .93, x + H * .62, H * .66, w * .95), spike(x + H * .42, H * .06, x + H * .66, H * .28, w * .7), thorn(x + H * .02 - w * .1, m)]
    if c == 'D': return x + H * .80, main + [bowl(x + w * .5, t, H - t, H * .62, w * 1.15), thorn(x + w * .9 + H * .62, m, 1, .8)]
    if c == 'E': return x + H * .62, main + [arm(x + w * .4, H - t, H * .48, -1), arm(x + w * .4, H * .52, H * .39, 1), arm(x + w * .4, H * .52, H * .39, -1), arm(x + w * .4, t, H * .54, 1)]
    if c == 'F': return x + H * .58, main + [arm(x + w * .4, H - t, H * .50, -1), arm(x + w * .4, H * .50, H * .37, 1), arm(x + w * .4, H * .50, H * .37, -1)]
    if c == 'G':
        a = x + H * .50
        return a + w + x * .85, [s.ring(x + H * .33, m, H * .34, m - t, .30, 1.56, 1.5, w * 1.15), spike(x + H * .42, H * .93, x + H * .64, H * .68, w * .95), stem(a, H * .44, H * .04), brush(line(a - w * .8, H * .43, a + w * .5, H * .43), lambda k: thin * (.5 + .5 * k)), brush(line(x + H * .30, t, a + w * .4, H * .09), lambda k: thin), thorn(x + H * .02 - w * .1, m)]
    if c == 'H':
        b = x + H * .56; c0 = (x + b + w) / 2
        return b + w + x, main + [stem(b), thorn(b + w, m * 1.02, 1), brush(lambda k: (x + w * .5 + (b - x) * k, H * .50 + H * .03 * k), lambda k: thin * (.8 + .5 * abs(2 * k - 1) ** 3)), gem(c0, H * .515, thin * .8, thin * 2.1)]
    if c == 'I': return x * 2 + w, main + [thorn(x + w, m * .86, 1)]
    if c == 'J': return x * 1.5 + w, [stem(x * 1.15, H, H * .10), thorn(x * 1.15, m), s.slab([(x * 1.15 + w * .5, H * .25), (x * 1.15 + w * .42, 0), (x * .55, -H * .17), (-w * .35, -H * .13)], .9, .9, .45)]
    if c == 'K':
        return x + H * .70, main + [brush(line(x + w * .7, H * .42, x + H * .56, H * 1.03), lambda k: thin * (.75 + .55 * k) if k < .8 else thin * 1.19 * (1 - k) / .2 + 2), spike(x + H * .38, H * .90, x + H * .68, H * .93, w * .5),
                                    brush(line(x + H * .20, H * .52, x + H * .74, -H * .09), lambda k: w * (.72 + .36 * k) if k < .6 else w * .94 * (1 - k) / .4 + 2)]
    if c == 'L': return x + H * .60, main + [arm(x + w * .4, t, H * .50, 1)]
    if c == 'M':
        b = x + H * .78; c0 = (x + b + w) / 2
        return b + w + x, [stem(x, wide=w * .78), thorn(x, m), stem(b), thorn(b + w, m, 1), brush(line(x + w * .3, H * .98, c0, H * .16), lambda k: w * 1.0 * (1 - .5 * k)), brush(line(b + w * .55, H * .98, c0, H * .16), lambda k: w * .66), spike(c0, H * .34, c0, -H * .05, w * .8)]
    if c == 'N':
        b = x + H * .58
        return b + w * .8 + x, [stem(x, wide=w * .74), thorn(x, m), stem(b, wide=w * .74), thorn(b + w * .74, m, 1), brush(line(x + w * .1, H * 1.0, b + w * .5, H * .02), lambda k: w * .98)]
    if c in 'OQ':
        o = s.oval(x + H * .34, m, H * .36, m - t, 1.55, w * 1.15) + [thorn(x + H * .0 - w * .1, m), thorn(x + H * .68 + w * .1, m, 1)]
        if c == 'Q': o += [s.slab([(x + H * .30, H * .22), (x + H * .48, H * .02), (x + H * .82, -H * .20)], .8, .95, .4)]
        return x * 1.55 + H * .72, o
    if c == 'P': return x + H * .60, [stem(x), thorn(x, H * .40), bowl(x + w * .5, H * .38, H - t, H * .44)]
    if c == 'R':
        leg = brush(lambda k: (x + H * .22 + H * .54 * k + H * .06 * k * k, H * .45 - H * .55 * k - H * .05 * math.sin(math.pi * k)), lambda k: w * (.66 + .36 * k) if k < .62 else w * .883 * (1 - (k - .62) / .38) + 2)
        return x + H * .74, [stem(x), thorn(x, H * .44), bowl(x + w * .5, H * .43, H - t, H * .42), leg]
    if c == 'S':
        return x + H * .56, [s.slab([(x + H * .43, H * .84), (x + H * .22, H * .94), (x + H * .04, H * .73), (x + H * .22, H * .53), (x + H * .41, H * .28), (x + H * .22, H * .06), (x - H * .03, H * .17)], .62, 1.12, .12),
                             spike(x + H * .30, H * .94, x + H * .50, H * .66, w * .8), spike(x + H * .13, H * .05, x - H * .07, H * .35, w * .8), thorn(x + H * .06, H * .70, -1, .8), thorn(x + H * .42, H * .27, 1, .8)]
    if c == 'T':
        b = x * .55 + H * .24; r = arm(b + w * .3, H - t, H * .32, -1)
        return b * 2 + w, [stem(b), thorn(b, m), thorn(b + w, m * .9, 1), r, flip(r, b + w * .5)]
    if c == 'U':
        b = x + H * .56; c0 = (x + b + w) / 2; mid = (x + w * .5 + b + thin * .7) / 2; half = mid - x - w * .5; q = 2 / 2.3
        def path(k):
            a = math.pi * (1 + k); d = -math.cos(a)
            return mid - half * math.copysign(abs(d) ** q, d), H * .27 - H * .235 * abs(math.sin(a)) ** q
        return b + w * 1.75, [stem(x, H, H * .22), stem(b, H, H * .22, w * .72), thorn(x, m), [(c0 - w * .75, H * .06), (c0, H * .10), (c0 + w * .55, H * .06), (c0 - w * .05, -H * .13)], brush(path, lambda k: w * (1 - .42 * math.sin(math.pi * min(1, k * 1.05)) ** 2 - .20 * k))]
    if c in 'VW':
        # Sheared from the top, so the tops stay apart
        def vee(x, h=H * .27):
            b = x + 2 * h; lean = lambda p, d: [(px + d * (H - y) / H, y) for px, y in p]
            return [lean(stem(x, H, H * .08), h * .96), lean(stem(b, H, H * .08, w * .70), -h * .80), spike(x + h + w * .42, H * .34, x + h + w * .42, -H * .11, w * 1.2)]
        if c == 'V': return x + H * .54 + w * .7 + x * .7, vee(x * .8) + [thorn(x * .8 + H * .12, m)]
        g = H * .23
        return x * 1.5 + 4 * g + w * .8, vee(x * .8, g) + vee(x * .8 + 2 * g - w * .06, g) + [thorn(x * .8 + H * .10, m)]
    if c == 'X':
        b = x + H * .48
        return b + w + x * .8, [shear(stem(b), -H * .48, 0, H), shear(stem(x, wide=w * .62), H * .53, 0, H), gem((x + b + w) / 2, m, w * .95, w * .8)]
    if c == 'Y':
        b = x * .6 + H * .27; lean = lambda p, d: [(px + d * (H - y) / (H * .55), y) for px, y in p]
        return b * 2 + w * .9, [stem(b, H * .50, 0), lean(stem(b - H * .27, H, H * .42), H * .26), lean(stem(b + H * .30, H, H * .42, w * .68), -H * .26), thorn(b, H * .26), thorn(b + w, H * .24, 1)]
    if c == 'Z':
        top = arm(x + H * .06, H - t, H * .38, -1)
        return x + H * .64, [flip(top, x + H * .25), brush(line(x + H * .02, H - t, x + H * .50, H - t), lambda k: thin), brush(line(x + H * .47, H * .98, x + H * .04, H * .02), lambda k: w * .95), arm(x + H * .02, t, H * .50, 1), gem(x + H * .255, m, w * .95, w * .55)]
    raise KeyError(c)

def digit(c, H=DIGIT, w=96):
    s = Pen(H, w); x, m, t, thin = w * .7, H / 2, s.t, s.thin; W = 470; r = W - x        # All the same width, so prices line up
    c0 = W / 2
    if c == '0': return W, s.oval(c0, m, H * .245, m - t, 1.6, w * 1.05) + [gem(c0, m, thin * .45, thin * 1.3)]
    if c == '1': return W, [s.stem(c0 - w * .4), spike(c0 + w * .1, H * .99, c0 - H * .25, H * .70, w * .8), s.thorn(c0 + w * .6, m, 1, .8)]
    if c == '2': return W, [s.slab([(x + 4, H * .70), (c0 - 40, H * .94), (r - 22, H * .78), (r - 62, H * .48), (x + 20, H * .05)], .75, 1.05, .16), s.arm(x + 2, t, r - x - 12, 1), spike(x + 40, H * .84, x - 6, H * .58, w * .8)]
    if c == '3': return W, [s.bowl(x + 70, H * .52, H - t, H * .34), s.bowl(x + 60, t, H * .54, H * .39), brush(line(x + 6, H - t, x + 110, H - t), lambda k: thin), spike(x + 30, H - t, x - 14, H * .72, w * .75), spike(x + 90, t * 1.1, x - 20, H * .26, w * .75), brush(line(x + 50, H * .53, x + 130, H * .53), lambda k: thin * .9)]
    if c == '4': return W, [s.stem(r - w * 1.25), brush(line(r - w * .7, H * .97, x - 8, H * .30), lambda k: thin * .95), brush(line(x - 22, H * .285, r + 14, H * .285), lambda k: thin * min(1, .2 + k * 5, .1 + (1 - k) * 5)), s.thorn(r - w * .25, m * 1.1, 1, .8)]
    if c == '5': return W, [brush(line(x + 52, H * .96, x + 34, H * .50), lambda k: w * .72), s.arm(x + 24, H - t, r - x - 60, -1), s.slab([(x + 20, H * .52), (c0, H * .62), (r - 14, H * .34), (c0 - 10, H * .05), (x - 12, H * .14)], .7, 1.15, .14), spike(x + 40, H * .07, x - 18, H * .32, w * .7)]
    if c == '6': return W, s.oval(c0, H * .30, H * .225, H * .30 - t, 1.6, w) + [s.slab([(r - 10, H * .99), (c0 - 40, H * .82), (x + 22, H * .50), (x + 22, H * .28)], .85, 1.0, .3), s.thorn(x + 4, H * .5, -1, .7)]
    if c == '9': return W, [[(W - px, H - py) for px, py in p] for p in digit('6')[1]]
    if c == '7': return W, [flip(s.arm(x + 10, H - t, r - x - 30, -1), c0), brush(line(x + 10, H - t, r + 4, H - t), lambda k: thin), brush(line(r - 26, H * .98, c0 - 48, -H * .06), lambda k: w * (.78 + .3 * k) if k < .7 else w * .99 * (1 - k) / .3 + 2), s.thorn(c0 + 34, m, 1, .7)]
    if c == '8': return W, s.oval(c0, H * .745, H * .185, H * .255 - t * .6, 1.6, w * .92) + s.oval(c0, H * .275, H * .23, H * .275 - t * .4, 1.6, w * 1.02)

def marks():
    """Punctuation and symbols."""
    w, X, C = 92, SMALL, CAP; s = Pen(C, w); T = s.thin; out = {}
    dot = lambda x, y=44, r=62: gem(x, y, r * .92, r * 1.12)
    comma = lambda x, y=44: [dot(x, y), spike(x + 22, y + 24, x - 62, y - 178, 82)]
    tick = lambda x: [(x - 62, C * 1.03), (x, C * .985), (x + 62, C * 1.07), (x + 22, C * .68), (x + 4, C * .58), (x - 16, C * .68)]
    bar = lambda x0, x1, y, k=T: brush(line(x0, y, x1, y), lambda t: k * min(1, .25 + t * 7, .25 + (1 - t) * 7))
    out['.'] = 210, [dot(105)]
    out[','] = 210, comma(110)
    out[':'] = 220, [dot(110), dot(110, 370)]
    out[';'] = 220, comma(115) + [dot(112, 370)]
    out['\u2026'] = 600, [dot(100), dot(300), dot(500)]
    out['\u00b7'] = 210, [dot(105, 290)]
    out['\u2022'] = 300, [gem(150, 290, 100, 118)]
    out['!'] = 250, [[(72, C * 1.06), (125, C * .97), (182, C * 1.03), (146, C * .30), (118, C * .22), (100, C * .30)], dot(125)]
    out['?'] = 440, [s.slab([(60, C * .72), (150, C * .95), (330, C * .84), (300, C * .56), (200, C * .42), (196, C * .22)], .75, 1.1, .16), spike(96, C * .84, 40, C * .58, 76), dot(196)]
    out["'"] = 170, [tick(85)]
    out['"'] = 320, [tick(92), tick(228)]
    q = lambda x: [gem(x, C * .93, 64, 72), spike(x + 26, C * .98, x - 62, C * .64, 100)]
    p = lambda x: [[(2 * x - a, 2 * C * .86 - b) for a, b in o] for o in q(x)]
    out['\u2019'] = 200, q(110); out['\u2018'] = 200, p(92); out['\u201d'] = 370, q(112) + q(272); out['\u201c'] = 370, p(98) + p(258)
    out['`'] = 260, [spike(180, C * .78, 60, C * 1.05, 84)]
    lp = [s.slab([(255, C * 1.10), (118, C * .80), (96, C * .42), (130, C * .08), (262, -C * .22)], .5, 1.0, .35), s.thorn(84, C * .44, -1, .7)]
    out['('] = 290, lp; out[')'] = 290, [flip(o, 145) for o in lp]
    lb = [brush(line(130, C * 1.05, 130, -C * .16), lambda t: w * .82), s.arm(110, C * 1.02, 130, -1), s.arm(110, -C * .13, 130, 1), s.thorn(94, C * .44, -1, .7)]
    out['['] = 300, lb; out[']'] = 300, [flip(o, 150) for o in lb]
    lc = [s.slab([(280, C * 1.10), (170, C * .98), (178, C * .62), (150, C * .47)], .75, .95, .3), s.slab([(150, C * .43), (178, C * .28), (170, -C * .06), (280, -C * .20)], .75, .95, .3), spike(190, C * .45, 36, C * .45, 84)]
    out['{'] = 310, lc; out['}'] = 310, [flip(o, 155) for o in lc]
    sl = [brush(line(40, -C * .20, 340, C * 1.12), lambda t: w * .74 * min(1, .1 + t * 4, .1 + (1 - t) * 4))]
    out['/'] = 380, sl; out['\\'] = 380, [flip(o, 190) for o in sl]
    out['|'] = 230, [brush(line(115, C * 1.14, 115, -C * .26), lambda t: w * .62 * min(1, .1 + t * 6, .1 + (1 - t) * 6)), gem(115, C * .44, 52, 78)]
    out['-'] = 330, [bar(35, 295, 280, T * 1.15)]
    out['\u2013'] = 520, [bar(30, 490, 280), gem(260, 280, 40, 60)]
    out['\u2014'] = 820, [bar(30, 790, 280), gem(410, 280, 40, 60)]
    out['_'] = 500, [bar(0, 500, -110)]
    up = lambda x, y0, y1, k=T: brush(line(x, y0, x, y1), lambda t: k * min(1, .25 + t * 7, .25 + (1 - t) * 7))
    out['+'] = 480, [bar(40, 440, 310, T * 1.1), up(240, 100, 520, T * 1.1), gem(240, 310, 62, 62)]
    out['\u2212'] = 480, [bar(40, 440, 310, T * 1.1)]
    out['\u00b1'] = 480, [bar(50, 430, 370), up(240, 200, 540), bar(50, 430, 70)]
    out['='] = 480, [bar(40, 440, 400), bar(40, 440, 215)]
    sx = lambda a, b, c, d: brush(line(a, b, c, d), lambda t: T * 1.2 * min(1, .2 + t * 5, .2 + (1 - t) * 5))
    out['\u00d7'] = 440, [sx(60, 140, 380, 470), sx(60, 470, 380, 140), gem(220, 305, 56, 56)]
    lt = [sx(410, 560, 60, 320), sx(60, 330, 410, 90), s.thorn(80, 325, -1, .5)]
    out['<'] = 460, lt; out['>'] = 460, [flip(o, 230) for o in lt]
    out['*'] = 400, [spike(200, C * .72, 200 + 190 * math.cos(a), C * .72 + 200 * math.sin(a), 74) for a in [math.pi * (.5 + .4 * k) for k in range(5)]] + [gem(200, C * .72, 40, 40)]
    out['#'] = 560, [sx(170, -10, 235, 700), sx(340, -10, 405, 700), bar(50, 530, 470), bar(30, 510, 225)]
    out['%'] = 720, Pen(300, 62).oval(170, 545, 100, 140, 1.6) + Pen(300, 62).oval(550, 135, 100, 140, 1.6) + [sx(150, -30, 570, 740)]
    out['&'] = 690, [s.slab([(640, 380), (560, 170), (380, 20), (170, 40), (90, 200), (200, 370), (370, 510), (390, 650), (270, 715), (165, 620), (220, 450), (420, 200), (660, -40)], .72, .98, .07), s.thorn(84, 215, -1, .7), spike(560, 370, 700, 410, 70)]
    out['@'] = 860, Pen(X, 74).oval(425, 300, 130, 165, 1.6) + [s.slab([(560, 440), (545, 200), (640, 130), (760, 260), (740, 520), (560, 700), (330, 710), (130, 540), (95, 270), (220, 20), (460, -80), (690, -20)], .55, .80, .08)]
    so = letter('S', 640, 88)
    out['$'] = so[0] + 10, [[(a, b + 40) for a, b in o] for o in so[1]] + [spike(so[0] * .52, 560, so[0] * .52, C * 1.12, 74), spike(so[0] * .52, 160, so[0] * .52, -100, 74)]
    out['^'] = 460, [sx(70, 430, 230, 730), sx(390, 430, 230, 730), spike(230, 640, 230, 800, 70)]
    out['~'] = 480, [s.slab([(40, 250), (140, 370), (240, 310), (340, 250), (440, 370)], .7, .85, .25)]
    out['\u00b0'] = 300, Pen(300, 56).oval(150, C * .84, 88, 105, 1.6)
    out['\u2192'] = 700, [bar(40, 600, 300), sx(420, 510, 660, 300), sx(420, 90, 660, 300), gem(120, 300, 44, 66)]
    return out

def everything():
    out = {' ': (220, [])}
    out.update(marks())
    for c in '0123456789': out[c] = digit(c)
    for c in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ':
        for k, H, w in ((c, CAP, 104), (c.lower(), SMALL, 92)):
            wide, shapes = letter(c, H, w)
            # Leaning letters sit closer to the next one, and J's hook needs room before it
            if c in 'VWXY': wide -= w * .5
            if c == 'J': wide += w * .45; shapes = [[(x + w * .45, y) for x, y in p] for p in shapes]
            out[k] = wide, shapes
    acute = lambda g, H: (g[0], g[1] + [spike(g[0] * .42, H + 60, g[0] * .72, H + 210, 80)])
    out['\u00e9'], out['\u00c9'] = acute(out['e'], SMALL), acute(out['E'], CAP - 60)
    return dict(sorted(out.items()))

# ---- Wear ----

def noise(x, y, s):
    i, j = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64); u, v = x - i, y - j
    def h(i, j):
        n = (i * 374761393 + j * 668265263 + s * 974634777) & 0xffffffff
        n = ((n ^ (n >> 13)) * 1274126177) & 0xffffffff
        return ((n ^ (n >> 16)) & 0xffff) / 65535
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a, b = h(i, j), h(i, j + 1)
    a = a + (h(i + 1, j) - a) * u; b = b + (h(i + 1, j + 1) - b) * u
    return a + (b - a) * v

def inside(p, x, y):
    """How far each point is inside a polygon, below 0 outside it."""
    d, c = np.full(x.shape, 1e9), np.zeros(x.shape, bool)
    for (ax, ay), (bx, by) in zip(p, p[1:] + p[:1]):
        ex, ey, wx, wy = bx - ax, by - ay, x - ax, y - ay
        if ex == 0 and ey == 0: continue
        t = np.clip((wx * ex + wy * ey) / (ex * ex + ey * ey), 0, 1)
        d = np.minimum(d, (wx - ex * t) ** 2 + (wy - ey * t) ** 2)
        if ey: c ^= ((ay > y) != (by > y)) & (x < ex * (y - ay) / ey + ax)
    return np.sqrt(d) * np.where(c, 1, -1)

def worn(shapes, x, y, seed):
    d = np.full(x.shape, -99.0)
    for p in shapes: d = np.maximum(d, inside(p, x, y))
    ox = x + seed * 777
    d = d + (noise(ox / 17, y / 17, 1) - .5) * 9 + (noise(ox / 46, y / 46, 2) - .5) * 8          # chipped edge
    d -= np.maximum(0, noise(ox / 34, y / 34, 3) - .74) * 105                                    # pieces broken off the edge
    pit = noise(ox / 21, y / 21, 4) * .65 + noise(ox / 9, y / 9, 5) * .35                        # flakes missing from the face
    s = noise((ox * .8 + y * .6) / 15, (y * .8 - ox * .6) / 260, 6)                              # scratches
    return np.minimum(np.minimum(d, (.835 - pit) * 190), (.945 - s) * 160)

# ---- Outlines ----

def trace(v, x0, y0, g):
    """Closed outlines around where v is above 0, with the inside on the right."""
    on = v > 0; nxt = {}; pos = {}
    def cut(k):
        if k not in pos:
            j, i, up = k; a = v[j, i]; b = v[j + 1, i] if up else v[j, i + 1]; t = a / (a - b)
            pos[k] = (x0 + (i + (0 if up else t)) * g, y0 + (j + (t if up else 0)) * g)
        return k
    code = on[:-1, :-1] * 1 + on[:-1, 1:] * 2 + on[1:, 1:] * 4 + on[1:, :-1] * 8
    for j, i in zip(*np.nonzero((code > 0) & (code < 15))):
        B, R, T, L = (j, i, 0), (j, i + 1, 1), (j + 1, i, 0), (j, i, 1)
        for a, b in {1: [(B, L)], 2: [(R, B)], 3: [(R, L)], 4: [(T, R)], 5: [(B, L), (T, R)], 6: [(T, B)], 7: [(T, L)], 8: [(L, T)], 9: [(B, T)], 10: [(R, B), (L, T)], 11: [(R, T)], 12: [(L, R)], 13: [(B, R)], 14: [(L, B)]}[int(code[j, i])]:
            nxt[cut(b)] = cut(a)
    out = []
    while nxt:
        k = first = next(iter(nxt)); loop = []
        while True:
            loop.append(pos[k]); k = nxt.pop(k)
            if k == first: break
        out.append(loop)
    return out

def area(p): return sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(p, p[1:] + p[:1])) / 2
def within(p, q):
    c = False
    for (ax, ay), (bx, by) in zip(p, p[1:] + p[:1]):
        if (ay > q[1]) != (by > q[1]) and q[0] < (bx - ax) * (q[1] - ay) / (by - ay) + ax: c = not c
    return c

def simple(p, far):
    """Leaves out points that are within `far` of the line without them."""
    def go(a, b):
        (ax, ay), (bx, by) = p[a], p[b]; l = math.hypot(bx - ax, by - ay) or 1; best, at = far, None
        for k in range(a + 1, b):
            d = abs((p[k][0] - ax) * (by - ay) - (p[k][1] - ay) * (bx - ax)) / l
            if d > best: best, at = d, k
        return [a] if at is None else go(a, at) + go(at, b)
    half = max(range(len(p)), key=lambda k: math.dist(p[0], p[k])); p = p + p[:1]
    return [p[k] for k in go(0, half) + go(half, len(p) - 1)]

def outline(shapes, seed, g=5):
    if not shapes: return []
    xs, ys = [q[0] for p in shapes for q in p], [q[1] for p in shapes for q in p]
    x0, y0 = min(xs) - 30, min(ys) - 30
    x, y = np.meshgrid(np.arange(x0, max(xs) + 30, g), np.arange(y0, max(ys) + 30, g))
    loops = trace(worn(shapes, x, y, seed), x0, y0, g)
    # Clockwise is solid. Loose specks and pinholes go
    solid = [p for p in loops if area(p) < -900]
    holes = [p for p in loops if area(p) > 70 and any(within(q, p[0]) for q in solid)]
    out = []
    for p in solid + holes:
        r = []
        for q in simple(p, 1.3):
            q = (round(q[0]), round(q[1]))
            if not r or r[-1] != q: r.append(q)
        if r[0] == r[-1]: r.pop()
        if len(r) > 2: out.append(r)
    return out

# ---- The file ----

def glyph(loops):
    if not loops: return b''
    pts = [q for p in loops for q in p]; xs, ys = [q[0] for q in pts], [q[1] for q in pts]
    flags, dx, dy, last = b'', b'', b'', (0, 0)
    for q in pts:
        f = 1; a = q[0] - last[0]; b = q[1] - last[1]; last = q
        if a == 0: f |= 16
        elif abs(a) < 256: f |= 2 | (16 if a > 0 else 0); dx += bytes([abs(a)])
        else: dx += struct.pack('>h', a)
        if b == 0: f |= 32
        elif abs(b) < 256: f |= 4 | (32 if b > 0 else 0); dy += bytes([abs(b)])
        else: dy += struct.pack('>h', b)
        flags += bytes([f])
    ends, n = b'', -1
    for p in loops: n += len(p); ends += struct.pack('>H', n)
    d = struct.pack('>5h', len(loops), min(xs), min(ys), max(xs), max(ys)) + ends + b'\0\0' + flags + dx + dy
    return d + b'\0' * (-len(d) % 4)

def kerning(ids):
    """Pairs that would otherwise leave a hole between them."""
    pairs = {}
    for l, r, k in [('A', 'VWYT', -70), ('L', 'TVWY', -70), ('P', 'AJ', -60), ('T', 'AJ', -60), ('VWY', 'AJ', -70), ('F', 'AJ', -55), ('R', 'TVWY', -20)]:
        for a in l:
            for b in r:
                for x, y, z in ((a, b, 1), (a.lower(), b.lower(), .8), (a, b.lower(), .8)): pairs[ids[x], ids[y]] = round(k * z)
    n = len(pairs); e = int(math.log2(n))
    return struct.pack('>HHHHHHHHH', 0, 1, 0, 14 + 6 * n, 1, n, 6 << e, e, 6 * n - (6 << e)) + b''.join(struct.pack('>HHh', a, b, v) for (a, b), v in sorted(pairs.items()))

def font(glyphs):
    chars = list(glyphs); ids = {c: k + 1 for k, c in enumerate(chars)}
    box = [[(60, 0), (60, 700), (400, 700), (400, 0)], [(110, 50), (350, 50), (350, 650), (110, 650)]]
    loops = [box] + [outline(s, k) for k, (_, s) in enumerate(glyphs.values())]
    wide = [460] + [round(a) for a, _ in glyphs.values()]
    data = [glyph(l) for l in loops]; at = [0]
    for d in data: at.append(at[-1] + len(d))
    pts = [q for l in loops for p in l for q in p]; left = [min((q[0] for p in l for q in p), default=0) for l in loops]
    x0, y0, x1, y1 = min(q[0] for q in pts), min(q[1] for q in pts), max(q[0] for q in pts), max(q[1] for q in pts)
    n = len(loops); codes = [ord(c) for c in chars]
    runs = []
    for c in codes:
        if runs and runs[-1][1] == c - 1: runs[-1][1] = c
        else: runs.append([c, c])
    runs.append([0xffff, 0xffff]); k = len(runs); e = int(math.log2(k))
    H = lambda v: b''.join(struct.pack('>H', q & 0xffff) for q in v)
    sub = H([k * 2, 2 << e, e, 2 * k - (2 << e)]) + H(r[1] for r in runs) + H([0]) + H(r[0] for r in runs) + H([ids[chr(r[0])] - r[0] for r in runs[:-1]] + [1]) + H([0] * k)
    names = {0: 'Made for PoE 2 Build Helper', 1: NAME, 2: 'Regular', 3: f'{NAME} {VERSION}', 4: NAME, 5: f'Version {VERSION}', 6: NAME, 10: 'Worn, thorny gothic small capitals'}
    text = {i: t.encode('utf-16-be') for i, t in names.items()}; rec = store = b''
    for i, t in text.items(): rec += struct.pack('>6H', 3, 1, 0x409, i, len(t), len(store)); store += t
    T = {
        'head': struct.pack('>IIIIHHQQ4hHHhhh', 0x10000, 0x10000, 0, 0x5F0F3CF5, 3, 1000, 0xE0000000, 0xE0000000, x0, y0, x1, y1, 0, 8, 2, 1, 0),
        'hhea': struct.pack('>I3hH3h3h4hhH', 0x10000, ASCENT, DESCENT, 0, max(wide), min(left), 0, x1, 1, 0, 0, 0, 0, 0, 0, 0, n),
        'maxp': struct.pack('>I14H', 0x10000, n, max(sum(map(len, l)) for l in loops), max(map(len, loops)), 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0),
        'OS/2': struct.pack('>HhHHH10hh10BIIII4sHHHhhhHHIIhhHHH', 3, sum(wide) // n, 400, 5, 0, 650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0, *[0] * 10, 0x80000003, 0, 0, 0, b'NONE', 0x40, min(codes), min(max(codes), 0xffff), ASCENT, DESCENT, 0, ASCENT, -DESCENT, 1, 0, SMALL, CAP, 0, 32, 2),
        'hmtx': b''.join(struct.pack('>Hh', a, l) for a, l in zip(wide, left)),
        'cmap': struct.pack('>HHHHIHHH', 0, 1, 3, 1, 12, 4, len(sub) + 6, 0) + sub,
        'loca': struct.pack(f'>{n + 1}I', *at), 'glyf': b''.join(data), 'kern': kerning(ids),
        'name': struct.pack('>HHH', 0, len(text), 6 + 12 * len(text)) + rec + store,
        'post': struct.pack('>IIhhIIIII', 0x30000, 0, -120, 50, 0, 0, 0, 0, 0),
    }
    check = lambda d: sum(struct.unpack(f'>{len(d) // 4}I', d)) & 0xffffffff
    k = len(T); e = int(math.log2(k)); head = struct.pack('>IHHHH', 0x10000, k, 16 << e, e, 16 * k - (16 << e)); body = b''; dirs = b''; spot = 12 + 16 * k
    for tag in sorted(T):
        d = T[tag]; pad = d + b'\0' * (-len(d) % 4)
        if tag == 'head': fix = spot + len(body) + 8
        dirs += struct.pack('>4sIII', tag.encode(), check(pad), spot + len(body), len(d)); body += pad
    all_ = bytearray(head + dirs + body); all_[fix:fix + 4] = struct.pack('>I', (0xB1B0AFBA - check(bytes(all_))) & 0xffffffff)
    return bytes(all_), loops

if __name__ == '__main__':
    g = everything(); data, loops = font(g)
    open(sys.argv[1] if len(sys.argv) > 1 else 'thornwrought.ttf', 'wb').write(data)
    print(len(g), 'characters,', sum(len(p) for l in loops for p in l), 'points,', len(data) // 1024, 'KB')
    print('empty:', [c for c, l in zip(g, loops[1:]) if not l and c != ' '])
