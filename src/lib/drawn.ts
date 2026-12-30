const LIMIT_MS = 2500;

const pause = (ms: number) => new Promise((done) => window.setTimeout(done, ms));

/** Se cumple cuando la portada está dibujada, con sus datos, letras e imágenes, o al llegar al límite. */
export async function drawn(data: Promise<unknown>[]): Promise<void> {
  const all = async () => {
    await Promise.all(data);
    await pause(0); // React ya ha puesto lo que dicen esos datos
    const images = [...document.querySelectorAll('img')].filter((img) => img.loading !== 'lazy');
    await Promise.allSettled([document.fonts.ready, ...images.map((img) => img.decode())]);
  };
  // Con la ventana oculta no hay fotogramas: aquí no sirve requestAnimationFrame
  await Promise.race([all(), pause(LIMIT_MS)]);
}
