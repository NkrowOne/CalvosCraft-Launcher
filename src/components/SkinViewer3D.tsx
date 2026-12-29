import { useEffect, useRef } from 'react';
import { SkinViewer, WalkingAnimation, IdleAnimation } from 'skinview3d';

interface Props {
  skinUrl: string | null;
  model: 'classic' | 'slim';
  animation: 'idle' | 'walk';
  width?: number;
  height?: number;
}

export function SkinViewer3D({
  skinUrl,
  model,
  animation,
  width = 280,
  height = 380,
}: Props) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewerRef = useRef<SkinViewer | null>(null);

  useEffect(() => {
    if (!canvasRef.current) return;
    const viewer = new SkinViewer({
      canvas: canvasRef.current,
      width,
      height,
    });
    viewer.fov = 45;
    viewer.zoom = 0.85;
    viewer.autoRotate = true;
    viewer.autoRotateSpeed = 0.45;
    viewer.controls.enableZoom = true;
    viewerRef.current = viewer;

    return () => {
      viewer.dispose();
      viewerRef.current = null;
    };
  }, [width, height]);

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

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) return;
    viewer.animation = animation === 'walk' ? new WalkingAnimation() : new IdleAnimation();
  }, [animation]);

  return (
    <canvas
      ref={canvasRef}
      className="cursor-grab active:cursor-grabbing mx-auto rounded-xl"
    />
  );
}
