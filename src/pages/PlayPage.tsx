import { useEffect, useRef, useState } from 'react';
import { Play, RotateCw, ScrollText } from 'lucide-react';
import { CrashHelp } from '../components/CrashHelp';
import { NewsCard } from '../components/NewsCard';
import { Scene, type Place } from '../components/Scene';
import { Head, Notice } from '../components/ui';
import type { Crash, LaunchProgress, ModpackStatus, NavTab, PublicAccount, ServerStatus } from '../lib/types';

interface Props {
  account: PublicAccount | null;
  server: ServerStatus | null;
  modpack: ModpackStatus | null;
  launching: boolean;
  gameRunning: boolean;
  opening: boolean;
  animated: boolean;
  progress: LaunchProgress | null;
  error: string | null;
  crash: Crash | null;
  onLaunch: (forceRepair?: boolean) => void;
  onNavigate: (tab: NavTab) => void;
  onDismissError: () => void;
}

const PLACES: { id: Place; title: string }[] = [
  { id: 'ciudad', title: 'Ciudad' },
  { id: 'parcelas', title: 'Barrio' },
  { id: 'calvos', title: 'Plaza' },
  { id: 'noche', title: 'Noche' },
];

/** Los cuatro pasos que ve el jugador mientras se prepara el juego. */
const STEPS: { label: string; stages: string[] }[] = [
  { label: 'Mods', stages: ['init', 'auth', 'modpack'] },
  { label: 'Java', stages: ['java'] },
  { label: 'Minecraft', stages: ['minecraft', 'fabric', 'libraries', 'assets'] },
  { label: 'Inicio', stages: ['launch', 'running'] },
];

function ServerPill({ server }: { server: ServerStatus | null }) {
  const players = server?.sample_players || [];
  const text = !server ? 'Comprobando servidor…' : server.online ? 'Servidor disponible' : 'Servidor no disponible';
  return (
    <div className="capa inline-flex items-center gap-3 h-11 px-4 rounded-xl bg-noche/85 border border-linea text-sm font-bold">
      <span
        aria-hidden
        className={`w-3 h-3 rounded-full ${!server ? 'bg-suave animate-pulse' : server.online ? 'bg-verde' : 'bg-rojo'}`}
      />
      {text}
      {server?.online && (
        <>
          <span className="text-suave font-semibold tabular-nums">
            {server.players_online} de {server.players_max} jugadores
          </span>
          {players.length > 0 && (
            <span className="flex gap-1" title={players.join(', ')}>
              {players.slice(0, 5).map((nick) => (
                <Head key={nick} nick={nick} className="w-6 h-6" />
              ))}
            </span>
          )}
        </>
      )}
    </div>
  );
}

function Preparing({ progress }: { progress: LaunchProgress }) {
  const step = Math.max(0, STEPS.findIndex((s) => s.stages.includes(progress.stage)));
  const percent = Math.max(2, Math.min(100, Math.round(progress.percent * 100)));
  return (
    <div className="panel w-[min(34rem,100%)] p-5 animate-aparece">
      <div className="flex justify-between gap-4 text-sm font-bold">
        <span role="status">{progress.message}</span>
        <span className="tabular-nums text-oro">{percent} %</span>
      </div>
      <div
        role="progressbar"
        aria-label="Progreso"
        aria-valuenow={percent}
        className="h-3.5 mt-3 rounded-full bg-noche border border-linea overflow-hidden"
      >
        <div className="h-full rounded-full bg-oro transition-[width] duration-300" style={{ width: `${percent}%` }} />
      </div>
      <ol className="grid grid-cols-4 mt-3.5 text-[13px] font-bold">
        {STEPS.map((s, i) => (
          <li key={s.label} className={i < step ? 'text-verde' : i === step ? 'text-white' : 'text-[#8ea3c9]'}>
            {i + 1}. {s.label}
          </li>
        ))}
      </ol>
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

export function PlayPage({
  account,
  server,
  modpack,
  launching,
  gameRunning,
  opening,
  animated,
  progress,
  error,
  crash,
  onLaunch,
  onNavigate,
  onDismissError,
}: Props) {
  const [place, setPlace] = useState<Place>('ciudad');
  const front = useRedraw();
  // Para que el saludo quepa entero en la ventana más pequeña
  const longName = (account?.username.length ?? 0) > 12;
  const firstTime = Boolean(modpack && !modpack.installed_version);

  // Lo primero es el motivo; lo que sigue a los dos puntos es el detalle técnico
  const [, summary, detail] = /^([^:]+)(?::\s*(.+))?$/s.exec(error || '') || [null, error, null];

  let status = 'Listo para jugar.';
  if (launching) status = 'Preparando el juego. No cierres esta ventana.';
  else if (error) status = 'Pulsa «Jugar» para intentarlo de nuevo.';
  else if (!account) status = 'Configura tu cuenta para empezar.';
  else if (opening) status = 'El launcher se cerrará cuando aparezca el juego.';
  else if (gameRunning) status = 'El juego está en marcha.';
  else if (account.kind === 'calvoscraft' && !account.has_password) status = 'La contraseña se solicitará al pulsar «Jugar».';
  else if (firstTime) status = 'La primera instalación tarda unos minutos.';
  else if (modpack?.update_available) status = 'Actualización disponible. Se instalará al pulsar «Jugar».';

  return (
    <div className="relative h-full overflow-hidden">
      <Scene place={place} animated={animated} paused={gameRunning} />

      <div ref={front} className="frente relative h-full flex flex-col justify-between p-7">
        <div className="flex items-start justify-between gap-5">
          {/* A la izquierda, sobre el cielo: así no tapa el rótulo de la ciudad */}
          <div className="w-[17.625rem]">
            <NewsCard />
          </div>
          <ServerPill server={server} />
        </div>

        <div className="flex flex-col gap-4">
          {error && crash && <CrashHelp crash={crash} onLaunch={onLaunch} onNavigate={onNavigate} onClose={onDismissError} />}
          {error && !crash && (
            <Notice kind="error" onClose={onDismissError}>
              <p className="font-bold">{summary}</p>
              {detail && <p className="text-[13px] opacity-80 mt-0.5 line-clamp-2">{detail}</p>}
              <div className="flex gap-2.5 mt-2.5">
                <button onClick={() => onLaunch(false)} className="boton menor">
                  <RotateCw className="w-4 h-4" /> Reintentar
                </button>
                <button onClick={() => onNavigate('settings')} className="boton menor">
                  <ScrollText className="w-4 h-4" /> Ver registro
                </button>
              </div>
            </Notice>
          )}

          <div className="flex items-end justify-between gap-8">
            <div className="saludo capa min-w-0 flex-1 max-w-[34rem]">
              <h1
                className={`font-display font-extrabold leading-tight tracking-tight truncate ${longName ? 'text-[2rem]' : 'text-[2.6rem]'}`}
              >
                {account ? `Hola, ${account.username}` : 'Te damos la bienvenida'}
              </h1>
              <p className="mt-1 mb-5 text-base text-claro">{status}</p>

              {launching && progress ? (
                <Preparing progress={progress} />
              ) : account ? (
                <button onClick={() => onLaunch(false)} disabled={gameRunning} className="boton verde jugar">
                  <Play className="w-7 h-7 fill-current" />
                  {opening ? 'Abriendo…' : gameRunning ? 'Jugando' : 'Jugar'}
                </button>
              ) : (
                <button onClick={() => onNavigate('accounts')} className="boton oro jugar">
                  Empezar
                </button>
              )}
            </div>

            {!launching && (
              <div className="grid grid-cols-2 gap-2.5 shrink-0" role="group" aria-label="Fondo de la portada">
                {PLACES.map((p) => (
                  <button
                    key={p.id}
                    onClick={() => setPlace(p.id)}
                    aria-pressed={p.id === place}
                    className={`capa relative w-34 h-19 rounded-xl overflow-hidden border-2 transition ${
                      p.id === place ? 'border-oro' : 'border-white/35 hover:border-white'
                    }`}
                  >
                    <img src={`/img/fondos/${p.id}-mini.webp`} alt="" className="w-full h-full object-cover" />
                    <span className="absolute inset-x-0 bottom-0 py-0.5 px-2 text-left text-[13px] font-bold bg-noche/80">
                      {p.title}
                    </span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
