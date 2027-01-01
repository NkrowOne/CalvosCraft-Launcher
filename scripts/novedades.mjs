// Pasa las novedades del juego a la ventana del launcher, para escribirlas una sola vez.
// Uso: node scripts/novedades.mjs ruta/a/Calvoscraft/mod/src/main/resources/calvoscraft/novedades.json
// El título, el resumen y las imágenes de cada actualización se ponen en scripts/novedades-portada.json.
import fs from 'node:fs';

const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const cover = read(new URL('./novedades-portada.json', import.meta.url));
const problems = [];

/** Iconos del juego que los launchers ya instalados no conocen: se pone el más parecido de los de NewsWindow.tsx. */
const SIMILAR = [
  [/arma\/(electrica|violin|saxofon|piano)|jukebox/, 'music_disc_cat'],
  [/arma\/lampara/, 'lantern'],
  [/fiesta\/bola/, 'music_disc_cat'],
  [/^(bell|clock)$/, 'goat_horn'],
  [/arma\/(?!guitarra|medianoche|trompeta)/, 'calvoscraft:arma/medianoche'],
  [/premio_|gold_nugget/, 'emerald'],
  [/firework/, 'nether_star'],
  [/_sign$/, 'oak_hanging_sign'],
  [/_bush$/, 'grass_block'],
];
const icon = (name) => SIMILAR.find(([like]) => like.test(name))?.[1] ?? name;

/** En el juego, lo que se escribe o se pulsa va en amarillo: «&e/perfil&f». Aquí, entre comillas invertidas. */
function text(value) {
  // «¤» es el dibujo de la moneda, que solo tiene la letra del juego
  const marked = value.replace(/¤(\d+(?:[\s.]\d{3})*)/g, '$1 monedas').replace(/&e(\s*)(.+?)(\s*)(?:&f|$)/g, '$1`$2`$3');
  if (/&[0-9a-fk-or]/.test(marked)) problems.push(`Color sin convertir: ${value}`);
  return marked;
}

/** El launcher abre la versión de Java. */
const forJava = (entry) => entry.solo !== 'bedrock';

function image(name) {
  if (name && !fs.existsSync(new URL(`../public/img/novedades/${name}`, import.meta.url))) problems.push(`Falta la imagen ${name}`);
  return name;
}

const updates = read(process.argv[2]).actualizaciones.map(({ id, apartados }) => {
  // «announce» y «symbols» solo son para el anuncio de Discord
  const { images = {}, launcher, announce, symbols, ...head } = cover.actualizaciones[id] ?? {};
  if (announce && (!/T\d\d:\d\d[+-]\d\d:\d\d$/.test(announce) || Number.isNaN(Date.parse(announce)))) console.warn(`La hora de «${id}» debe ser como 2027-01-01T22:00+01:00`);
  if (!head.title) problems.push(`Falta «${id}» en novedades-portada.json`);
  const sections = apartados.filter(forJava).map((s) => ({
    icon: icon(s.icono),
    title: s.titulo,
    image: image(images[s.titulo]),
    items: s.cambios.filter(forJava).map((c) => text(c.texto ?? c)),
  }));
  for (const title of Object.keys(images)) {
    if (!sections.some((s) => s.title === title)) problems.push(`«${id}» no tiene ningún apartado «${title}»`);
  }
  // Lo que lleva imagen, primero
  sections.sort((a, b) => Boolean(b.image) - Boolean(a.image));
  if (launcher) sections.push({ icon: 'launcher', title: 'CalvosCraft Launcher', items: launcher });
  image(head.image);
  // «link» no puede faltar: las versiones hasta la 1.4.3 lo exigen
  return { id, ...head, link: null, sections: sections.filter((s) => s.items.length) };
});

// La ventana no usa la versión, pero Ivy la pone en el encabezado de Discord y no anuncia una actualización sin ella; en el juego sale en F1
for (const [i, { id, version }] of read(process.argv[2]).actualizaciones.entries()) {
  const ours = cover.actualizaciones[id]?.version;
  if (!ours && (version || i === 0)) console.warn(`Falta «version» en «${id}», en novedades-portada.json`);
  else if (version && version !== ours) console.warn(`La versión de «${id}» es ${ours} en novedades-portada.json y ${version} en el juego`);
}
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
fs.writeFileSync(new URL('../public/novedades.json', import.meta.url), JSON.stringify([...updates, ...cover.anteriores], null, 2) + '\n');
console.log(`${updates.length + cover.anteriores.length} actualizaciones`);
