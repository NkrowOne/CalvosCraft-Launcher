import { useEffect, useRef } from 'react';
import { SkinViewer, IdleAnimation } from 'skinview3d';
import { calm, fullTurn, turnOnDrag } from '../lib/turn';

interface Props {
  skinUrl: string | null;
  model: 'classic' | 'slim';
}

/** Mira al frente, da una vuelta para que se vea la skin entera, y así todo el rato. */
const FACING_MS = 5000;
const TURN_MS = 3200;

/** El personaje en 3D: ocupa el hueco disponible, da una vuelta cada poco, gira al arrastrarlo y vuelve a su posición al soltarlo. */
export function SkinViewer3D({ skinUrl, model }: Props) {
  const boxRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewerRef = useRef<SkinViewer | null>(null);
  const clock = useRef(0); // En qué punto está de la espera y la vuelta

  useEffect(() => {
    const box = boxRef.current;
    if (!canvasRef.current || !box) return;
    const viewer = new SkinViewer({ canvas: canvasRef.current, width: box.clientWidth, height: box.clientHeight });
    viewer.fov = 40;
    viewer.zoom = 0.88;
    viewer.controls.enabled = false; // Mueve la cámara y la deja donde se suelta
    // Mientras se arrastra y hasta que vuelve a su sitio, no gira solo
    let dragged = { x: 0, y: 0 };
    const removeTurn = turnOnDrag(canvasRef.current, { onTurn: (x, y) => (dragged = { x, y }) });
    let last = performance.now();
    let frame = requestAnimationFrame(function step(now) {
      if (!dragged.x && !dragged.y && !calm()) clock.current = (clock.current + Math.min(100, now - last)) % (FACING_MS + TURN_MS);
      last = now;
      viewer.playerWrapper.rotation.set(dragged.x, dragged.y + fullTurn((clock.current - FACING_MS) / TURN_MS), 0);
      frame = requestAnimationFrame(step);
    });
    viewer.animation = new IdleAnimation();
    viewerRef.current = viewer;
    const resize = new ResizeObserver(() => {
      viewer.setSize(box.clientWidth, box.clientHeight);
      viewer.render(); // Al cambiar de tamaño se borra, y se vería un parpadeo
    });
    resize.observe(box);

    return () => {
      cancelAnimationFrame(frame);
      resize.disconnect();
      removeTurn();
      viewer.dispose();
      viewerRef.current = null;
    };
  }, []);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer || !skinUrl) return; // Aún no se sabe cuál es: la de reserva podría llegar después y quedarse
    let current = true;
    // La anterior sigue a la vista hasta que la nueva está lista
    const load = async (url: string, model: 'slim' | 'default') => {
      const image = new Image();
      image.crossOrigin = 'anonymous';
      image.src = url;
      await image.decode();
      if (!current) return;
      viewer.loadSkin(image, { model });
      clock.current = FACING_MS; // Se enseña enseguida por todos los lados
    };
    load(skinUrl, model === 'slim' ? 'slim' : 'default').catch(() => {
      if (current) load('https://mc-heads.net/skin/MHF_Steve', 'default').catch(() => {});
    });
    return () => {
      current = false;
    };
  }, [skinUrl, model]);

  return (
    <div ref={boxRef} className="w-60 h-full max-h-96 overflow-hidden">
      <canvas ref={canvasRef} aria-label="Tu personaje" title="Arrastra para girar el personaje" className="touch-none cursor-grab active:cursor-grabbing" />
    </div>
  );
}
