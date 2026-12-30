/** Se ha pedido en el sistema reducir las animaciones */
export const calm = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/** El ángulo de una vuelta entera, que empieza y termina despacio. `part` va de 0 a 1. */
export const fullTurn = (part: number) => Math.PI * (1 - Math.cos(Math.PI * Math.min(1, Math.max(0, part))));

const SPEED = 0.012; // Radianes por píxel
const MAX_TILT = 0.5;
const MIN_DRAG = 5; // Menos es un clic

interface Turn {
  /** Lo que se aparta de la posición inicial, en radianes */
  onTurn: (x: number, y: number) => void;
  /** Ya está otra vez en la posición inicial */
  onEnd?: () => void;
}

/** Gira al arrastrar con el ratón y vuelve con suavidad a la posición inicial al soltar. Devuelve cómo quitarlo. */
export function turnOnDrag(element: HTMLElement, { onTurn, onEnd }: Turn): () => void {
  let x = 0;
  let y = 0;
  let from: { id: number; x: number; y: number } | null = null;
  let turning = false;
  let dragged = false;
  let frame = 0;

  const finish = () => {
    x = y = 0;
    turning = false;
    onTurn(0, 0);
    onEnd?.();
  };

  const goBack = () => {
    if (calm()) return finish();
    y = Math.atan2(Math.sin(y), Math.cos(y)); // Tras varias vueltas, por el camino corto
    let last = performance.now();
    const step = (now: number) => {
      const left = Math.exp(-Math.max(0, now - last) / 140);
      last = now;
      x *= left;
      y *= left;
      if (Math.abs(x) + Math.abs(y) < 0.004) return finish();
      onTurn(x, y);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  };

  const down = (e: PointerEvent) => {
    if (e.button !== 0 || from) return;
    dragged = false;
    from = { id: e.pointerId, x: e.clientX, y: e.clientY };
    element.setPointerCapture(e.pointerId);
  };
  const move = (e: PointerEvent) => {
    if (!from || e.pointerId !== from.id) return;
    if (!dragged) {
      if (Math.hypot(e.clientX - from.x, e.clientY - from.y) < MIN_DRAG) return;
      dragged = true;
      cancelAnimationFrame(frame);
      turning = true;
    }
    y += (e.clientX - from.x) * SPEED;
    x = Math.min(MAX_TILT, Math.max(-MAX_TILT, x + (e.clientY - from.y) * SPEED));
    from.x = e.clientX;
    from.y = e.clientY;
    onTurn(x, y);
  };
  const up = (e: PointerEvent) => {
    if (!from || e.pointerId !== from.id) return;
    from = null;
    if (dragged) goBack();
  };
  // Girar no es pulsar
  const click = (e: MouseEvent) => {
    if (!dragged) return;
    dragged = false;
    e.preventDefault();
    e.stopPropagation();
  };

  element.addEventListener('pointerdown', down);
  element.addEventListener('pointermove', move);
  element.addEventListener('pointerup', up);
  element.addEventListener('pointercancel', up);
  element.addEventListener('click', click);
  return () => {
    cancelAnimationFrame(frame);
    element.removeEventListener('pointerdown', down);
    element.removeEventListener('pointermove', move);
    element.removeEventListener('pointerup', up);
    element.removeEventListener('pointercancel', up);
    element.removeEventListener('click', click);
    if (turning) onEnd?.();
  };
}
