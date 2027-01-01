"""Reduce las escenas a los tres tamaños del instalador y las reúne en pocas hojas, con sus medidas."""
import numpy as np, os, sys, json, glob, shutil, math
from PIL import Image
import imagequant
sys.path.insert(0, '/tmp/isla')
D = '/home/user/CalvosCraft-Launcher/src-tauri/instalador/imagenes'; C = '/tmp/isla/c2/'
F = np.array(Image.open('/tmp/isla/fondo.png').convert('RGB').resize((2880, 1800), Image.BICUBIC), np.float32)
B = list(range(31))
ORDEN = [(30, 0), (29, 0)] + [(i, 0) for i in range(21)] + [(None, 0)] + [(i, 1) for i in (21, 22, 25, 26, 23, 24, 28, 27)]
NC, NN, NV = 80, 60, 54
TAPAS = ['ti', 'td', 'fa', 'tf']
def lee(n):
    f = np.load(C + n + '.npz'); x0, y0, x1, y1 = map(int, f['z']); a = np.unpackbits(f['a'])[:(x1 - x0) * (y1 - y0)].reshape(y1 - y0, x1 - x0).astype(np.float32); return f['rgb'].astype(np.float32), a, (x0, y0, x1, y1)
def reduce(p, e):
    k = (p.shape[1] * e // 300, p.shape[0] * e // 300); m = Image.LANCZOS if e < 150 else Image.BICUBIC
    return np.stack([np.array(Image.fromarray(p[..., i], 'F').resize(k, m)) for i in range(p.shape[2])], 2)
def pieza(n, e, caja=None):
    """Recorte con transparencia, ya multiplicada, en puntos de este tamaño: imagen, x, y."""
    rgb, a, (x0, y0, x1, y1) = lee(n)
    X0, Y0, X1, Y1 = caja or (max(x0 // 12 * 12 - 12, 0), max(y0 // 12 * 12 - 12, 0), min(-(-x1 // 12) * 12 + 12, 2880), min(-(-y1 // 12) * 12 + 12, 1800))
    p = np.zeros((Y1 - Y0, X1 - X0, 4), np.float32); u0, v0, u1, v1 = max(x0, X0), max(y0, Y0), min(x1, X1), min(y1, Y1)
    s = slice(v0 - y0, v1 - y0), slice(u0 - x0, u1 - x0); d = slice(v0 - Y0, v1 - Y0), slice(u0 - X0, u1 - X0)
    p[d][..., :3] = rgb[s] * a[s][..., None]; p[d][..., 3] = a[s] * 255
    q = np.clip(reduce(p, e), 0, 255); q[..., 3][q[..., 3] < 3] = 0; q[..., :3] = np.minimum(q[..., :3], q[..., 3:]); return q, X0 * e // 300, Y0 * e // 300
def entera(n, e):
    """La mitad derecha completa, con el cielo detrás."""
    rgb, a, _ = lee(n); return reduce(np.where(a[..., None] > 0, rgb, F[:, 960:]), e)
def sobre(c, q, x, y, f=1.):
    h, w = q.shape[:2]; v = c[y:y + h, x:x + w]; q = q[:v.shape[0], :v.shape[1]] * f; v[:] = q[..., :3] + v * (1 - q[..., 3:] / 255)
def recorta(q, x, y):
    ys, xs = np.where(q[..., 3] > 0); a, b, c, d = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1; return q[a:b, c:d], x + c, y + a
def cuantiza(im, ruta, col=256):
    """im: color multiplicado y transparencia. PNG de paleta con transparencia suave."""
    a = im[..., 3:]; r = np.where(a > 0, im[..., :3] * 255 / np.maximum(a, 1e-3), 0); r = np.clip(np.concatenate([r, a], 2) + .5, 0, 255).astype(np.uint8); r[r[..., 3] == 0] = 0
    q = imagequant.quantize_pil_image(Image.fromarray(r, 'RGBA'), dithering_level=0., max_colors=col, min_quality=0, max_quality=100); q.save(ruta, optimize=True)
class Hoja:
    def __init__(s, ancho): s.W, s.t = ancho, []
    def pon(s, n, q, x, y): s.t.append((n, q, x, y))
    def guarda(s, ruta, notas, col=256):
        x = y = alto = 0; sit = {}
        for k, (n, q, _, _) in sorted(enumerate(s.t), key=lambda t: -t[1][1].shape[0]):
            h, w = q.shape[:2]
            if x + w > s.W: x = 0; y += alto; alto = 0
            sit[k] = (x, y); x += w; alto = max(alto, h)
        im = np.zeros((y + alto, s.W, 4), np.float32)
        for k, (n, q, X, Y) in enumerate(s.t): sx, sy = sit[k]; h, w = q.shape[:2]; im[sy:sy + h, sx:sx + w] = q; notas.append(f'{n}={X},{Y},{w},{h},{sx},{sy}')
        cuantiza(im, ruta, col)
def tira(n, cel, ruta, notas, por):
    """Celdas iguales en filas."""
    x = min(c[1] for c in cel); y = min(c[2] for c in cel); x1 = max(c[1] + c[0].shape[1] for c in cel); y1 = max(c[2] + c[0].shape[0] for c in cel)
    w, h = x1 - x, y1 - y; im = np.zeros((-(-len(cel) // por) * h, por * w, 4), np.float32)
    for k, (q, a, b) in enumerate(cel): u, v = k % por * w + a - x, k // por * h + b - y; im[v:v + q.shape[0], u:u + q.shape[1]] = q
    cuantiza(im, ruta); notas.append(f'{n}={x},{y},{w},{h},{por},{len(cel)}')
def monta(e):
    notas = []; d = f'{D}/{e}-'; desde = 960 * e // 300; W, H = 960 * e // 100, 600 * e // 100
    P = reduce(F, e); c = P.copy(); v = c[:, desde:]; v[:] = np.clip(entera('s00', e), 0, 255); quieta = np.clip(entera('s0b', e), 0, 255); ro = np.clip((v + 1) / (quieta + 1), .3, 3)
    Image.fromarray((np.clip(c, 0, 255) + .5).astype(np.uint8)).save(d + 'fondo.png', optimize=True); c = np.round(np.clip(c, 0, 255))
    tapa = {n: recorta(*pieza('t-' + n, e)) for n in TAPAS}; som, pie = Hoja(1200 * e // 100), Hoja(900 * e // 100)
    for n in TAPAS: pie.pon('tapa-' + n, *tapa[n])
    def sombra(n, T):
        v = c[:, desde:]; m = np.abs(T - v).max(2) > 2.5
        a = np.maximum((1 - T / np.maximum(v, 1)).max(2), ((T - v) / np.maximum(255 - v, 1)).max(2)); a = np.clip(a, 0, 1)
        q = np.concatenate([np.clip(T - v * (1 - a[..., None]), 0, 255), a[..., None] * 255], 2); q[..., 3] = np.round(q[..., 3]); q[..., :3] = np.minimum(q[..., :3], q[..., 3:]); q[~m] = 0
        q, x, y = recorta(q, desde, 0); som.pon(n, q, x, y); sobre(c, q, x, y)
    cel = [recorta(*pieza('n%02d' % j, e)) for j in range(NN)]
    for k, (i, g) in enumerate(ORDEN):
        sombra(f'sombra{k}', np.clip(np.clip(entera('s%02d' % (k + 1), e), 0, 255) * ro, 0, 255))
        if i is None: notas.append(f'noria={k}'); continue
        q, x, y = recorta(*pieza('p%02d' % i, e)); pie.pon(f'pieza{k}', q, x, y); sobre(c, q, x, y); fl = []
        for n in TAPAS[:3] if g == 0 else TAPAS[3:]:
            t, a, b = tapa[n]; m1 = np.zeros(c.shape[:2], bool); m1[y:y + q.shape[0], x:x + q.shape[1]] = q[..., 3] > 0; toca = (m1[b:b + t.shape[0], a:a + t.shape[1]] & (t[..., 3] > 0)).any()
            if toca: sobre(c, t, a, b); fl.append(TAPAS.index(n) + 1)
        notas.append(f'tapas{k}={g},' + ','.join(map(str, (fl + [0] * 4)[:4])))
    sombra('luz', np.clip(entera('s91', e), 0, 255))
    vue = [recorta(*pieza('v%02d' % j, e)) for j in range(NV)]; hv = Hoja(1200 * e // 100)
    for j, t in enumerate(vue): hv.pon(f'vuelo{j}', *t)
    sobre(c, *vue[-1])
    for f in range(4):
        pie.pon(f'globo{f}', *recorta(*pieza(f'g{e}-{f}', e)))
        for q in (0, 2): pie.pon(f'nube{q // 2}{f}', *recorta(*pieza(f'u{e}-{q}{f}', e)))
    tira('celda-noria', cel, d + 'noria.png', notas, 10); tira('celda-corona', [recorta(*pieza('c%02d' % j, e)) for j in range(NC)], d + 'corona.png', notas, 10)
    som.guarda(d + 'sombras.png', notas); pie.guarda(d + 'piezas.png', notas); hv.guarda(d + 'vuelo.png', notas)
    open(f'{D}/{e}-medidas.txt', 'w').write('\n'.join(notas) + '\n')
    fin = c.copy(); sobre(fin, *cel[0]); sobre(fin, *tapa['ti'])
    Image.fromarray(np.clip(fin, 0, 255).astype(np.uint8)).save(f'/tmp/av/fin-{e}.png'); return notas
def ventana(e):
    Z = json.load(open('/tmp/isla/p/z.json')); T = []; W = 720 * e // 100; x = y = alto = 0; notas = []
    k = {n: np.array(Image.open(f'/tmp/isla/p/{e}/{n}.png').convert('RGBA')) for n in Z if os.path.exists(f'/tmp/isla/p/{e}/{n}.png')}
    for n in sorted(k, key=lambda n: -k[n].shape[0]):
        h, w = k[n].shape[:2]
        if x + w > W: x = 0; y += alto; alto = 0
        T.append((n, x, y)); x += w; alto = max(alto, h)
    im = np.zeros((y + alto, W, 4), np.uint8)
    for n, x, y in T: h, w = k[n].shape[:2]; im[y:y + h, x:x + w] = k[n]; notas.append(f'{n}={Z[n][0]},{Z[n][1]},{w},{h},{x},{y}')
    im[im[..., 3] == 0] = 0; Image.fromarray(im).save(f'{D}/ventana-{e}.png', optimize=True); open(f'{D}/ventana-{e}.txt', 'w').write('\n'.join(notas) + '\n')
if __name__ == '__main__':
    shutil.rmtree(D, ignore_errors=True); os.makedirs(D)
    for e in (100, 125, 150): ventana(e)
    from multiprocessing import Pool
    with Pool(3) as p: p.map(monta, (150, 125, 100), chunksize=1)
    os.system(f'ls -la {D}; du -sh {D}')
