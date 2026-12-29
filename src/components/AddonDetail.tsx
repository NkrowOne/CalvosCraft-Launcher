import { useEffect, useMemo, useRef, useState, type MouseEvent, type ReactNode } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import DOMPurify from 'dompurify';
import { ArrowLeft, ChevronLeft, ChevronRight, ExternalLink, Loader2, X, type LucideIcon } from 'lucide-react';
import { marked } from 'marked';
import { downloads } from '../pages/AddonsPage';
import type { AddonPage } from '../lib/types';
import { CopyAddress } from './ui';

const IMAGES = 'https://cdn.modrinth.com/';
const TAGS = 'a b blockquote br center code del details em h1 h2 h3 h4 h5 h6 hr i img li ol p pre s strong sub summary sup table tbody td th thead tr u ul'.split(' ');

/**
 * El texto lo escribe cualquiera: solo pasan etiquetas de texto, enlaces seguros e imágenes de Modrinth.
 * Las de otras páginas suelen ser publicidad y les darían la dirección de red del jugador.
 */
function clean(body: string): string {
  const html = marked.parse(body, { async: false, gfm: true });
  const root = DOMPurify.sanitize(html, { ALLOWED_TAGS: TAGS, ALLOWED_ATTR: ['href', 'src', 'alt'], ALLOW_DATA_ATTR: false, RETURN_DOM: true });
  if (!root) return '';
  root.querySelectorAll('img').forEach((img) => {
    if (!img.src.startsWith(IMAGES)) img.remove();
    else img.loading = 'lazy';
  });
  root.querySelectorAll('a').forEach((a) => {
    if (!/^https:\/\//.test(a.getAttribute('href') ?? '')) a.removeAttribute('href');
  });
  // Al quitar imágenes y vídeos quedan huecos: se eliminan de dentro afuera
  [...root.querySelectorAll('a, b, strong, em, i, li, ul, ol, p, center, h1, h2, h3, h4, h5, h6, blockquote')].reverse().forEach((el) => {
    if (!el.textContent?.trim() && !el.querySelector('img')) el.remove();
  });
  root.querySelectorAll('br + br, hr + hr').forEach((el) => el.remove());
  while (root.firstElementChild?.matches('br, hr') && !root.firstChild?.textContent?.trim()) root.firstElementChild.remove();
  return root.innerHTML;
}

function Gallery({ images, start, onClose }: { images: AddonPage['images']; start: number; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [index, setIndex] = useState(start);
  const image = images[index];
  const move = (step: number) => setIndex((i) => (i + step + images.length) % images.length);
  useEffect(() => ref.current?.showModal(), []);

  return (
    <dialog
      ref={ref}
      aria-label="Imagen ampliada"
      onCancel={onClose}
      onClick={onClose}
      onKeyDown={(e) => {
        if (e.key === 'ArrowLeft') move(-1);
        if (e.key === 'ArrowRight') move(1);
      }}
      className="m-auto bg-transparent text-texto max-w-none max-h-none backdrop:bg-noche/90"
    >
      <div onClick={(e) => e.stopPropagation()} className="flex items-center gap-4">
        {images.length > 1 && (
          <button onClick={() => move(-1)} aria-label="Imagen anterior" className="boton !px-2.5">
            <ChevronLeft className="w-6 h-6" />
          </button>
        )}
        <figure className="flex flex-col items-center gap-2.5">
          {/* La pequeña se ve al instante mientras llega la grande */}
          <img
            key={image.large}
            src={image.large}
            alt={image.title ?? ''}
            style={{ backgroundImage: `url("${image.small}")` }}
            className="w-[70vw] h-[72vh] object-contain bg-contain bg-center bg-no-repeat"
          />
          <figcaption className="text-sm font-bold">
            {image.title && `${image.title} · `}
            {index + 1} de {images.length}
          </figcaption>
        </figure>
        {images.length > 1 && (
          <button onClick={() => move(1)} aria-label="Imagen siguiente" className="boton !px-2.5">
            <ChevronRight className="w-6 h-6" />
          </button>
        )}
      </div>
      <button onClick={onClose} aria-label="Cerrar imagen" className="boton !px-2.5 fixed top-4 right-4">
        <X className="w-5 h-5" />
      </button>
    </dialog>
  );
}

interface Props {
  title: string;
  /** Vacía mientras llega */
  page: AddonPage | null;
  icon: LucideIcon;
  messages: ReactNode;
  onBack: () => void;
  /** El botón de instalar */
  children: ReactNode;
}

/** La página de un extra dentro del launcher: imágenes, descripción del autor y enlace a la original. */
export function AddonDetail({ title, page, icon: Icon, messages, onBack, children }: Props) {
  const [zoomed, setZoomed] = useState<number | null>(null);
  const [failedAddress, setFailedAddress] = useState<string | null>(null);
  const body = useMemo(() => (page ? clean(page.body) : ''), [page]);
  const go = (url: string) => openUrl(url).catch(() => setFailedAddress(url));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !document.querySelector('dialog[open]')) onBack();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onBack]);

  // Los enlaces se abren en el navegador, nunca dentro del launcher
  const handleClick = (e: MouseEvent) => {
    const link = (e.target as Element).closest('a');
    if (!link) return;
    e.preventDefault();
    const url = link.getAttribute('href');
    if (url) go(url);
  };

  return (
    <div className="escenario absolute inset-0 flex flex-col p-7 gap-5 animate-aparece">
      <header className="flex items-center gap-4 shrink-0">
        <button autoFocus onClick={onBack} aria-label="Volver a Extras" title="Volver a Extras" className="boton !px-2.5">
          <ArrowLeft className="w-5 h-5" />
        </button>
        {page?.icon_url ? (
          <img src={page.icon_url} alt="" className="w-14 h-14 rounded-xl object-cover shrink-0" />
        ) : (
          <span className="w-14 h-14 rounded-xl bg-panel-2 flex items-center justify-center shrink-0">
            <Icon className="w-6 h-6 text-oro" />
          </span>
        )}
        <div className="min-w-0 flex-1">
          <h1 className="font-display text-2xl font-extrabold leading-tight tracking-tight truncate" title={title}>
            {title}
          </h1>
          {page && (
            <p className="text-[13px] text-claro mt-0.5 truncate">
              {downloads(page.downloads)} de descargas
              {page.updated && ` · Actualizado el ${new Date(page.updated).toLocaleDateString('es-ES', { day: 'numeric', month: 'long', year: 'numeric' })}`}
            </p>
          )}
        </div>
        {children}
      </header>

      {messages}

      {page ? (
        <div className="panel flex-1 min-h-0 overflow-y-auto p-6">
          {page.images.length > 0 && (
            <ul aria-label="Imágenes" className="flex gap-3 overflow-x-auto pb-3 mb-4">
              {page.images.map((image, i) => (
                <li key={image.large} className="shrink-0">
                  <button
                    onClick={() => setZoomed(i)}
                    aria-label={`Ampliar imagen ${i + 1}${image.title ? `: ${image.title}` : ''}`}
                    className="block rounded-xl overflow-hidden border-2 border-linea hover:border-white transition"
                  >
                    <img src={image.small} alt="" loading="lazy" className="h-40 min-w-40 object-cover" />
                  </button>
                </li>
              ))}
            </ul>
          )}
          <div className="flex items-start justify-between gap-6 mb-5">
            <p className="font-bold">{page.description}</p>
            <button onClick={() => go(page.url)} className="boton menor shrink-0">
              <ExternalLink className="w-4 h-4" /> Ver en Modrinth
            </button>
          </div>
          {body && <div onClick={handleClick} className="descripcion select-text border-t border-linea pt-5" dangerouslySetInnerHTML={{ __html: body }} />}
        </div>
      ) : (
        <div role="status" className="panel flex-1 flex items-center justify-center gap-2.5 text-sm font-bold">
          <Loader2 className="w-5 h-5 animate-spin text-oro" /> Cargando la página…
        </div>
      )}

      {zoomed !== null && page && <Gallery images={page.images} start={zoomed} onClose={() => setZoomed(null)} />}
      {failedAddress && (
        <CopyAddress
          title="No se ha podido abrir la página"
          text="Copia la dirección y pégala en tu navegador."
          address={failedAddress}
          onClose={() => setFailedAddress(null)}
        />
      )}
    </div>
  );
}
