import { useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { ExternalLink, Newspaper } from 'lucide-react';
import { api } from '../lib/api';
import type { NewsItem } from '../lib/types';
import { CopyAddress } from './ui';

const SEEN = 'novedad-vista';
const key = (item: NewsItem) => `${item.date} ${item.title}`;
const day = (date: string) => new Date(`${date}T12:00`).toLocaleDateString('es-ES', { day: 'numeric', month: 'long' });

function NewsList({ items, onClose }: { items: NewsItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [failedAddress, setFailedAddress] = useState<string | null>(null);
  useEffect(() => ref.current?.showModal(), []);

  return (
    <>
      <dialog
        ref={ref}
        aria-labelledby="novedades"
        onCancel={onClose}
        className="panel m-auto w-[min(34rem,90vw)] max-h-[80vh] p-0 bg-[#0d1d40]! text-texto backdrop:bg-noche/75 animate-aparece open:flex flex-col"
      >
        <h2 id="novedades" className="font-display text-xl font-extrabold px-6 pt-5 pb-3">
          Novedades
        </h2>
        <ul className="flex-1 min-h-0 overflow-y-auto px-6 divide-y divide-[#1f3a69] border-y border-linea">
          {items.map((item) => (
            <li key={key(item)} className="py-4">
              <p className="text-[13px] text-suave">{day(item.date)}</p>
              <p className="font-bold mt-0.5">{item.title}</p>
              <p className="text-sm text-claro mt-1 leading-relaxed">{item.text}</p>
              {item.link?.startsWith('https://') && (
                <button onClick={() => openUrl(item.link!).catch(() => setFailedAddress(item.link))} className="boton menor mt-3">
                  <ExternalLink className="w-4 h-4" /> Abrir en el navegador
                </button>
              )}
            </li>
          ))}
        </ul>
        <div className="flex justify-end px-6 py-4">
          <button autoFocus onClick={onClose} className="boton">
            Cerrar
          </button>
        </div>
      </dialog>
      {failedAddress && (
        <CopyAddress
          title="No se ha podido abrir la página"
          text="Copia la dirección y pégala en tu navegador."
          address={failedAddress}
          onClose={() => setFailedAddress(null)}
        />
      )}
    </>
  );
}

/** Lo último del servidor y del launcher, en la portada. */
export function NewsCard() {
  const [items, setItems] = useState<NewsItem[]>([]);
  const [opened, setOpened] = useState(false);
  const [seen, setSeen] = useState(() => localStorage.getItem(SEEN));

  useEffect(() => {
    api
      .getNews()
      .then(setItems)
      .catch(() => {});
  }, []);

  if (!items.length) return null;
  const [latest] = items;

  return (
    <>
      <button
        onClick={() => {
          localStorage.setItem(SEEN, key(latest));
          setSeen(key(latest));
          setOpened(true);
        }}
        className="capa block w-full text-left px-4 py-3 rounded-xl bg-noche/85 border border-linea hover:border-white transition"
      >
        <span className="flex items-center gap-2 text-[13px] font-bold text-suave">
          <Newspaper className="w-4 h-4 text-oro" /> Novedades
          {seen !== key(latest) && <span className="ml-auto px-2 rounded-full bg-oro text-[#241702]">Nuevo</span>}
        </span>
        <span className="block font-bold mt-1.5 truncate">{latest.title}</span>
        <span className="text-[13px] text-claro mt-0.5 line-clamp-2">{latest.text}</span>
      </button>
      {opened && <NewsList items={items} onClose={() => setOpened(false)} />}
    </>
  );
}
