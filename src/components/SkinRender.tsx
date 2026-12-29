import { useEffect, useState } from 'react';
import { SkinViewer } from 'skinview3d';
import { api } from '../lib/api';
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
async function draw(skin: SkinInfo): Promise<string> {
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
  viewer.render();
  return viewer.canvas.toDataURL();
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

/** Miniatura del personaje completo con esa skin. */
export function SkinRender({ skin }: { skin: SkinInfo }) {
  const [src, setSrc] = useState<string | null>(null);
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

  return src && <img src={src} alt="" className="max-h-full max-w-full object-contain animate-aparece" />;
}
