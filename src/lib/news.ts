import type { NewsItem } from './types';

const READ = 'novedades-leidas';
const PLAYED = 'novedades-jugadas';
const TWO_DAYS = 2 * 24 * 60 * 60_000;

export const newsKey = (item: NewsItem) => item.id ?? `${item.date} ${item.title}`;

let latest: string | null = null;

/** La última actualización que se ha mostrado: al entrar en el juego se sabe cuál era. */
export function noteLatest(items: NewsItem[]) {
  latest = items.length ? newsKey(items[0]) : null;
}

export const markRead = (item: NewsItem) => localStorage.setItem(READ, newsKey(item));

/** Se ha abierto el juego con esta actualización: solo cuenta la primera vez. */
export function markPlayed(now = Date.now()) {
  if (latest && played()?.key !== latest) localStorage.setItem(PLAYED, JSON.stringify({ key: latest, at: now }));
}

function played(): { key: string; at: number } | null {
  try {
    return JSON.parse(localStorage.getItem(PLAYED) ?? 'null');
  } catch {
    return null;
  }
}

/** Hasta que se leen. A quien ya ha entrado en el juego con ellas se le recuerda durante dos días más. */
export function isUnread(item: NewsItem, now = Date.now()): boolean {
  if (localStorage.getItem(READ) === newsKey(item)) return false;
  const entry = played();
  return entry?.key !== newsKey(item) || now - entry.at < TWO_DAYS;
}
