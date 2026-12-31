// Pone en la ventana de novedades la actualización que ya está en el servidor de juego. Lo ejecuta el flujo novedades-al-publicar.yml.
// El título, el resumen y las imágenes se dejan antes en scripts/novedades-portada.json y public/img/novedades: hasta que
// el servidor dice que lleva esa actualización, los launchers no la enseñan.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';

const ESTADO = process.env.ESTADO ?? 'https://minecraft.calvos.gg/api/estado';
const MODPACK = process.env.MODPACK ?? 'https://minecraft.calvos.gg/api/launcher/manifest.json';
const JUEGO = process.env.JUEGO ?? 'https://raw.githubusercontent.com/NkrowOne/Calvoscraft/main/mod/src/main/resources/calvoscraft/novedades.json';
const PORTADA = new URL('./novedades-portada.json', import.meta.url);
const VENTANA = new URL('../public/novedades.json', import.meta.url);

const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const get = async (url) => {
  const r = await fetch(url, { signal: AbortSignal.timeout(20_000) });
  if (!r.ok) throw new Error(`${url} ha respondido ${r.status}`);
  return r.json();
};
/** No es un fallo del flujo: se termina sin cambiar nada. */
const stop = (why) => {
  console.log(why);
  process.exit(0);
};

const server = await get(ESTADO).catch((e) => stop(`El servidor no contesta (${e.message}).`));
const id = server?.novedades;
if (!id) stop('El servidor no dice qué novedades lleva.');
if (read(VENTANA)[0].id === id) stop(`La ventana ya enseña «${id}».`);

// El juego y la web se publican por separado: se espera a que la web ya entregue el modpack de esta actualización.
const modpack = await get(MODPACK).catch((e) => stop(`La web no contesta (${e.message}).`));
if (!modpack?.codigo || modpack.codigo !== server.version?.split('/')[0]) stop('La web todavía entrega el modpack anterior.');

const game = await get(JUEGO).catch((e) => stop(`No se han podido leer las novedades del juego (${e.message}).`));
const newest = game?.actualizaciones?.[0]?.id;
if (newest !== id) stop(`El servidor lleva «${id}», pero en main ya está «${newest}».`);
const cover = read(PORTADA);
const entry = cover.actualizaciones[id];
if (!entry) stop(`::warning::Falta «${id}» en scripts/novedades-portada.json: la ventana de novedades sigue con la actualización anterior.`);

if (!entry.date) {
  cover.actualizaciones[id] = { date: new Date().toLocaleDateString('sv-SE', { timeZone: 'Europe/Madrid' }), ...entry };
  fs.writeFileSync(PORTADA, JSON.stringify(cover, null, 2) + '\n');
}
fs.writeFileSync('novedades-del-juego.json', JSON.stringify(game));
try {
  execFileSync('node', [new URL('./novedades.mjs', import.meta.url).pathname, 'novedades-del-juego.json'], { stdio: 'inherit' });
} catch {
  fs.rmSync('novedades-del-juego.json');
  // Lo que falta ya está escrito arriba. Sin marcar el flujo como fallido: se repite cada diez minutos y mandaría un correo cada vez.
  stop('::warning::La ventana de novedades sigue con la actualización anterior: falta algo en scripts/novedades-portada.json.');
}
fs.rmSync('novedades-del-juego.json');
if (process.env.GITHUB_OUTPUT) fs.appendFileSync(process.env.GITHUB_OUTPUT, `titulo=${entry.title}\n`);
console.log(`::notice::La ventana de novedades enseña «${entry.title}».`);
