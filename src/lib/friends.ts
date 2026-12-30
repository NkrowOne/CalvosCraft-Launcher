import type { ServerStatus } from './types';

/** «unknown»: hay jugadores conectados cuyo nombre no se conoce, y puede ser uno de ellos */
export type Presence = 'online' | 'offline' | 'unknown';

export const sameName = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** El servidor solo dice doce nombres cada vez: con más gente, quien ha salido hace poco en la lista sigue contando. */
const NAMES = 12;
const REMEMBER_MS = 3 * 60_000;

/** Los nombres que se saben conectados. `seen` recuerda cuándo se vio cada uno por última vez. */
export function connected(server: ServerStatus, seen: Map<string, number>, now: number): string[] {
  for (const name of server.sample_players) seen.set(name, now);
  if (!server.online || server.players_online <= NAMES) {
    for (const name of [...seen.keys()]) if (!server.sample_players.includes(name)) seen.delete(name);
  }
  for (const [name, when] of [...seen]) if (now - when > REMEMBER_MS) seen.delete(name);
  return [...seen.keys()].sort((a, b) => a.localeCompare(b, 'es'));
}

export function presence(friend: string, players: string[], server: ServerStatus | null): Presence {
  if (!server) return 'unknown';
  if (players.some((p) => sameName(p, friend))) return 'online';
  return server.online && server.players_online > players.length ? 'unknown' : 'offline';
}

/** «Hoy a las 18:05», «Ayer a las 23:40» o «El 12 de diciembre» */
export function ago(seen: number, now = new Date()): string {
  const when = new Date(seen * 1000);
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((midnight(now) - midnight(when)) / 86_400_000);
  const time = when.toLocaleTimeString('es-ES', { hour: 'numeric', minute: '2-digit' });
  const at = `a ${when.getHours() === 1 ? 'la' : 'las'} ${time}`;
  if (days <= 0) return `Hoy ${at}`;
  if (days === 1) return `Ayer ${at}`;
  return `El ${when.toLocaleDateString('es-ES', { day: 'numeric', month: 'long' })}`;
}
