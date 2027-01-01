import { useEffect, useRef, useState } from 'react';
import { Loader2, Play, RotateCw, ScrollText, ShieldAlert, UserRound, Users } from 'lucide-react';
import { CrashHelp } from '../components/CrashHelp';
import { FriendsPanel, SidePanel } from '../components/FriendsPanel';
import { SocialPanel } from '../components/SocialPanel';
import { Marker } from '../components/Marker';
import { NewsCard } from '../components/NewsCard';
import { FirstQuality, QualityTip, useQualityAdvice } from '../components/QualityAdvice';
import { Scene, type Place } from '../components/Scene';
import { Head, Notice } from '../components/ui';
import { landscape, type Moment } from '../lib/daytime';
import { presence, sameName } from '../lib/friends';
import type { useSocial } from '../lib/social';
import type { Crash, HostsIssue, ModpackStatus, NavTab, PublicAccount, ServerStatus } from '../lib/types';

interface Props {
  account: PublicAccount | null;
  server: ServerStatus | null;
  /** Los nombres de quienes se sabe que están conectados */
  players: string[];
  social: ReturnType<typeof useSocial>;
  /** Los guardados en este ordenador */
  friends: string[];
  onAddFriend: (name: string) => Promise<void>;
  onRemoveFriend: (name: string) => Promise<void>;
  modpack: ModpackStatus | null;
  /** De 0 a 1, mientras se actualizan los mods sin haber pulsado «Jugar» */
  modsProgress: number | null;
  modsUpdated: boolean;
  /** Se está preparando o abriendo el juego: la apertura cubre la portada */
  covered: boolean;
  gameRunning: boolean;
  animated: boolean;
  moment: Moment;
  error: string | null;
  crash: Crash | null;
  hostsIssue: HostsIssue | null;
  hostsNotice: string | null;
  hostsError: string | null;
  fixingHosts: boolean;
  onRepairHosts: () => void;
  onDismissHostsNotice: () => void;
  onLaunch: (forceRepair?: boolean) => void;
  onNavigate: (tab: NavTab) => void;
  /** Conecta la cuenta de Microsoft otra vez y abre el juego */
  onReconnect: () => void;
  onDismissError: () => void;
}

const PLACES: { id: Place; title: string }[] = [
  { id: 'ciudad', title: 'Ciudad' },
  { id: 'parcelas', title: 'Barrio' },
  { id: 'calvos', title: 'Plaza' },
  { id: 'noria', title: 'Noria' },
];

/** Las caras que caben en la ventana más pequeña */
const HEADS = 4;

const PLACE_KEY = 'calvoscraft-paisaje';
const lastPlace = () => PLACES.find((p) => p.id === localStorage.getItem(PLACE_KEY))?.id ?? 'ciudad';

function ServerPill({ server, players }: { server: ServerStatus | null; players: string[] }) {
  const more = (server?.players_online ?? 0) - Math.min(players.length, HEADS);
  const text = !server ? 'Comprobando…' : server.online ? 'Online' : 'Offline';
  return (
    <div className="capa inline-flex items-center gap-3 h-11 px-4 rounded-xl bg-noche/85 border border-linea text-sm font-bold">
      <span
        aria-hidden
        className={`w-3 h-3 rounded-full ${!server ? 'bg-suave animate-pulse' : server.online ? 'bg-verde' : 'bg-rojo'}`}
      />
      {text}
      {server?.online && (
        <>
          <span className="text-suave font-semibold tabular-nums whitespace-nowrap">
            {server.players_online} de {server.players_max}
            <span className="max-[1100px]:hidden"> jugadores</span>
          </span>
          {players.length > 0 && (
            <span className="flex items-center gap-1">
              {players.slice(0, HEADS).map((nick) => (
                <span key={nick} title={nick} className="animate-aparece">
                  <Head nick={nick} className="w-6 h-6" />
                </span>
              ))}
              {more > 0 && <span className="ml-0.5 text-[13px] text-suave tabular-nums">+{more}</span>}
            </span>
          )}
        </>
      )}
    </div>
  );
}

/**
 * Vuelve a dibujar los textos y botones de la portada. Si la tarjeta gráfica pierde un trozo de lo ya dibujado,
 * el navegador no se entera y el hueco se queda ahí hasta que algo cambia encima.
 */
function useRedraw() {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const redraw = () => {
      if (!document.hidden) ref.current?.classList.toggle('redibuja');
    };
    const timer = window.setInterval(redraw, 30_000);
    window.addEventListener('focus', redraw);
    window.addEventListener('resize', redraw);
    document.addEventListener('visibilitychange', redraw);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener('focus', redraw);
      window.removeEventListener('resize', redraw);
      document.removeEventListener('visibilitychange', redraw);
    };
  }, []);
  return ref;
}

const LIST = new Intl.ListFormat('es');

export function PlayPage({
  account,
  server,
  players,
  social: { social, open, change },
  friends,
  onAddFriend,
  onRemoveFriend,
  modpack,
  modsProgress,
  modsUpdated,
  covered,
  gameRunning,
  animated,
  moment,
  error,
  crash,
  hostsIssue,
  hostsNotice,
  hostsError,
  fixingHosts,
  onRepairHosts,
  onDismissHostsNotice,
  onLaunch,
  onNavigate,
  onReconnect,
  onDismissError,
}: Props) {
  const [place, setPlace] = useState<Place>(lastPlace);
  const [showFriends, setShowFriends] = useState(false);
  const people = social && social.standing !== 'old' ? social.people : null;
  const friendsHere = people
    ? people.filter((p) => p.bond === 'friend' && p.online && social?.standing === 'ready').map((p) => p.name)
    : friends.filter((f) => presence(f, players, server) === 'online');
  const heads = [...friendsHere, ...players.filter((p) => !friendsHere.some((f) => sameName(f, p)))]; // Los amigos, los primeros
  const requests = people?.filter((p) => p.bond === 'received').length ?? 0;
  const friendsTitle = [requests && `${requests} ${requests === 1 ? 'solicitud' : 'solicitudes'} de amistad`, friendsHere.length && `${friendsHere.length} en el servidor`].filter(Boolean).join(' · ');
  const front = useRedraw();
  const quality = useQualityAdvice(gameRunning || covered);
  const advice = account && !error && !hostsIssue && !hostsNotice ? quality : null;
  // Para que el saludo quepa entero en la ventana más pequeña
  const longName = (account?.username.length ?? 0) > 12;
  const firstTime = Boolean(modpack && !modpack.installed_version);

  // Lo primero es el motivo; lo que sigue a los dos puntos o al salto de línea, el detalle o la solución
  const [, summary, detail] = /^([^:\n]+)(?:(?::\s*|\n)(.+))?$/s.exec(error || '') || [null, error, null];

  // Reintentar no basta: hay que iniciar sesión otra vez
  const reconnect = account?.kind === 'microsoft' && /conecta la cuenta de nuevo/i.test(error ?? '');

  let status = 'Listo para jugar.';
  if (reconnect) status = 'Conecta tu cuenta de Microsoft para jugar.';
  else if (hostsIssue && account?.kind === 'microsoft') status = 'Corrige el archivo hosts para jugar.';
  else if (error) status = 'Pulsa «Jugar» para intentarlo de nuevo.';
  else if (!account) status = 'Inicia sesión o regístrate para empezar.';
  else if (gameRunning) status = 'El juego está en marcha.';
  else if (account.issue === 'no_account') status = 'No hay ninguna cuenta con tu nombre en el servidor.';
  else if (account.issue === 'name_taken') status = 'Tu nombre ya tiene una cuenta en el servidor.';
  else if (account.issue === 'wrong_password') status = 'El servidor no ha aceptado tu contraseña.';
  else if (modsProgress !== null) status = 'Actualizando los mods…';
  else if (account.kind === 'calvoscraft' && !account.has_password) status = 'La contraseña se solicitará al pulsar «Jugar».';
  else if (firstTime) status = 'La primera instalación tarda unos minutos.';
  else if (modpack?.update_available) status = 'Actualización disponible. Se instalará al pulsar «Jugar».';
  else if (modsUpdated) status = 'Mods actualizados. Listo para jugar.';
  const updatingMods = status === 'Actualizando los mods…';

  return (
    <div className="portada relative h-full overflow-hidden">
      <Scene place={place} moment={moment} animated={animated} paused={gameRunning || covered} />

      {showFriends && !social && (
        <SidePanel onClose={() => setShowFriends(false)}>
          <p role="status" className="px-5 text-[13px] text-suave">
            Consultando el servidor…
          </p>
        </SidePanel>
      )}
      {showFriends && social && people && (
        <SocialPanel
          social={social}
          onChange={change}
          onOpen={open}
          saved={friends}
          onForget={onRemoveFriend}
          players={players}
          server={server}
          me={account?.username ?? null}
          onClose={() => setShowFriends(false)}
        />
      )}
      {showFriends && social && !people && (
        <FriendsPanel
          friends={friends}
          players={players}
          server={server}
          me={account?.username ?? null}
          onAdd={onAddFriend}
          onRemove={onRemoveFriend}
          onClose={() => setShowFriends(false)}
        />
      )}

      <div ref={front} inert={covered} className={`frente relative h-full flex flex-col justify-between p-7 ${covered ? 'apartado' : ''}`}>
        <div className="flex items-start justify-between gap-5">
          {/* A la izquierda, sobre el cielo: así no tapa el rótulo de la ciudad */}
          <div className="w-[17.625rem]">
            <NewsCard />
          </div>
          <div className="flex gap-2.5">
            <ServerPill server={server} players={heads} />
            <button
              onClick={() => setShowFriends(true)}
              title={friendsTitle || undefined}
              className="capa inline-flex items-center gap-2.5 h-11 px-4 rounded-xl bg-noche/85 border border-linea text-sm font-bold hover:border-white transition"
            >
              <Users aria-hidden className="w-4.5 h-4.5 text-oro" /> Amigos
              {requests > 0 && <span className="min-w-5.5 px-1.5 rounded-full bg-oro text-center text-[13px] leading-5.5 text-noche tabular-nums">{requests}</span>}
              {friendsHere.length > 0 && <span className="min-w-5.5 px-1.5 rounded-full bg-verde text-center text-[13px] leading-5.5 text-noche tabular-nums">{friendsHere.length}</span>}
            </button>
          </div>
        </div>

        <div className="flex flex-col gap-4">
          {hostsNotice && !hostsIssue && (
            <Notice kind="ok" onClose={onDismissHostsNotice}>
              <p className="font-bold">{hostsNotice}</p>
            </Notice>
          )}
          {hostsIssue && (
            <Notice kind="error">
              <p className="font-bold">El archivo hosts de tu sistema impide iniciar sesión</p>
              <p className="text-[13px] opacity-90 mt-0.5">
                {hostsError ?? `Otro programa desvía ${LIST.format(hostsIssue.domains)}. Al corregirlo se eliminan solo esas direcciones y se guarda una copia del archivo.`}
              </p>
              <div className="flex flex-wrap gap-2.5 mt-2.5">
                <button onClick={onRepairHosts} disabled={fixingHosts} className="boton menor">
                  {fixingHosts ? <Loader2 className="w-4 h-4 animate-spin" /> : <ShieldAlert className="w-4 h-4" />}
                  {fixingHosts ? 'Corrigiendo…' : 'Corregir archivo hosts'}
                </button>
              </div>
            </Notice>
          )}
          {error && crash && <CrashHelp crash={crash} onLaunch={onLaunch} onNavigate={onNavigate} onClose={onDismissError} />}
          {error && !crash && !hostsIssue && (
            <Notice kind="error" onClose={onDismissError}>
              <p className="font-bold">{summary}</p>
              {detail && <p className="text-[13px] opacity-80 mt-0.5 line-clamp-2">{detail}</p>}
              <div className="flex gap-2.5 mt-2.5">
                {reconnect && (
                  <button onClick={onReconnect} className="boton menor">
                    <UserRound className="w-4 h-4" /> Conectar y jugar
                  </button>
                )}
                <button onClick={() => onLaunch(false)} className="boton menor">
                  <RotateCw className="w-4 h-4" /> Reintentar
                </button>
                <button onClick={() => onNavigate('settings')} className="boton menor">
                  <ScrollText className="w-4 h-4" /> Ver registro
                </button>
              </div>
            </Notice>
          )}

          {advice?.kind === 'start' && <FirstQuality advice={advice} />}

          <div className="flex items-end justify-between gap-8 max-[1100px]:gap-4">
            <div className="saludo capa min-w-0 flex-1 max-w-[34rem]">
              <h1
                className={`font-display font-extrabold leading-tight tracking-tight truncate ${longName ? 'text-[2rem]' : 'text-[2.6rem]'}`}
              >
                {account ? `Hola, ${account.username}` : 'Te damos la bienvenida'}
              </h1>
              <p className="mt-1 mb-5 text-base text-claro flex items-center gap-3" role="status">
                {status}
                {updatingMods && (
                  <>
                    <span className="w-40 h-2.5 rounded-full bg-noche border border-linea overflow-hidden shrink-0">
                      <span className="block h-full bg-oro transition-[width]" style={{ width: `${Math.round(modsProgress! * 100)}%` }} />
                    </span>
                    <span className="tabular-nums">{Math.round(modsProgress! * 100)} %</span>
                  </>
                )}
              </p>

              {account ? (
                <div className="flex items-center gap-4">
                  <button onClick={() => onLaunch(false)} disabled={gameRunning || covered} className="boton verde jugar shrink-0">
                    <Play className="w-7 h-7 fill-current" />
                    {gameRunning && !covered ? 'Jugando' : 'Jugar'}
                  </button>
                  {advice && advice.kind !== 'start' && <QualityTip advice={advice} />}
                </div>
              ) : (
                <button onClick={() => onNavigate('accounts')} className="boton oro jugar">
                  Empezar
                </button>
              )}
            </div>

            <div className="relative grid grid-cols-2 gap-2.5 shrink-0" role="group" aria-label="Fondo de la portada">
              <Marker className="capa encima rounded-xl border-2 border-oro" />
              {PLACES.map((p) => (
                <button
                  key={p.id}
                  onClick={() => {
                    localStorage.setItem(PLACE_KEY, p.id);
                    setPlace(p.id);
                  }}
                  aria-pressed={p.id === place}
                  className="capa relative w-34 h-19 rounded-xl overflow-hidden border-2 border-white/35 hover:border-white transition"
                >
                  <img src={landscape(p.id, moment, 'mini')} alt="" className="w-full h-full object-cover" />
                  <span className="absolute inset-x-0 bottom-0 py-0.5 px-2 text-left text-[13px] font-bold bg-noche/80">
                    {p.title}
                  </span>
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
