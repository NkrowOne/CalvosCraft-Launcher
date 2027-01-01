import { useEffect, useRef, useState } from 'react';
import { Check, Clock, UserMinus, UserPlus, X } from 'lucide-react';
import { ago, presence, sameName } from '../lib/friends';
import type { Person, RecentPlayer, ServerStatus, Social, SocialAction } from '../lib/types';
import { api } from '../lib/api';
import { LABEL, Row, SidePanel } from './FriendsPanel';

interface Props {
  social: Social;
  onChange: (action: SocialAction, who: string) => Promise<Social>;
  onOpen: () => void;
  /** Los nombres guardados en este ordenador antes de que la lista estuviera en el servidor */
  saved: string[];
  onForget: (name: string) => Promise<void>;
  /** Los nombres de quienes se sabe que están conectados */
  players: string[];
  server: ServerStatus | null;
  /** El jugador de la cuenta activa, que no aparece en su propia lista */
  me: string | null;
  onClose: () => void;
}

const byName = (a: Person, b: Person) => a.name.localeCompare(b.name, 'es');
const SEARCH_FROM = 3;

function Section({ title, count, hint, children }: { title: string; count?: number; hint?: string; children: React.ReactNode }) {
  return (
    <section className="pt-4 mt-3 border-t border-linea first:pt-0 first:mt-0 first:border-0">
      <h3 className="text-[13px] font-bold text-suave flex items-center gap-2">
        {title}
        {count !== undefined && <span className="min-w-5 px-1.5 rounded-full bg-oro text-center text-[12px] leading-5 text-noche tabular-nums">{count}</span>}
      </h3>
      {hint && <p className="text-[13px] text-suave mt-0.5">{hint}</p>}
      <ul className="mt-1">{children}</ul>
    </section>
  );
}

/** Los amigos, que son los mismos en el juego: solicitudes, quién está en el servidor y con quién se ha coincidido. */
export function SocialPanel({ social, onChange, onOpen, saved, onForget, players, server, me, onClose }: Props) {
  const [name, setName] = useState('');
  const [found, setFound] = useState<Person[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<string | null>(null); // A quién se va a quitar, mientras se confirma
  const [recent, setRecent] = useState<RecentPlayer[]>([]);
  const search = useRef(0);
  useEffect(() => {
    onOpen();
    api.getRecentPlayers().then(setRecent).catch(() => {});
  }, []);

  const ready = social.standing === 'ready';
  const text = name.trim();

  // Se busca al dejar de escribir
  useEffect(() => {
    const mine = ++search.current;
    setFound(null);
    if (!ready || text.length < SEARCH_FROM) return;
    const timer = window.setTimeout(() => {
      onChange('search', text)
        .then((s) => mine === search.current && setFound(s.found.filter((p) => !(me && sameName(me, p.name)))))
        .catch((err) => mine === search.current && setError(String(err)));
    }, 350);
    return () => window.clearTimeout(timer);
  }, [text, ready]);

  const act = async (action: SocialAction, who: string, then?: () => unknown) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const { message, standing } = await onChange(action, who);
      if (standing !== 'ready') return;
      setNotice(message);
      await then?.();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
      setLeaving(null);
    }
  };
  /** Con la solicitud enviada, el nombre deja de hacer falta en la lista de este ordenador. */
  const request = (who: string, nick = who) =>
    act('request', who, () => {
      setName('');
      const old = saved.find((s) => sameName(s, nick));
      return old && onForget(old);
    });

  const known = (nick: string) => social.people.find((p) => sameName(p.name, nick));
  const free = (nick: string) => !known(nick) && !(me && sameName(me, nick));
  const group = (bond: Person['bond']) => social.people.filter((p) => p.bond === bond).sort(byName);
  const received = group('received');
  const friends = group('friend').sort((a, b) => Number(b.online) - Number(a.online));
  const sent = group('sent');
  const pending = saved.filter(free);
  const others = players.filter((p) => free(p) && !pending.some((s) => sameName(s, p)));
  const met = recent.filter((r) => free(r.name) && ![...players, ...pending].some((p) => sameName(p, r.name)));

  const addButton = (who: string, nick = who) => (
    <button onClick={() => request(who, nick)} disabled={busy} title="Enviar solicitud de amistad" aria-label={`Enviar una solicitud de amistad a ${nick}`} className="icono">
      <UserPlus className="w-4.5 h-4.5" />
    </button>
  );
  const answer = (p: Person) => (
    <span className="flex items-center gap-1 shrink-0">
      <button onClick={() => act('accept', p.id)} disabled={busy} aria-label={`Aceptar la solicitud de ${p.name}`} className="boton verde menor !px-3">
        <Check aria-hidden className="w-4 h-4" /> Aceptar
      </button>
      <button onClick={() => act('reject', p.id)} disabled={busy} title="Rechazar" aria-label={`Rechazar la solicitud de ${p.name}`} className="icono peligro">
        <X className="w-4.5 h-4.5" />
      </button>
    </span>
  );
  const status = (online: boolean) => (social.standing === 'away' ? 'unknown' : online ? 'online' : 'offline');

  return (
    <SidePanel onClose={onClose}>
      {ready && (
        <form
          className="px-5 pb-4 border-b border-linea"
          onSubmit={(e) => {
            e.preventDefault();
            const same = found?.find((p) => sameName(p.name, text));
            const waiting = received.find((p) => sameName(p.name, text));
            if (waiting) act('accept', waiting.id, () => setName(''));
            else request(same?.id ?? text, text);
          }}
        >
          <label htmlFor="amigo" className="block text-[13px] font-bold mb-1.5">
            Enviar una solicitud de amistad
          </label>
          <div className="flex gap-2">
            <input
              id="amigo"
              autoFocus
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setError(null);
                setNotice(null);
              }}
              maxLength={17}
              spellCheck={false}
              autoComplete="off"
              placeholder="Nombre en el juego"
              aria-describedby={error ? 'amigo-error' : undefined}
              className="campo min-w-0"
            />
            <button type="submit" disabled={busy || !text} className="boton oro !px-4">
              Enviar
            </button>
          </div>
          {error && (
            <p id="amigo-error" role="alert" className="text-[13px] text-rojo mt-2">
              {error}
            </p>
          )}
          {notice && (
            <p role="status" className="text-[13px] text-verde mt-2">
              {notice}
            </p>
          )}
          {found && !error && (
            <ul className="mt-2 max-h-52 overflow-y-auto" aria-label="Jugadores encontrados">
              {found.length === 0 && <li className="text-[13px] text-suave py-2">Ningún jugador del servidor tiene un nombre parecido.</li>}
              {found.map((p) => {
                const bond = known(p.name)?.bond ?? 'none'; // Puede haber cambiado desde que se buscó
                return (
                  <Row key={p.id} name={p.name} status={status(p.online)} text={bond === 'friend' ? 'Ya sois amigos' : bond === 'sent' ? 'Solicitud enviada' : undefined}>
                    {bond === 'none' ? addButton(p.id, p.name) : bond === 'received' ? answer(p) : null}
                  </Row>
                );
              })}
            </ul>
          )}
        </form>
      )}

      <div className="flex-1 min-h-0 overflow-y-auto px-5 py-4">
        {social.standing === 'no_key' && (
          <div className="mb-3 p-4 rounded-xl bg-panel-2 border border-linea">
            <p className="font-bold">{social.account_id ? 'Entra una vez en el servidor' : 'Añade tu cuenta'}</p>
            <p className="text-[13px] text-claro mt-1">
              {social.account_id ? 'Así confirmas que la cuenta es tuya. Después verás aquí a tus amigos del juego y sus solicitudes.' : 'Con ella verás aquí a tus amigos del juego y sus solicitudes.'}
            </p>
          </div>
        )}

        {received.length > 0 && (
          <Section title="Solicitudes de amistad" count={received.length}>
            {received.map((p) => (
              <Row key={p.id} name={p.name} status={status(p.online)} text={p.online ? undefined : 'Quiere añadirte'}>
                {answer(p)}
              </Row>
            ))}
          </Section>
        )}

        {friends.length > 0 && (
          <Section title="Tus amigos">
            {friends.map((p) =>
              leaving === p.id ? (
                <li key={p.id} className="py-2">
                  <p className="text-sm font-bold">¿Quieres quitar a {p.name} de tus amigos?</p>
                  <p className="text-[13px] text-suave">Tú también dejarás de aparecer en su lista.</p>
                  <div className="flex gap-2 mt-2">
                    <button onClick={() => act('remove', p.id)} disabled={busy} className="boton rojo menor">
                      Quitar
                    </button>
                    <button autoFocus onClick={() => setLeaving(null)} className="boton menor">
                      Cancelar
                    </button>
                  </div>
                </li>
              ) : (
                <Row key={p.id} name={p.name} status={status(p.online)}>
                  {ready && (
                    <button onClick={() => setLeaving(p.id)} disabled={busy} title="Quitar de tus amigos" aria-label={`Quitar a ${p.name} de tus amigos`} className="icono peligro">
                      <UserMinus className="w-4.5 h-4.5" />
                    </button>
                  )}
                </Row>
              ),
            )}
          </Section>
        )}

        {ready && social.people.length === 0 && pending.length === 0 && (
          <div className="py-4 text-center">
            <p className="font-bold">Aún no tienes amigos en la lista</p>
            <p className="text-[13px] text-suave mt-1">Escribe el nombre de un jugador para enviarle una solicitud.</p>
          </div>
        )}

        {sent.length > 0 && (
          <Section title="Solicitudes enviadas">
            {sent.map((p) => (
              <Row key={p.id} name={p.name} status={status(p.online)} text={p.online ? 'En el servidor, sin responder' : 'Sin responder'}>
                {ready ? (
                  <button onClick={() => act('cancel', p.id)} disabled={busy} title="Cancelar la solicitud" aria-label={`Cancelar la solicitud a ${p.name}`} className="icono peligro">
                    <X className="w-4.5 h-4.5" />
                  </button>
                ) : (
                  <Clock aria-hidden className="w-4.5 h-4.5 text-suave" />
                )}
              </Row>
            ))}
          </Section>
        )}

        {pending.length > 0 && (
          <Section title="De tu lista anterior" hint={ready ? 'Envíales una solicitud para que también sean tus amigos en el juego.' : undefined}>
            {pending.map((p) => (
              <Row key={p} name={p} status={presence(p, players, server)}>
                <span className="flex shrink-0">
                  {ready && addButton(p)}
                  <button onClick={() => onForget(p)} title="Quitar de la lista" aria-label={`Quitar a ${p} de la lista`} className="icono peligro">
                    <X className="w-4.5 h-4.5" />
                  </button>
                </span>
              </Row>
            ))}
          </Section>
        )}

        {others.length > 0 && (
          <Section title="También en el servidor">
            {others.map((p) => (
              <Row key={p} name={p} status="online">
                {ready && addButton(p)}
              </Row>
            ))}
          </Section>
        )}

        {met.length > 0 && (
          <Section title="Has coincidido con" hint="Jugadores que han estado a menos de 4 chunks de ti.">
            {met.map((r) => (
              <Row key={r.name} name={r.name} status={presence(r.name, players, server)} text={ago(r.seen)}>
                {ready && addButton(r.name)}
              </Row>
            ))}
          </Section>
        )}
      </div>

      <footer className="px-5 py-4 border-t border-linea text-[13px] text-suave leading-snug">
        {social.standing === 'away' ? `${social.message ?? 'El servidor no responde.'} ` : ''}
        Es la misma lista que ves en el juego. El permiso para construir en tus parcelas se concede aparte.
      </footer>
    </SidePanel>
  );
}
