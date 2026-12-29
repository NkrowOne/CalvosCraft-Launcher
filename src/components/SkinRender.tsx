import { useEffect, useRef, useState } from 'react';
import { SkinViewer } from 'skinview3d';
import { api } from '../lib/api';
import { turnOnDrag } from '../lib/turn';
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
const renders = new Map<string, Promise<string>>();
let viewer: SkinViewer | null = null;
let queue: Promise<unknown> = Promise.resolve();

/** Un solo visor dibuja todas las miniaturas, una detrás de otra: el navegador limita cuántos puede haber. */
async function prepare(skin: SkinInfo): Promise<SkinViewer> {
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
  await viewer.loadSkin(await skinTexture(skin), { model: skin.variant === 'slim' ? 'slim' : 'default' });
  return viewer;
}

function picture(from: SkinViewer): string {
  from.render();
  return from.canvas.toDataURL();
}

const draw = async (skin: SkinInfo) => picture(await prepare(skin));

/** Reserva el visor mientras se gira una miniatura. */
function borrow(skin: SkinInfo, show: (image: string) => void) {
  let mine: SkinViewer | null = null;
  let angle = [0, 0];
  let release = () => {};
  const done = new Promise<void>((resolve) => (release = resolve));
  let ended = false;
  const paint = () => {
    if (!mine || ended) return;
    mine.playerWrapper.rotation.set(angle[0], angle[1], 0);
    show(picture(mine));
  };
  queue = queue
    .then(async () => {
      if (ended) return;
      mine = await prepare(skin);
      paint();
      await done;
      mine.playerWrapper.rotation.set(0, 0, 0);
    })
    .catch(() => {});
  return {
    turn: (x: number, y: number) => {
      angle = [x, y];
      paint();
    },
    end: () => {
      ended = true;
      release();
    },
  };
}

function render(skin: SkinInfo): Promise<string> {
  const key = [skin.local_file ?? skin.url ?? skin.mojang_nick, skin.variant].join('|');
  let result = renders.get(key);
  if (!result) {
    result = queue.then(() => draw(skin));
    queue = result.catch(() => renders.delete(key)); // Sin conexión no se guarda el fallo
    renders.set(key, result);
  }
  return result;
}

/** Miniatura del personaje completo con esa skin. Gira al arrastrarla. */
export function SkinRender({ skin }: { skin: SkinInfo }) {
  const [src, setSrc] = useState<string | null>(null);
  const [turned, setTurned] = useState<string | null>(null);
  const boxRef = useRef<HTMLSpanElement>(null);
  const { local_file, url, mojang_nick, variant } = skin;

  useEffect(() => {
    let current = true;
    render(skin)
      .catch(() => ICON)
      .then((image) => current && setSrc(image));
    return () => {
      current = false;
    };
  }, [local_file, url, mojang_nick, variant]);

  useEffect(() => {
    if (!boxRef.current) return;
    let loan: ReturnType<typeof borrow> | null = null;
    return turnOnDrag(boxRef.current, {
      onStart: () => (loan = borrow(skin, setTurned)),
      onTurn: (x, y) => loan?.turn(x, y),
      onEnd: () => {
        loan?.end();
        loan = null;
        setTurned(null);
      },
    });
  }, [local_file, url, mojang_nick, variant]);

  return (
    <span ref={boxRef} className="w-full h-full flex items-center justify-center touch-pan-y">
      {src && <img src={turned ?? src} alt="" draggable={false} className="max-h-full max-w-full object-contain animate-aparece" />}
    </span>
  );
}
