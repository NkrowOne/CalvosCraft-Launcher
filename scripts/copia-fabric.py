# copia-fabric.py MINECRAFT FABRIC SALIDA.zip: perfil y bibliotecas de Fabric, con la estructura de la carpeta «minecraft» del launcher
# Fabric Loader (Apache 2.0) y Mixin (MIT) llevan su licencia dentro; la de ASM (BSD) va aparte.
import hashlib, json, pathlib, sys, urllib.request, zipfile
mc, fa, salida = sys.argv[1:4]
pide = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={'User-Agent': 'CalvosCraft-Launcher'}), timeout=60).read()
crudo = pide(f'https://meta.fabricmc.net/v2/versions/loader/{mc}/{fa}/profile/json')
archivos = {f'versions/fabric-{mc}-{fa}.json': crudo}
for l in json.loads(crudo)['libraries']:
    g, a, v = l['name'].split(':'); ruta = f"{g.replace('.', '/')}/{a}/{v}/{a}-{v}.jar"; url = l['url'].rstrip('/') + '/' + ruta
    sha1 = l.get('sha1')
    if not sha1:
        sha1 = pide(url + '.sha1').decode().split()[0]; archivos[f'libraries/{ruta}.sha1'] = sha1.encode()
    jar = pide(url); assert hashlib.sha1(jar).hexdigest() == sha1, ruta
    archivos[f'libraries/{ruta}'] = jar
archivos['libraries/org/ow2/asm/LICENSE.txt'] = pathlib.Path(__file__).with_name('licencia-asm.txt').read_bytes()
with zipfile.ZipFile(salida, 'w', zipfile.ZIP_STORED) as z:
    for n, b in sorted(archivos.items()):
        i = zipfile.ZipInfo('minecraft/' + n, (2027, 1, 1, 0, 0, 0)); i.create_system = 3; i.external_attr = 0o644 << 16
        z.writestr(i, b)
print(hashlib.sha256(open(salida, 'rb').read()).hexdigest(), len(archivos), 'archivos', sum(map(len, archivos.values())))
