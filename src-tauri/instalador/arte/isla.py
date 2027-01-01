"""La isla de bloques del instalador: modelo, luz y cuadros. Uso: isla.py <salida> [cuadros...]"""
import math, os, sys
import numpy as np
from numba import njit, prange

N, H, G = 128, 132, 44           # Lado, alto y altura del suelo
PAL = [((0, 0, 0), 0)]
IDX = {}
def color(h, luz=0.0):
    k = (h, luz)
    if k not in IDX:
        c = tuple(int(h[i:i + 2], 16) / 255 for i in (0, 2, 4))
        PAL.append((tuple(v ** 2.2 for v in c), luz)); IDX[k] = len(PAL) - 1
    return IDX[k]
rng = np.random.default_rng(7)
def varia(hs):
    ids = [color(h) for h in hs]
    return lambda: ids[rng.integers(len(ids))]

HIERBA = varia(['5fae3c', '68b843', '57a338', '6fbf4a'])
TIERRA = varia(['7a5236', '6d4830', '855b3d'])
ROCA = varia(['6b7689', '5e697c', '76819a', '556073'])
BLANCO = varia(['f3f1ea', 'ece9df', 'f8f6f0'])
PIEDRA = varia(['d9d2c2', 'cfc7b5', 'e2dccd'])
OSCURA = varia(['3a4256', '414a60'])
VERDE = varia(['3f8f34', '4a9e3b', '357f2d', '56ab42'])
CEREZO = varia(['f3a6c4', 'f7b9d1', 'ec93b6', 'fbcbdd'])
MADERA = varia(['8a5a34', '7c4f2c'])
CRISTAL = varia(['4f9fe0', '61b0ee', '4490d2', '72bdf4'])
AZUL = varia(['2459a6', '1f4e95'])
LADRILLO = varia(['c4603f', 'b85636', 'ce6d4a'])
TEJA = varia(['34508a', '2c467c'])
AGUA = varia(['3fb0e8', '58c0f0', '35a3dc'])
c = color
ORO, ORO2, ORO3 = c('ffa714', .14), c('ee8a0a', .10), c('ffcb45', .20)
VENTANA = c('ffc25a', 1.35)
FAROL = c('ffdc90', 3.2)
ROJO, NIEVE, NEGRO, AMAR = c('e2413f'), c('f7f8fc'), c('272c3a'), c('ffc933')
RUBI, ZAFIRO = c('ff4a5e', .7), c('45b6ff', .7)

class Pieza:
    """Un grupo de bloques en coordenadas del mundo."""
    def __init__(s, t=0.0): s.v, s.t = {}, t
    def pon(s, x, y, z, col): s.v[(int(x), int(y), int(z))] = col() if callable(col) else col
    def quita(s, x, y, z): s.v.pop((int(x), int(y), int(z)), None)
    def caja(s, x0, y0, z0, x1, y1, z1, col):
        for x in range(x0, x1 + 1):
            for y in range(y0, y1 + 1):
                for z in range(z0, z1 + 1): s.pon(x, y, z, col)
    def malla(s):
        a = np.array(list(s.v), int); o = a.min(0) - 1; g = np.zeros(a.max(0) - o + 2, np.uint8)
        for k, col in s.v.items(): g[tuple(np.array(k) - o)] = col
        return g, o

def ruido(x, z, s): return math.sin(x * .11 + s) * math.cos(z * .13 - s * 1.7) + .5 * math.sin(x * .27 + z * .21 + s * 3)

base, piezas = Pieza(), []
def nueva(t): p = Pieza(t); piezas.append(p); return p
CX = CZ = 64
borde = lambda x, z: 51 + 3.2 * ruido(x, z, 1.0) + 2 * math.sin(6 * math.atan2(z - CZ, x - CX))

for x in range(N):
    for z in range(N):
        d = math.hypot(x - CX, z - CZ); b = borde(x, z)
        if d > b: continue
        f = max(0, 1 - (d / b) ** 1.7)
        hondo = int(3 + 29 * f + 5 * max(0, ruido(x * 2.3, z * 2.3, 4)) + rng.integers(0, 3) * (d > b - 9))
        base.pon(x, G, z, HIERBA)
        for k in range(1, hondo + 1):
            y = G - k
            if y < 1: break
            base.pon(x, y, z, HIERBA if k == 1 and d > b - 1.5 and rng.random() < .6 else TIERRA if k < 5 + (x * 7 + z * 3) % 3 else ROCA)
# Vetas de oro y diamante en la roca
for _ in range(26):
    a, y = rng.random() * 2 * math.pi, rng.integers(18, G - 8); col = [ORO3, ORO, c('6ff0ee', .5)][rng.integers(3)]
    for r in range(60, 2, -1):
        x, z = int(CX + r * math.cos(a)), int(CZ + r * math.sin(a))
        if (x, y, z) in base.v:
            for dx, dy, dz in [(0, 0, 0), (0, 1, 0), (1, 0, 0), (0, 0, 1), (0, 1, 1)]:
                if (x + dx, y + dy, z + dz) in base.v: base.pon(x + dx, y + dy, z + dz, col)
            break
# Plaza y caminos ajedrezados
for x in range(N):
    for z in range(N):
        d = math.hypot(x - CX, z - CZ)
        if (x, G, z) not in base.v: continue
        if d < 21:
            base.pon(x, G, z, AZUL if 19 <= d else PIEDRA if 13 <= d else OSCURA if 11.4 <= d else (BLANCO if (x // 3 + z // 3) % 2 else PIEDRA))
        elif abs(x - CX) <= 4 or abs(z - CZ) <= 4:
            e = abs(x - CX) if abs(x - CX) <= 4 else abs(z - CZ)
            base.pon(x, G, z, OSCURA if e == 4 else (NIEVE if (x // 2 + z // 2) % 2 else c('4c566e')))
for x in range(N):   # Fuente
    for z in range(N):
        d = math.hypot(x - CX, z - CZ)
        if d < 8.5: base.pon(x, G + 1, z, BLANCO if d > 7 else AGUA)
        if 7.6 < d < 8.5: base.pon(x, G + 2, z, BLANCO)
        if d < 3: base.pon(x, G + 2, z, BLANCO)
        if d < 2: base.pon(x, G + 3, z, BLANCO)
        if d < 1.2: base.pon(x, G + 4, z, AGUA)

def farol(p, x, z):
    p.caja(x, G + 1, z, x, G + 7, z, NEGRO); p.pon(x, G + 8, z, FAROL); p.pon(x, G + 9, z, NEGRO)
def arbol(p, x, z, h, r, hoja):
    p.caja(x, G + 1, z, x + 1, G + h, z + 1, MADERA)
    cy = G + h + r * .5
    for a in range(-r - 1, r + 2):
        for b in range(-r - 1, r + 2):
            for d in range(-r - 1, r + 2):
                q = math.sqrt(a * a + (b * 1.2) ** 2 + d * d)
                if q < r + .5 * ruido(a * 9 + x, d * 9 + b * 5, 2) - (rng.random() < .15): p.pon(x + a, cy + b, z + d, hoja)
for i in range(8):
    a = i * math.pi / 4 + math.pi / 8; farol(base, round(CX + 17 * math.cos(a)), round(CZ + 17 * math.sin(a)))
arbol(base, 96, 98, 7, 6, VERDE); arbol(base, 30, 100, 6, 5, CEREZO); arbol(base, 104, 44, 6, 5, CEREZO)
for _ in range(90):  # Flores
    x, z = rng.integers(14, 114, 2)
    if base.v.get((x, G, z)) in {IDX[(h, 0.0)] for h in ['5fae3c', '68b843', '57a338', '6fbf4a']} and (x, G + 1, z) not in base.v:
        base.pon(x, G + 1, z, [ROJO, AMAR, NIEVE, c('c77dff'), VERDE][rng.integers(5)])

def torre(x0, z0, l, plantas, t0, dt):
    """Rascacielos escalonado, de abajo arriba."""
    y, t = G + 1, t0
    for i, (m, n) in enumerate(plantas):
        a, b = x0 + m, x0 + l - 1 - m; e, f = z0 + m, z0 + l - 1 - m
        for k in range(n):
            p = nueva(t); t += dt
            for yy in range(y, y + 5):
                for x in range(a, b + 1):
                    for z in range(e, f + 1):
                        if a < x < b and e < z < f and yy < y + 4: continue
                        u = x - a if z in (e, f) else z - e
                        esq = x in (a, b) and z in (e, f)
                        if yy == y + 4 or esq or u % 4 == 0: p.pon(x, yy, z, BLANCO)
                        else: p.pon(x, yy, z, VENTANA if (u // 4 * 7 + (yy - y) // 4 + k * 5 + i * 3 + (x == b) * 2) % 5 == 0 else CRISTAL)
            y += 5
        p = nueva(t - dt / 2)
        for x in range(a - 1, b + 2):
            for z in range(e - 1, f + 2):
                if x in (a - 1, b + 1) or z in (e - 1, f + 1): p.pon(x, y, z, VERDE if rng.random() < .7 else BLANCO)
                p.pon(x, y - 1, z, BLANCO)
        y += 1
    return y
CIMA = torre(30, 26, 20, [(0, 4), (2, 4), (5, 3)], .02, .045)
def balcones(cx, cz, r, n, t0, dt):
    """Edificio redondo con jardines en cada planta."""
    y = G + 1
    for k in range(n):
        p = nueva(t0 + k * dt)
        for x in range(cx - r - 3, cx + r + 4):
            for z in range(cz - r - 3, cz + r + 4):
                d = math.hypot(x - cx, z - cz)
                if d <= r + 2.4:
                    p.pon(x, y + 4, z, BLANCO)
                    if d > r + 1.4: p.pon(x, y + 5, z, VERDE if (math.atan2(z - cz, x - cx) * 5 + k * 2) % 3 < 1.7 else BLANCO)
                if r - 1 < d <= r:
                    w = int((math.atan2(z - cz, x - cx) + math.pi) * r / 3)
                    for yy in range(y, y + 4): p.pon(x, yy, z, (VENTANA if (w * 5 + k * 3) % 7 < 2 else CRISTAL) if w % 3 else MADERA)
        y += 5
    p = nueva(t0 + n * dt); arbol(p, cx - 1, cz - 1, 3, 4, VERDE)
    p.v = {(x, yy - G - 1 + y, z): q for (x, yy, z), q in p.v.items()}
balcones(88, 34, 10, 6, .16, .07)
def casa(x, z, w, l, h, t, pared, tejado):
    p = nueva(t); y = G + 1
    for a in range(w):
        for b in range(l):
            for yy in range(h):
                if a in (0, w - 1) or b in (0, l - 1):
                    esq = a in (0, w - 1) and b in (0, l - 1); u = a if b in (0, l - 1) else b
                    p.pon(x + a, y + yy, z + b, MADERA if esq else VENTANA if yy in (3, 4) and u % 5 in (2, 3) else pared)
    p.caja(x + w - 1, y, z + l // 2 - 1, x + w - 1, y + 4, z + l // 2, MADERA)
    p = nueva(t + .05)
    for k in range(l // 2 + 1):
        for a in range(-1, w + 1):
            for b in {k - 1, l - k}: p.pon(x + a, y + h + k, z + b, tejado)
        for a in (0, w - 1):
            for b in range(k, l - k): p.pon(x + a, y + h + k, z + b, pared)
    p.caja(x + 2, y + h + 2, z + 2, x + 3, y + h + 8, z + 3, LADRILLO)
casa(92, 70, 13, 11, 8, .40, BLANCO, TEJA)
casa(76, 92, 12, 10, 7, .52, LADRILLO, varia(['3d4456', '474f64']))
def puesto(x, z, tela, t):
    p = nueva(t); y = G + 1
    for a, b in ((0, 0), (8, 0), (0, 6), (8, 6)): p.caja(x + a, y, z + b, x + a, y + 5, z + b, MADERA)
    p.caja(x, y, z + 5, x + 8, y + 2, z + 5, MADERA)
    for a in range(1, 8): p.pon(x + a, y + 3, z + 5, [ROJO, AMAR, c('f08a2c'), c('7ac74f')][a % 4])
    for a in range(-1, 10):
        for b in range(-1, 8): p.pon(x + a, y + 6 + (2 if 2 <= b <= 4 else 1 if 1 <= b <= 5 else 0), z + b, tela if a // 2 % 2 else NIEVE)
puesto(50, 90, ROJO, .60); puesto(74, 50 + 26, c('2f6fd0'), .66) if False else None
puesto(42, 101, c('2f6fd0'), .66)
p = nueva(.70); arbol(p, 78, 109, 6, 5, CEREZO)
p = nueva(.72); arbol(p, 108, 62, 6, 5, VERDE)
p = nueva(.75); arbol(p, 24, 58, 7, 5, VERDE)
p = nueva(.77); arbol(p, 64, 20, 7, 6, CEREZO)

# Noria: soporte fijo y rueda aparte, que gira
NOR = np.array([26., G + 27., 80.]); GIRO = math.radians(38)
R = 20
sop = Pieza()
for s in (-1, 1):
    for k in range(27):
        for q in (0, 1):
            w = k * .42; sop.pon(s * w + (q if s < 0 else -q), -k, 5, NIEVE); sop.pon(s * w + (q if s < 0 else -q), -k, -5, NIEVE)
sop.caja(-1, -1, -5, 1, 1, 5, AZUL); sop.caja(-13, -27, -7, 13, -26, 7, PIEDRA); sop.caja(-4, -25, 6, 4, -21, 6, AZUL)
for a in range(-3, 4, 2): sop.pon(a, -23, 7, ORO3)
sop.caja(-1, -1, 6, 1, 1, 6, ORO)
RAD = 10
# Diez radios y diez tramos iguales: al girar un décimo de vuelta, la rueda queda idéntica y el bucle no salta
radio, tramo = Pieza(), Pieza()
for z in (-3, 3):
    radio.caja(2, 0, z, 20, 0, z, NIEVE); radio.pon(20, 0, z, FAROL)
    tramo.caja(19, -6, z, 19, 6, z, NIEVE); tramo.caja(14, -4, z, 14, 4, z, c('8fc4f2')); tramo.pon(19, 0, z, FAROL)
radio.caja(20, 0, -2, 20, 0, 2, c('8fc4f2')); radio.caja(14, 0, -2, 14, 0, 2, c('8fc4f2'))
cabina = Pieza()
cabina.caja(-2, -6, -2, 2, -3, 2, ORO); cabina.caja(-2, -4, -2, 2, -4, 2, NIEVE); cabina.caja(-2, -2, -2, 2, -2, 2, AZUL); cabina.pon(0, -1, 0, NEGRO)

# Corona
corona = Pieza()
for x in range(-10, 11):
    for z in range(-10, 11):
        m = max(abs(x), abs(z)); n = min(abs(x), abs(z))
        if m not in (9, 10): continue
        alto = 5 + max(0, 9 - 2 * n) if n <= 4 else 5 + max(0, 2 * (n - 5) - 1) if n < 9 else 13
        for y in range(alto):
            if m == 9 and y > alto - 2: continue
            corona.pon(x, y, z, ORO2 if y in (0, 1) else ORO3 if y == alto - 1 or y == 2 else ORO)
        if m == 10 and n <= 1 and 5 <= y and True:
            for yy in (5, 6, 7): corona.pon(x, yy, z, RUBI)
        if m == 10 and n in (6, 7):
            for yy in (4, 5): corona.pon(x, yy, z, ZAFIRO)
# Globo
globo = Pieza()
for x in range(-9, 10):
    for y in range(-11, 11):
        for z in range(-9, 10):
            r = 9 if y >= 0 else 9 * (1 - (y / 14) ** 2) - .0
            d = math.sqrt(x * x + z * z + (y * y if y > 0 else 0))
            if r - 1.5 < d <= r: globo.pon(x, y, z, [c('2f6fd0'), NIEVE, AMAR][int((math.atan2(z, x) + math.pi) / math.pi * 6) % 3])
globo.caja(-2, -19, -2, 2, -16, 2, MADERA); globo.caja(-2, -15, -2, 2, -15, 2, ORO)
for a in (-2, 2):
    for b in (-2, 2): globo.caja(a, -14, b, a, -11, b, NEGRO)
globo.pon(0, -13, 0, FAROL)
def nube(l):
    p = Pieza()
    for x, y, z, r in l:
        for a in range(-r, r + 1):
            for b in range(-r, r + 1):
                for d in range(-r, r + 1):
                    if a * a + (b * 1.7) ** 2 + d * d <= r * r: p.pon(x + a, y + b, z + d, NIEVE)
    return p
nubes = [(nube([(0, 0, 0, 8), (9, -1, 3, 6), (-9, -1, -2, 5), (4, 2, -4, 6)]), (108, 22, 100)), (nube([(0, 0, 0, 6), (7, -1, 0, 4), (-6, 0, 2, 4)]), (6, 40, 112)),
         (nube([(0, 0, 0, 7), (8, 0, -2, 5), (-7, -1, 1, 5)]), (122, 78, 34))]

# ---------------------------------------------------------------- Dibujo
FOCO = np.array([64., 56., 64.]); YAW, PITCH, DIST = math.radians(45), math.radians(27), 520.
ojo = FOCO + DIST * np.array([math.cos(PITCH) * math.sin(YAW), math.sin(PITCH), math.cos(PITCH) * math.cos(YAW)])
ade = (FOCO - ojo) / DIST; der = np.cross(ade, [0, 1, 0]); der /= np.linalg.norm(der); arr = np.cross(der, ade)
SOL = np.array([.10, .62, .78]); SOL /= np.linalg.norm(SOL)

@njit(fastmath=True, inline='never')
def traza(g, ox, oy, oz, dx, dy, dz, tmax):
    nx, ny, nz = g.shape; t0, t1 = 0., tmax; eje = -1
    for a in range(3):
        o = (ox, oy, oz)[a]; d = (dx, dy, dz)[a]; n = (nx, ny, nz)[a]
        if abs(d) < 1e-9:
            if o < 0 or o >= n: return -1., 0, 0, 0, 0
            continue
        ta, tb = -o / d, (n - o) / d
        if ta > tb: ta, tb = tb, ta
        if ta > t0: t0 = ta; eje = a
        if tb < t1: t1 = tb
    if t0 >= t1: return -1., 0, 0, 0, 0
    e = t0 + 1e-6
    x = min(max(int(math.floor(ox + dx * e)), 0), nx - 1); y = min(max(int(math.floor(oy + dy * e)), 0), ny - 1); z = min(max(int(math.floor(oz + dz * e)), 0), nz - 1)
    sx, sy, sz = (1 if dx > 0 else -1), (1 if dy > 0 else -1), (1 if dz > 0 else -1)
    ix, iy, iz = 1 / (abs(dx) + 1e-12), 1 / (abs(dy) + 1e-12), 1 / (abs(dz) + 1e-12)
    mx = ((x + (sx > 0)) - ox) * sx * ix; my = ((y + (sy > 0)) - oy) * sy * iy; mz = ((z + (sz > 0)) - oz) * sz * iz
    t = t0
    while t < t1:
        if g[x, y, z] and eje >= 0:
            s = (sx, sy, sz)[eje]
            return t, x, y, z, eje * 2 + (s < 0)
        if mx < my and mx < mz: t = mx; mx += ix; x += sx; eje = 0
        elif my < mz: t = my; my += iy; y += sy; eje = 1
        else: t = mz; mz += iz; z += sz; eje = 2
        if x < 0 or y < 0 or z < 0 or x >= nx or y >= ny or z >= nz: break
    return -1., 0, 0, 0, 0

@njit(parallel=True, fastmath=True)
def primarios(g, M, T, o, der, arr, ade, W, Hh, esc, cx, cy, dist, tb, ob, vb, fb, uv, n):
    """M y T llevan del mundo a la malla."""
    oo = M @ o + T; D = M @ der; A = M @ arr; F = M @ ade
    for j in prange(Hh):
        for i in range(W):
            a = (i + .5 - cx) / esc / dist; b = -(j + .5 - cy) / esc / dist
            dx, dy, dz = F[0] + a * D[0] + b * A[0], F[1] + a * D[1] + b * A[1], F[2] + a * D[2] + b * A[2]
            t, x, y, z, f = traza(g, oo[0], oo[1], oo[2], dx, dy, dz, tb[j, i])
            if t > 0:
                tb[j, i] = t; ob[j, i] = n; vb[j, i] = (x * g.shape[1] + y) * g.shape[2] + z; fb[j, i] = f
                px, py, pz = oo[0] + dx * t - x, oo[1] + dy * t - y, oo[2] + dz * t - z
                e = f // 2
                uv[j, i, 0] = min(max(py if e == 0 else px, 0), 1); uv[j, i, 1] = min(max(pz if e < 2 else py, 0), 1)

@njit(fastmath=True)
def lejos(Ce, Ra, a, p, d):
    x, y, z = Ce[a, 0] - p[0], Ce[a, 1] - p[1], Ce[a, 2] - p[2]; t = x * d[0] + y * d[1] + z * d[2]
    return t < -Ra[a] or x * x + y * y + z * z - t * t > Ra[a] ** 2

@njit(parallel=True, fastmath=True)
def ilumina(caras, g, dims, Mi, Ti, esMundo, pal, luz, cielo, sol, soles, mallas, Ms, Ts, Ce, Ra, out):
    """Luz de las cuatro esquinas de cada cara visible."""
    for q in prange(len(caras)):
        v = caras[q] // 6; f = caras[q] % 6; z = v % dims[2]; y = v // dims[2] % dims[1]; x = v // dims[2] // dims[1]
        e = f // 2; s = 1. if f % 2 else -1.
        for k in range(4):
            u, w = .08 + .84 * (k & 1), .08 + .84 * (k >> 1)
            pl = np.array([float(x), float(y), float(z)]); pl[e] += 1.004 if s > 0 else -.004
            nl = np.zeros(3); nl[e] = s
            if e == 0: pl[1] += u; pl[2] += w
            elif e == 1: pl[0] += u; pl[2] += w
            else: pl[0] += u; pl[1] += w
            p = Mi @ (pl - Ti); nn = Mi @ nl; nn /= math.sqrt(nn[0] ** 2 + nn[1] ** 2 + nn[2] ** 2)
            r0 = r1 = r2 = 0.; m = 0
            for i in range(len(cielo)):
                d = cielo[i]; co = d[0] * nn[0] + d[1] * nn[1] + d[2] * nn[2]
                if co <= .02: continue
                m += 1
                libre = True
                for a in range(len(mallas) if not esMundo else 1):
                    if a and lejos(Ce, Ra, a, p, d): continue
                    M = Ms[a]; o2 = M @ p + Ts[a]; d2 = M @ d
                    t, xx, yy, zz, ff = traza(mallas[a], o2[0], o2[1], o2[2], d2[0], d2[1], d2[2], 70.)
                    if t > 0:
                        c = mallas[a][xx, yy, zz]; L = luz[c] * 1.6; h = .17
                        r0 += co * pal[c, 0] * (L + h * 1.15); r1 += co * pal[c, 1] * (L + h); r2 += co * pal[c, 2] * (L + h * 1.1); libre = False; break
                if libre:
                    al = max(d[1], 0.); lado = max(d[0] * sol[0] + d[2] * sol[2], 0.); ba = .35 if d[1] < 0 else 1.
                    r0 += co * (.50 + .10 * al + .35 * lado) * ba; r1 += co * (.62 + .22 * al + .16 * lado) * ba; r2 += co * (.98 + .45 * al) * ba
            fac = 1.25 / len(cielo)
            r0 *= fac; r1 *= fac; r2 *= fac
            co = sol[0] * nn[0] + sol[1] * nn[1] + sol[2] * nn[2]
            if co > 0:
                n = 0
                for i in range(len(soles)):
                    ok = True
                    for a in range(len(mallas)):
                        if a and lejos(Ce, Ra, a, p, soles[i]): continue
                        M = Ms[a]; o2 = M @ p + Ts[a]; d2 = M @ soles[i]
                        if traza(mallas[a], o2[0], o2[1], o2[2], d2[0], d2[1], d2[2], 200.)[0] > 0: ok = False; break
                    n += ok
                S = 2.25 * co * n / len(soles); r0 += S * 1.; r1 += S * .80; r2 += S * .56
            out[q, k, 0] = r0; out[q, k, 1] = r1; out[q, k, 2] = r2

def esfera(n):
    i = np.arange(n) + .5; y = 1 - 2 * i / n; a = math.pi * (1 + 5 ** .5) * i; r = np.sqrt(1 - y * y)
    return np.stack([r * np.cos(a), y, r * np.sin(a)], 1)
CIELO = esfera(220)
_a = esfera(4000); SOLES = np.ascontiguousarray(_a[(_a @ SOL) > .9985]) if ((_a @ SOL) > .9985).any() else SOL[None]
SOLES = np.array([v / np.linalg.norm(v) for v in (SOL + .045 * esfera(14))])

def rot(eje, a):
    c_, s_ = math.cos(a), math.sin(a)
    return np.array([[c_, 0, s_], [0, 1, 0], [-s_, 0, c_]]) if eje == 'y' else np.array([[c_, -s_, 0], [s_, c_, 0], [0, 0, 1]])
class Objeto:
    """Una malla con su postura: mundo = centro + R·esc·(malla + origen)."""
    def __init__(s, pieza=None, malla=None): s.g, s.o = malla or pieza.malla(); s.o = np.array(s.o, float)
    def en(s, centro, R=np.eye(3), esc=1.):
        M = np.ascontiguousarray(R.T / esc); return s.g, M, -M @ np.array(centro, float) - s.o

OB = {k: Objeto(v) for k, v in dict(sop=sop, radio=radio, tramo=tramo, cabina=cabina, corona=corona, globo=globo).items()}
NUB = [(Objeto(p), q) for p, q in nubes]
PZ = [Objeto(p) for p in piezas]
TS = np.array([p.t for p in piezas]); TS = (TS - TS.min()) / (TS.max() - TS.min())
CORONA0 = np.array([64., G + 21., 64.])
CORONA1 = np.array([40., CIMA + 1., 36.])

def suelta(x): return 1 - (1 - x) ** 3
def rebota(x):
    if x < .62: return (x / .62) ** 2
    x = (x - .81) / .19; return 1 - .10 * (1 - x * x)

def escena(avance=0., corona=0., vuelta=0., flota=0.):
    """avance: 0 (isla vacía) a 1 (ciudad entera)."""
    mundo = np.zeros((N, H, N), np.uint8)
    for k, v in base.v.items(): mundo[k] = v
    obj = []
    dur, fin = .13, .80
    for ob_, t in zip(PZ, TS):
        x = (avance - t * (fin - dur)) / dur
        if x <= 0: continue
        if x >= 1:
            g = ob_.g; o = ob_.o.astype(int); m = g > 0; i = np.argwhere(m) + o; ok = ((i >= 0) & (i < [N, H, N])).all(1); i = i[ok]; mundo[i[:, 0], i[:, 1], i[:, 2]] = g[m][ok]
        else:
            ce = ob_.o + np.array(ob_.g.shape) / 2; e = min(1, .15 + 2.4 * x)
            dy = 26 * (1 - rebota(x)); obj.append((ob_.g, *(lambda M: (M, -M @ (ce + [0, dy, 0]) + np.array(ob_.g.shape) / 2.))(np.eye(3) / e)))
    # Noria: baja entera
    x = (avance - .52) / .20
    if x > 0:
        x = min(x, 1); e = min(1, .15 + 1.7 * x); c0 = NOR + [0, 30 * (1 - rebota(x)), 0]; Rg = rot('y', GIRO)
        a = vuelta + (1 - suelta(x)) * 1.2
        obj.append(OB['sop'].en(c0 + .5, Rg, e)); eje = c0 + .5 + e * Rg @ [.5, .5, .5]
        for i in range(RAD):
            b = a + 2 * math.pi * i / RAD
            for pz, g in ((OB['radio'], b), (OB['tramo'], b + math.pi / RAD)):
                Rb = Rg @ rot('z', g); obj.append(pz.en(eje - e * Rb @ [0, .5, .5], Rb, e))
            obj.append(OB['cabina'].en(eje + e * Rg @ np.array([R * math.cos(b), R * math.sin(b), 0]) - e * .9 * Rg @ [.5, 0, .5], Rg, e * .9))
    # Corona: gira sobre la fuente y al final corona la torre
    x = min(max((avance - .82) / .18, 0), 1); s = x * x * (3 - 2 * x)
    c1 = CORONA0 * (1 - s) + CORONA1 * s; c1[1] += 26 * math.sin(math.pi * s) * (1 - s * .4) + flota * (1 - s)
    if avance == 0:  # En el bucle gira sobre su centro exacto y empieza donde empieza la construcción
        m = np.array([.5, 0, .5]) * 1.25; c1 = c1 + rot('y', -math.pi / 2) @ m - rot('y', corona) @ m
    obj.append(OB['corona'].en(c1, rot('y', corona + math.pi * s), 1.25 - .67 * s))
    obj.append(OB['globo'].en([118, 122 + flota * 1.4, 36], rot('y', .5), .95))
    for o, q in NUB: obj.append(o.en(q))
    return mundo, obj

pal = np.array([p[0] for p in PAL]); luz = np.array([float(p[1]) for p in PAL])

def dibuja(mundo, obj, zona=(960, 0, 2880, 1800), escala=11.0, centro=(1980, 990)):
    from numba.typed import List
    W, Hh = zona[2] - zona[0], zona[3] - zona[1]; centro = (centro[0] - zona[0], centro[1] - zona[1])
    mallas = [np.ascontiguousarray(mundo)] + [np.ascontiguousarray(o[0]) for o in obj]
    Ms = [np.eye(3)] + [np.ascontiguousarray(o[1]).astype(float) for o in obj]; Ts = [np.zeros(3)] + [np.ascontiguousarray(o[2]).astype(float) for o in obj]
    tb = np.full((Hh, W), 1e9); ob = np.full((Hh, W), -1, np.int32); vb = np.zeros((Hh, W), np.int64); fb = np.zeros((Hh, W), np.int64); uv = np.zeros((Hh, W, 2), np.float32)
    for n, (g, M, T) in enumerate(zip(mallas, Ms, Ts)): primarios(g, M, T, ojo, der, arr, ade, W, Hh, escala, centro[0], centro[1], DIST, tb, ob, vb, fb, uv, n)
    lg, lM, lT = List(mallas), List(Ms), List(Ts)
    inv_ = [np.linalg.inv(M) for M in Ms]; Ce = np.array([Mi @ (np.array(g.shape) / 2 - T) for g, Mi, T in zip(mallas, inv_, Ts)])
    Ra = np.array([np.linalg.norm(g.shape) / 2 * np.linalg.norm(Mi[:, 0]) for g, Mi in zip(mallas, inv_)])
    img = np.zeros((Hh, W, 3), np.float32); bri = np.zeros((Hh, W), np.float32)
    for n, g in enumerate(mallas):
        m = ob == n
        if not m.any(): continue
        ids = vb[m] * 6 + fb[m]; caras, inv = np.unique(ids, return_inverse=True)
        out = np.zeros((len(caras), 4, 3)); Mi = np.ascontiguousarray(np.linalg.inv(Ms[n]))
        ilumina(caras, g, np.array(g.shape), Mi, Ts[n], n == 0, pal, luz, CIELO, SOL, SOLES, lg, lM, lT, Ce, Ra, out)
        u, w = uv[m][:, :1], uv[m][:, 1:]; L = out[inv]
        l = (L[:, 0] * (1 - u) + L[:, 1] * u) * (1 - w) + (L[:, 2] * (1 - u) + L[:, 3] * u) * w
        col = g.reshape(-1)[vb[m]]
        borde_ = np.minimum(np.minimum(uv[m], 1 - uv[m]).min(1), .5); bis = 1 + .10 * (borde_ < .09)[:, None]  # Canto iluminado
        img[m] = pal[col] * (l * bis + luz[col][:, None] * 1.5); bri[m] = luz[col]
    return img, ob >= 0, bri

def revela(img):
    x = img * .78; x = (x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14)   # ACES
    x = np.clip(x, 0, 1) ** (1 / 2.2); g = x.mean(2, keepdims=True)
    return np.clip(g + (x - g) * 1.12, 0, 1)

def cuadro(zona=(960, 0, 2880, 1800), **k):
    from scipy.ndimage import gaussian_filter
    img, a, bri = dibuja(*escena(**k), zona=zona)
    halo = (img * (bri[..., None] > .6))[::6, ::6]; halo = np.stack([gaussian_filter(halo[..., i], 5) * 1.1 + gaussian_filter(halo[..., i], 16) * 1.2 for i in range(3)], 2)
    return (revela(img) * 255).astype(np.uint8), a, halo.astype(np.float32)
