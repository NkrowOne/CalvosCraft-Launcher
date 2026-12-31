import { useEffect, useState } from 'react';
import { Newspaper } from 'lucide-react';
import { api } from '../lib/api';
import { isUnread, markRead, newsKey, noteLatest } from '../lib/news';
import type { NewsItem } from '../lib/types';
import { NewsImage, NewsWindow } from './NewsWindow';

/** Lo último del servidor y del launcher, en la portada. */
export function NewsCard() {
  const [items, setItems] = useState<NewsItem[]>([]);
  const [opened, setOpened] = useState(false);
  const [unread, setUnread] = useState(false);
  const [wasUnread, setWasUnread] = useState(false);

  useEffect(() => {
    const refresh = () =>
      api
        .getNews()
        .then((news) => {
          noteLatest(news);
          setItems((before) => (JSON.stringify(before) === JSON.stringify(news) ? before : news));
          setUnread(news.length > 0 && isUnread(news[0]));
        })
        .catch(() => {});
    refresh();
    // Si sale una actualización con el launcher abierto, también se anuncia
    const timer = window.setInterval(refresh, 10 * 60_000);
    return () => window.clearInterval(timer);
  }, []);

  if (!items.length) return null;
  const [latest] = items;

  return (
    <>
      <button
        onClick={() => {
          markRead(latest);
          setWasUnread(unread);
          setUnread(false);
          setOpened(true);
        }}
        className={`capa relative block w-full text-left rounded-xl bg-noche/85 border transition hover:border-white ${unread ? 'border-oro' : 'border-linea'}`}
      >
        {latest.image && (
          <span className="block overflow-hidden rounded-t-[11px]">
            <NewsImage name={latest.image} className="block w-full h-19 object-cover" />
          </span>
        )}
        <span className="block px-4 py-3">
          <span className="flex items-center gap-2 text-[13px] font-bold text-suave">
            <Newspaper aria-hidden className="w-4 h-4 text-oro" /> Novedades
          </span>
          <span className="block font-bold mt-1 truncate">{latest.title}</span>
          <span className="text-[13px] text-claro mt-0.5 line-clamp-2">{latest.text}</span>
        </span>
        {unread && (
          <span role="img" aria-label="Sin leer" className="sin-leer">
            !
          </span>
        )}
      </button>
      {opened && <NewsWindow key={newsKey(latest)} items={items} unread={wasUnread} onClose={() => setOpened(false)} />}
    </>
  );
}
