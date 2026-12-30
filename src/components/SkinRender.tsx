import { useEffect, useRef, useState } from 'react';
import { SkinViewer } from 'skinview3d';
import { api } from '../lib/api';
import { calm, fullTurn, turnOnDrag } from '../lib/turn';
import type { SkinInfo } from '../lib/types';

/** De dónde sale la imagen de una skin: el archivo guardado, su dirección pública o el nombre del jugador. */
export async function skinTexture(skin: SkinInfo, username = 'MHF_Steve'): Promise<string> {
  if (skin.local_file) {
    const local = await api.getLocalSkinPreview(skin.local_file).catch(() => null);
    if (local) return local;
  }
  if (skin.url) return skin.url.replace(/^http:/, 'https:');
  return `https://mc-heads.net/skin/${encodeURIComponent(skin.mojang_nick || username)}`;
}

const ICON = '/img/app-icon-64.png';
const images = new Map<string, Promise<HTMLImageElement>>();
let viewer: SkinViewer | null = null;
let drawn: HTMLImageElement | null = null;

/** La textura se guarda ya cargada: así el personaje gira desde el primer arrastre. */
function loadImage(skin: SkinInfo): Promise<HTMLImageElement> {
  const key = skin.local_file ?? skin.url ?? skin.mojang_nick ?? '';
  let result = images.get(key);
  if (!result) {
    result = skinTexture(skin).then(async (src) => {
      const image = new Image();
      image.crossOrigin = 'anonymous';
      image.src = src;
      await image.decode();
      return image;
    });
    result.catch(() => images.delete(key)); // Sin conexión no se guarda el fallo
    images.set(key, result);
  }
  return result;
}

/** Un solo visor dibuja todas las miniaturas, de una en una: el navegador limita cuántos puede haber. */
function draw(image: HTMLImageElement, variant: SkinInfo['variant'], x = 0, y = 0): string {
  if (!viewer) {
    viewer = new SkinViewer({ canvas: document.createElement('canvas'), width: 220, height: 300, pixelRatio: 1, renderPaused: true });
    viewer.fov = 30;
    viewer.zoom = 0.92;
    viewer.playerObject.rotation.y = 0.45;
    viewer.playerObject.skin.leftArm.rotation.x = -0.25;
    viewer.playerObject.skin.rightArm.rotation.x = 0.25;
    viewer.playerObject.skin.leftLeg.rotation.x = 0.25;
    viewer.playerObject.skin.rightLeg.rotation.x = -0.25;
  }
  const model = variant === 'slim' ? 'slim' : 'default';
  if (drawn !== image) viewer.loadSkin(image, { model });
  drawn = image;
  viewer.playerObject.skin.modelType = model;
  viewer.playerWrapper.rotation.set(x, y, 0);
  viewer.render();
  return viewer.canvas.toDataURL();
}

const TURN_MS = 1500;

/** Miniatura del personaje completo con esa skin. Da una vuelta al señalarla y gira al arrastrarla. */
export function SkinRender({ skin }: { skin: SkinInfo }) {
  const [src, setSrc] = useState<string | null>(null);
  const [turned, setTurned] = useState<string | null>(null);
  const boxRef = useRef<HTMLSpanElement>(null);
  const { local_file, url, mojang_nick, variant } = skin;

  useEffect(() => {
    let image: HTMLImageElement | null = null;
    let current = true;
    loadImage(skin)
      .then((loaded) => {
        if (!current) return;
        image = loaded;
        setSrc(draw(loaded, variant));
      })
      .catch(() => current && setSrc(ICON));
    const box = boxRef.current!;
    let frame = 0;
    const show = () => {
      if (calm() || frame) return;
      const start = performance.now();
      frame = requestAnimationFrame(function step(now) {
        const part = (now - start) / TURN_MS;
        frame = part < 1 ? requestAnimationFrame(step) : 0;
        setTurned(image && frame ? draw(image, variant, 0, fullTurn(part)) : null);
      });
    };
    const stop = () => {
      cancelAnimationFrame(frame);
      frame = 0;
    };
    const removeTurn = turnOnDrag(box, {
      onTurn: (x, y) => {
        stop();
        if (image) setTurned(draw(image, variant, x, y));
      },
      onEnd: () => setTurned(null),
    });
    box.addEventListener('pointerenter', show);
    return () => {
      current = false;
      stop();
      box.removeEventListener('pointerenter', show);
      removeTurn();
    };
  }, [local_file, url, mojang_nick, variant]);

  return (
    <span ref={boxRef} className="w-full h-full flex items-center justify-center touch-pan-y">
      {src && <img src={turned ?? src} alt="" draggable={false} className="max-h-full max-w-full object-contain animate-aparece" />}
    </span>
  );
}
