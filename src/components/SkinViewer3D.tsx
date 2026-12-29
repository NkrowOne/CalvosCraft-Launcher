import { useEffect, useRef } from 'react';
import { SkinViewer, IdleAnimation } from 'skinview3d';
import { turnOnDrag } from '../lib/turn';

interface Props {
  skinUrl: string | null;
  model: 'classic' | 'slim';
}

/** El personaje en 3D: ocupa el hueco disponible, gira al arrastrarlo y vuelve a su posición al soltarlo. */
export function SkinViewer3D({ skinUrl, model }: Props) {
  const boxRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewerRef = useRef<SkinViewer | null>(null);

  useEffect(() => {
    const box = boxRef.current;
    if (!canvasRef.current || !box) return;
    const viewer = new SkinViewer({ canvas: canvasRef.current, width: box.clientWidth, height: box.clientHeight });
    viewer.fov = 40;
    viewer.zoom = 0.88;
    viewer.controls.enabled = false; // Mueve la cámara y la deja donde se suelta
    const removeTurn = turnOnDrag(canvasRef.current, { onTurn: (x, y) => viewer.playerWrapper.rotation.set(x, y, 0) });
    viewer.animation = new IdleAnimation();
    viewerRef.current = viewer;
    const resize = new ResizeObserver(() => viewer.setSize(box.clientWidth, box.clientHeight));
    resize.observe(box);

    return () => {
      resize.disconnect();
      removeTurn();
      viewer.dispose();
      viewerRef.current = null;
    };
  }, []);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) return;
    const fallback = 'https://mc-heads.net/skin/MHF_Steve';
    viewer
      .loadSkin(skinUrl || fallback, {
        model: model === 'slim' ? 'slim' : 'default',
      })
      .catch(() => {
        viewer.loadSkin(fallback, { model: 'default' }).catch(() => {});
      });
  }, [skinUrl, model]);

  return (
    <div ref={boxRef} className="w-60 h-full max-h-96 overflow-hidden">
      <canvas ref={canvasRef} aria-label="Tu personaje" title="Arrastra para girar el personaje" className="touch-none cursor-grab active:cursor-grabbing" />
    </div>
  );
}
