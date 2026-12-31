import { useLayoutEffect, useRef } from 'react';

const CHOSEN = '[aria-current="page"], [aria-selected="true"], [aria-pressed="true"]';

/**
 * El marco de la opción elegida. Va dentro del grupo de opciones, que debe llevar `relative`, y se desliza de una a otra:
 * así se ve de dónde se viene y adónde se ha ido. Se coloca solo, según la opción que el grupo da por elegida.
 */
export function Marker({ className }: { className: string }) {
  const ref = useRef<HTMLElement>(null);
  const placed = useRef(false);

  useLayoutEffect(() => {
    const marker = ref.current!;
    const group = marker.parentElement!;
    const chosen = group.querySelector<HTMLElement>(CHOSEN);
    const place = (slide: boolean) => {
      marker.hidden = !chosen;
      if (!chosen) return;
      marker.style.transitionProperty = slide ? '' : 'none'; // Al abrirse o cambiar de tamaño la ventana, ya está en su sitio
      marker.style.transform = `translate(${chosen.offsetLeft}px, ${chosen.offsetTop}px)`;
      marker.style.width = `${chosen.offsetWidth}px`;
      marker.style.height = `${chosen.offsetHeight}px`;
    };
    place(placed.current);
    placed.current = Boolean(chosen);
    if (!chosen) return;
    let first = true; // El observador avisa nada más empezar, y cortaría el deslizamiento
    const resize = new ResizeObserver(() => {
      if (!first) place(false);
      first = false;
    });
    resize.observe(group);
    resize.observe(chosen);
    // Una imagen que tarda en llegar mueve las opciones sin cambiarles el tamaño, y de eso el observador no avisa
    const moved = () => place(false);
    group.addEventListener('load', moved, true);
    return () => {
      resize.disconnect();
      group.removeEventListener('load', moved, true);
    };
  });

  return <i ref={ref} aria-hidden className={`marcador ${className}`} />;
}
