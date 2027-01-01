"""Dibuja por separado lo que se mueve: cada pieza de la ciudad, su sombra, la noria, la corona, el globo y las nubes.
Uso: escenas.py <parte> <de cuántas>. Guarda en c2/ a triple tamaño (2880 × 1800)."""
import sys, os, math
sys.path.insert(0, '/tmp/isla')
import numpy as np, isla as I
from scipy.ndimage import gaussian_filter
C = '/tmp/isla/c2/'; os.makedirs(C, exist_ok=True)
MIT = (960, 0, 2880, 1800); CEN = (1980., 990.); PX = 11.
OB, G = I.OB, I.G

# --- De atrás hacia delante: (nombre, piezas, grupo). El grupo 1 pasa por delante de la corona
b = list(range(31))
ORDEN = [('p%02d' % i, i, 0) for i in (30, 29)] + [('p%02d' % i, i, 0) for i in range(14)] + [('p%02d' % i, i, 0) for i in range(14, 21)]
ORDEN += [('noria', None, 0)] + [('p%02d' % i, i, 1) for i in (21, 22, 25, 26, 23, 24, 28, 27)]

# Los árboles y faroles del principio se separan del suelo, porque tapan a algunas piezas
def suelto(f):
    """Los bloques sobre el suelo que cumplen f(x, z)."""
    return {k: v for k, v in I.base.v.items() if k[1] > G and f(k[0], k[2])}
dist = lambda x, z, a, c: math.hypot(x - a, z - c)
FAR = [(round(64 + 17 * math.cos(i * math.pi / 4 + math.pi / 8)), round(64 + 17 * math.sin(i * math.pi / 4 + math.pi / 8))) for i in range(8)]
TAPAS = dict(ti=suelto(lambda x, z: dist(x, z, 30.5, 100.5) < 9), td=suelto(lambda x, z: dist(x, z, 104.5, 44.5) < 9),
             tf=suelto(lambda x, z: dist(x, z, 96.5, 98.5) < 10), fa=suelto(lambda x, z: (x, z) in FAR and x + z < 128))

def rejilla(d):
    m = np.zeros((I.N, I.H, I.N), np.uint8)
    for k, v in d.items():
        if 0 <= k[0] < I.N and 0 <= k[1] < I.H and 0 <= k[2] < I.N: m[k] = v
    return m
MUNDO0 = rejilla(I.base.v)
def con(m, i):
    m = m.copy(); p = rejilla(I.piezas[i].v); m[p > 0] = p[p > 0]; return m

def noria(vuelta, dy=0.):
    ob = []; c0 = I.NOR + [0, dy, 0]; Rg = I.rot('y', I.GIRO); ob.append(OB['sop'].en(c0 + .5, Rg)); eje = c0 + .5 + Rg @ [.5, .5, .5]
    for i in range(I.RAD):
        q = vuelta + 2 * math.pi * i / I.RAD
        for pz, g in ((OB['radio'], q), (OB['tramo'], q + math.pi / I.RAD)):
            Rb = Rg @ I.rot('z', g); ob.append(pz.en(eje - Rb @ [0, .5, .5], Rb))
        ob.append(OB['cabina'].en(eje + Rg @ np.array([I.R * math.cos(q), I.R * math.sin(q), 0]) - .9 * Rg @ [.5, 0, .5], Rg, .9))
    return ob
def corona(ang, c, e=1.25):
    """Gira sobre su centro exacto."""
    m = np.array([.5, 0, .5]) * e; return OB['corona'].en(np.array(c) + m0 - I.rot('y', ang) @ m, I.rot('y', ang), e)
m0 = np.array([.5, 0, .5])
C0 = I.CORONA0; C1 = I.CORONA1

def pinta(luz, obj=(), vis=None, ver=(), zona=MIT, centro=CEN):
    """luz: bloques que dan sombra. vis: los que se ven. obj/ver: lo mismo con los objetos sueltos."""
    from numba.typed import List
    W, H = zona[2] - zona[0], zona[3] - zona[1]; cx, cy = centro[0] - zona[0], centro[1] - zona[1]
    vis = luz if vis is None else vis
    mallas = [np.ascontiguousarray(luz)] + [np.ascontiguousarray(o[0]) for o in obj]
    Ms = [np.eye(3)] + [np.ascontiguousarray(o[1]).astype(float) for o in obj]; Ts = [np.zeros(3)] + [np.ascontiguousarray(o[2]).astype(float) for o in obj]
    tb = np.full((H, W), 1e9); ob = np.full((H, W), -1, np.int32); vb = np.zeros((H, W), np.int64); fb = np.zeros((H, W), np.int64); uv = np.zeros((H, W, 2), np.float32)
    ven = [np.ascontiguousarray(vis)] + mallas[1:]
    for n in range(len(mallas)):
        if n and n - 1 not in ver: continue
        I.primarios(ven[n], Ms[n], Ts[n], I.ojo, I.der, I.arr, I.ade, W, H, PX, cx, cy, I.DIST, tb, ob, vb, fb, uv, n)
    lg, lM, lT = List(mallas), List(Ms), List(Ts)
    inv = [np.linalg.inv(M) for M in Ms]; Ce = np.array([Mi @ (np.array(g.shape) / 2 - T) for g, Mi, T in zip(mallas, inv, Ts)])
    Ra = np.array([np.linalg.norm(g.shape) / 2 * np.linalg.norm(Mi[:, 0]) for g, Mi in zip(mallas, inv)])
    img = np.zeros((H, W, 3), np.float32); bri = np.zeros((H, W), np.float32)
    for n, g in enumerate(ven):
        m = ob == n
        if not m.any(): continue
        caras, iv = np.unique(vb[m] * 6 + fb[m], return_inverse=True); out = np.zeros((len(caras), 4, 3))
        I.ilumina(caras, g, np.array(g.shape), np.ascontiguousarray(inv[n]), Ts[n], n == 0, I.pal, I.luz, I.CIELO, I.SOL, I.SOLES, lg, lM, lT, Ce, Ra, out)
        u, w = uv[m][:, :1], uv[m][:, 1:]; L = out[iv]
        l = (L[:, 0] * (1 - u) + L[:, 1] * u) * (1 - w) + (L[:, 2] * (1 - u) + L[:, 3] * u) * w
        col = g.reshape(-1)[vb[m]]; bo = np.minimum(np.minimum(uv[m], 1 - uv[m]).min(1), .5); bis = 1 + .10 * (bo < .09)[:, None]
        img[m] = I.pal[col] * (l * bis + I.luz[col][:, None] * 1.5); bri[m] = I.luz[col]
    return img, ob >= 0, bri
def acaba(img, a, bri):
    """Revelado y resplandor, solo sobre los bloques."""
    h = (img * (bri[..., None] > .6))[::6, ::6]; h = np.stack([gaussian_filter(h[..., i], 5) * 1.1 + gaussian_filter(h[..., i], 16) * 1.2 for i in range(3)], 2)
    h = np.repeat(np.repeat(h, 6, 0), 6, 1)[:img.shape[0], :img.shape[1]]
    for i in range(3): h[..., i] = gaussian_filter(h[..., i], 3)
    x = I.revela(img) * 255; return (np.where(a[..., None], 255 - (255 - x) * np.exp(-h * .55), 0) + .5).astype(np.uint8)
def guarda(n, img, a, bri, zona):
    im = acaba(img, a, bri); ys, xs = np.where(a)
    if n[0] in 's': y0 = x0 = 0; y1, x1 = a.shape
    else: y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    np.savez_compressed(C + n + '.tmp.npz', rgb=im[y0:y1, x0:x1], a=np.packbits(a[y0:y1, x0:x1]), z=np.array([zona[0] + x0, zona[1] + y0, zona[0] + x1, zona[1] + y1])); os.rename(C + n + '.tmp.npz', C + n + '.npz')

NC, NN, NV = 80, 60, 54
ZN, ZC, ZG = (1200, 440, 1860, 1180), (1716, 560, 2484, 1200), (2500, 160, 2880, 680)
def herm(t, a, va, b_, vb_): return a * (2*t**3 - 3*t**2 + 1) + va * (t**3 - 2*t**2 + t) + b_ * (3*t**2 - 2*t**3) + vb_ * (t**3 - t**2)
def trabajos():
    m = MUNDO0; L = []; quieta = [corona(math.pi / 8, C0)]; nor = []
    # s00: la isla del principio, con la sombra media de la corona
    def cero():
        S = 0
        for k in range(4): im, a, br = pinta(MUNDO0, [corona(math.pi / 8 * k, C0)]); S = S + im / 4
        return S, a, br, MIT
    L.append(('s00', cero))
    L.append(('s0b', lambda: (*pinta(MUNDO0, quieta), MIT)))   # Con la corona quieta, como el resto: así se conoce la diferencia
    for k, (n, i, g) in enumerate(ORDEN, 1):
        ant = m; onor = nor
        if i is None: nor = noria(0.)
        else: m = con(m, i)
        def som(ant=ant, m=m, nor=nor): return (*pinta(m, quieta + nor, vis=ant), MIT)
        L.append(('s%02d' % k, som))    # Lo que ya había, con la sombra de la pieza nueva
        if i is not None:
            def pie(m=m, nor=nor, i=i): return (*pinta(m, quieta + nor, vis=rejilla(I.piezas[i].v)), MIT)
            L.append((n, pie))
    fin, NOB = m, nor; nada = np.zeros_like(fin)
    L.append(('s90', lambda: (*pinta(fin, quieta + NOB), MIT)))                     # Sin noria a la vista
    L.append(('s91', lambda: (*pinta(fin, [corona(0, C1, .58)] + NOB), MIT)))       # Con la corona en la torre
    for n, d in TAPAS.items(): L.append(('t-' + n, lambda d=d: (*pinta(MUNDO0, quieta, vis=rejilla(d)), MIT)))
    for j in range(NN):
        def w(j=j): o = noria(2 * math.pi / I.RAD * j / NN); return (*pinta(fin, o, vis=nada, ver=range(len(o)), zona=ZN), ZN)
        L.append(('n%02d' % j, w))
    for j in range(NC):
        def c(j=j): return (*pinta(MUNDO0, [corona(math.pi / 2 * j / NC, C0 + [0, 1.5 * math.sin(2 * math.pi * j / NC), 0])], vis=nada, ver=[0], zona=ZC), ZC)
        L.append(('c%02d' % j, c))
    for j in range(NV):
        def v(j=j):
            t = j / (NV - 1); s = t * t * (3 - 2 * t); e = 1.25 - .67 * s; p = C0 * (1 - s) + C1 * s; p[1] += 26 * math.sin(math.pi * s) * (1 - s * .4)
            return (*pinta(fin, [corona(herm(t, 0, math.radians(58), math.radians(180), 0), p, e)] + NOB, vis=nada, ver=[0]), MIT)
        L.append(('v%02d' % j, v))
    # Cuatro posiciones de un cuarto de punto, para que el globo y las nubes floten sin saltos, en los dos tamaños
    for e, paso in ((100, .75), (125, .6), (150, .5)):
        for f in range(4):
            d = f * paso
            L.append(('g%d-%d' % (e, f), lambda d=d: (*pinta(nada, [OB['globo'].en([118, 122, 36], I.rot('y', .5), .95)], ver=[0], centro=(CEN[0], CEN[1] + d), zona=ZG), ZG)))
            for q in (0, 2):
                o, c_ = I.NUB[q]; L.append(('u%d-%d%d' % (e, q, f), lambda d=d, o=o, c_=c_: (*pinta(nada, [o.en(c_)], ver=[0], centro=(CEN[0] + d, CEN[1])), MIT)))
    return L
if __name__ == '__main__':
    p, n = int(sys.argv[1]), int(sys.argv[2]); T = trabajos()
    if len(sys.argv) > 3: T = [t for t in T if t[0] in sys.argv[3:]]
    for j, (k, f) in enumerate(T):
        if j % n != p or os.path.exists(C + k + '.npz'): continue
        guarda(k, *f())
