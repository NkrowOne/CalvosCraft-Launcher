import { useEffect, useRef, useState } from 'react';
import { Plus, UserMinus, UserPlus, X } from 'lucide-react';
import { ago, presence, sameName, type Presence } from '../lib/friends';
import type { RecentPlayer, ServerStatus } from '../lib/types';
import { Head } from './ui';
import { api } from '../lib/api';

interface Props {
  friends: string[];
  /** Los nombres de quienes se sabe que están conectados */
  players: string[];
  server: ServerStatus | null;
  /** El jugador de la cuenta activa, que no aparece en su propia lista */
  me: string | null;
  onAdd: (name: string) => Promise<void>;
  onRemove: (name: string) => Promise<void>;
  onClose: () => void;
}

export const LABEL: Record<Presence, string> = { online: 'En el servidor', offline: 'Desconectado', unknown: 'No se sabe si está conectado' };
const ORDER: Record<Presence, number> = { online: 0, unknown: 1, offline: 2 };

export function Row({ name, status, text = LABEL[status], children }: { name: string; status: Presence; text?: string; children: React.ReactNode }) {
  return (
    <li className="flex items-center gap-3 py-2">
      <span className={`relative shrink-0 ${status === 'online' ? '' : 'opacity-55 saturate-50'}`}>
        <Head nick={name} className="w-10 h-10" />
        {status === 'online' && <span aria-hidden className="absolute -right-1 -bottom-1 w-3.5 h-3.5 rounded-full bg-verde border-[3px] border-[#0d1d40]" />}
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-sm font-bold truncate select-text">{name}</span>
        <span className={`block text-[13px] ${status === 'online' ? 'text-verde' : 'text-suave'}`}>{text}</span>
      </span>
      {children}
    </li>
  );
}

/** Un lateral de la portada. */
export function SidePanel({ onClose, children }: { onClose: () => void; children: React.ReactNode }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => ref.current?.showModal(), []);
  return (
    <dialog
      ref={ref}
      aria-labelledby="amigos"
      onCancel={onClose}
      onClick={(e) => e.target === ref.current && onClose()} // Fuera del panel
      className="lateral fixed inset-y-0 left-auto right-0 m-0 h-full max-h-none w-[23rem] max-w-none p-0 bg-[#0d1d40] text-texto border-l border-linea backdrop:bg-noche/65"
    >
      <div className="h-full flex flex-col">
        <header className="flex items-center justify-between px-5 pt-5 pb-4">
          <h2 id="amigos" className="font-display text-2xl font-extrabold">
            Amigos
          </h2>
          <button onClick={onClose} aria-label="Cerrar" className="icono">
            <X className="w-5 h-5" />
          </button>
        </header>
        {children}
      </div>
    </dialog>
  );
}

/** La lista guardada en este ordenador, para los servidores que aún no tienen la suya (SocialPanel). */
export function FriendsPanel({ friends, players, server, me, onAdd, onRemove, onClose }: Props) {
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [removed, setRemoved] = useState<string | null>(null);
  const [recent, setRecent] = useState<RecentPlayer[]>([]);
  useEffect(() => {
    api.getRecentPlayers().then(setRecent).catch(() => {});
  }, []);

  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    setRemoved(null);
    try {
      await task();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const list = friends
    .map((friend) => ({ name: friend, status: presence(friend, players, server) }))
    .sort((a, b) => ORDER[a.status] - ORDER[b.status] || a.name.localeCompare(b.name, 'es'));
  const isNew = (p: string) => !friends.some((f) => sameName(f, p)) && !(me && sameName(me, p));
  const others = players.filter(isNew);
  const met = recent.filter((r) => isNew(r.name) && !players.some((p) => sameName(p, r.name)));
  const addButton = (p: string) => (
    <button onClick={() => run(() => onAdd(p))} disabled={busy} title="Añadir a tu lista" aria-label={`Añadir a ${p} a tu lista`} className="icono">
      <UserPlus className="w-4.5 h-4.5" />
    </button>
  );

  return (
    <SidePanel onClose={onClose}>
      <form
        className="px-5 pb-4 border-b border-linea"
        onSubmit={(e) => {
          e.preventDefault();
          run(async () => {
            await onAdd(name.trim());
            setName('');
          });
        }}
      >
        <label htmlFor="amigo" className="block text-[13px] font-bold mb-1.5">
          Nombre en el juego
        </label>
        <div className="flex gap-2">
          <input
            id="amigo"
            autoFocus
            value={name}
            onChange={(e) => {
              setName(e.target.value);
              setError(null);
            }}
            maxLength={17}
            spellCheck={false}
            autoComplete="off"
            aria-describedby={error ? 'amigo-error' : undefined}
            className="campo min-w-0"
          />
          <button type="submit" disabled={busy || !name.trim()} className="boton oro !px-4">
            <Plus className="w-4.5 h-4.5" /> Añadir
          </button>
        </div>
        {error && (
          <p id="amigo-error" role="alert" className="text-[13px] text-rojo mt-2">
            {error}
          </p>
        )}
      </form>

      <div className="flex-1 min-h-0 overflow-y-auto px-5 py-3">
        {removed && (
          <p role="status" className="flex items-center justify-between gap-3 text-[13px] text-claro py-2">
            <span className="min-w-0 truncate">{removed} ya no está en tu lista.</span>
            <button onClick={() => run(() => onAdd(removed))} className="font-bold text-cian hover:underline shrink-0">
              Deshacer
            </button>
          </p>
        )}
        {list.length === 0 ? (
          <div className="py-6 text-center">
            <p className="font-bold">Aún no tienes amigos en la lista</p>
            <p className="text-[13px] text-suave mt-1">Escribe su nombre y verás aquí cuándo juegan.</p>
          </div>
        ) : (
          <ul>
            {list.map((f) => (
              <Row key={f.name} name={f.name} status={f.status}>
                <button
                  onClick={() =>
                    run(async () => {
                      await onRemove(f.name);
                      setRemoved(f.name);
                    })
                  }
                  disabled={busy}
                  title="Quitar de la lista"
                  aria-label={`Quitar a ${f.name} de la lista`}
                  className="icono peligro"
                >
                  <UserMinus className="w-4.5 h-4.5" />
                </button>
              </Row>
            ))}
          </ul>
        )}

        {others.length > 0 && (
          <section className="mt-3 pt-4 border-t border-linea">
            <h3 className="text-[13px] font-bold text-suave mb-1">También en el servidor</h3>
            <ul>
              {others.map((p) => (
                <Row key={p} name={p} status="online">
                  {addButton(p)}
                </Row>
              ))}
            </ul>
          </section>
        )}

        {met.length > 0 && (
          <section className="mt-3 pt-4 border-t border-linea">
            <h3 className="text-[13px] font-bold text-suave">Has coincidido con</h3>
            <p className="text-[13px] text-suave mb-1">Jugadores que han estado a menos de 4 chunks de ti.</p>
            <ul>
              {met.map((r) => (
                <Row key={r.name} name={r.name} status={presence(r.name, players, server)} text={ago(r.seen)}>
                  {addButton(r.name)}
                </Row>
              ))}
            </ul>
          </section>
        )}
      </div>

      <footer className="px-5 py-4 border-t border-linea text-[13px] text-suave leading-snug">
        {server && !server.online ? 'El servidor no está disponible. ' : ''}
        Solo tú ves estas listas. Para construir juntos, añade también a tu amigo en el juego.
      </footer>
    </SidePanel>
  );
}
