const pause = (ms: number) => new Promise((done) => window.setTimeout(done, ms));

/** El fondo de la portada, que está en la hoja de estilos y no en una etiqueta. */
function background(): Promise<void> {
  const page = document.querySelector('.portada');
  const address = page && getComputedStyle(page).getPropertyValue('--ciudad').match(/url\("?([^")]+)/)?.[1];
  if (!address) return Promise.resolve();
  const image = new Image();
  image.src = address;
  return image.decode();
}

/** Se cumple cuando la portada tiene sus datos, letras e imágenes, o a los 2,5 segundos. */
export async function loaded(data: Promise<unknown>[]): Promise<void> {
  const all = async () => {
    await Promise.all(data);
    await pause(0); // React ya ha puesto lo que dicen esos datos
    const images = [...document.querySelectorAll('img')].filter((img) => img.loading !== 'lazy');
    await Promise.allSettled([document.fonts.ready, background(), ...images.map((img) => img.decode())]);
  };
  await Promise.race([all(), pause(2500)]);
}

/** Se cumple cuando ya se ha dibujado un fotograma. Si la ventana está tapada puede no haberlos: no se espera más. */
export async function drawn(): Promise<void> {
  const frame = () => new Promise((done) => requestAnimationFrame(done));
  await Promise.race([frame().then(frame).then(() => pause(60)), pause(700)]);
}
