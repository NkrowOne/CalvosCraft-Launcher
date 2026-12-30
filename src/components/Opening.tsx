import { useEffect, useMemo, useRef, useState } from 'react';
import { X } from 'lucide-react';
import { useAway } from '../lib/away';
import { landscape, type Moment } from '../lib/daytime';
import { TIPS, type Tip } from '../lib/tips';
import type { LaunchProgress } from '../lib/types';
import { Motes } from './Scene';

/** Los cuatro pasos hasta que se ve el juego: qué avisos los componen y en qué porcentaje termina cada uno. */
const STEPS = [
  { label: 'Mods', end: 0.3, stages: ['init', 'auth', 'modpack'] },
  { label: 'Java', end: 0.45, stages: ['java'] },
  { label: 'Minecraft', end: 0.96, stages: ['minecraft', 'fabric', 'libraries', 'assets'] },
  { label: 'Inicio', end: 1, stages: ['launch', 'running', 'ready'] },
];

const TIP_MS = 6500;
/** Al principio se pide no cerrar la ventana, y la escena no se detiene aunque pase a segundo plano: quedaría a medias. */
const START_MS = 2600;

/** Lo que tardó el juego en abrirse la última vez: el último tramo de la línea avanza a ese ritmo. */
const TIME_KEY = 'calvoscraft-apertura-ms';

function lastOpeningTime(): number {
  const saved = Number(localStorage.getItem(TIME_KEY));
  return saved >= 3000 && saved <= 120_000 ? saved : 18_000;
}

function useTip(running: boolean): Tip | null {
  // Cada vez empieza por uno distinto
  const [index, setIndex] = useState(() => Math.floor(Date.now() / 1000) % TIPS.length);
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => setIndex((i) => (i + 1) % TIPS.length), TIP_MS);
    return () => window.clearInterval(timer);
  }, [running]);
  return running ? TIPS[index] : null;
}

function TipLine({ tip }: { tip: Tip }) {
  const { mark: Mark, text } = tip;
  return (
    <p className="consejo">
      <span className="tecla">{typeof Mark === 'string' ? Mark : <Mark aria-hidden className="w-4.5 h-4.5" />}</span>
      {text}
    </p>
  );
}

interface Props {
  progress: LaunchProgress;
  /** El juego ya está en marcha, pero aún no se ve */
  opening: boolean;
  animated: boolean;
  moment: Moment;
  leaving: boolean;
  onCancel: () => void;
}

/** Medidas de los paisajes, y lo que ocupa el menú lateral (.con-menu) */
const RATIO = 1680 / 1050;
const MENU_SHIFT = 54;

/** Dónde está ahora la cámara de la portada: la apertura parte de ese mismo encuadre y no se nota el cambio. */
function startingShot(): React.CSSProperties {
  const front = document.querySelector('.camara > img:not(.globo)')?.getBoundingClientRect();
  if (!front) return {};
  const top = 40; // La barra de título
  const [width, height] = [window.innerWidth, window.innerHeight - top];
  return {
    '--x': `${front.x + front.width / 2 - width / 2 - MENU_SHIFT}px`,
    '--y': `${front.y + front.height / 2 - top - height / 2}px`,
    '--escala': Math.max(front.width, front.height * RATIO) / Math.max(width, height * RATIO),
  } as React.CSSProperties;
}

/** El rótulo dentro del paisaje de la ciudad: su centro y su ancho, en proporción a la imagen. */
const SIGN = { x: 0.5, y: 552 / 1050, width: 725 / 1680 };

/** Lo que hay del rótulo del paisaje al logotipo, para que uno se convierta en el otro sin que se vean dos. */
function landing(): React.CSSProperties {
  const view = document.querySelector('.avance')?.getBoundingClientRect();
  const stage = document.querySelector('.apertura')?.getBoundingClientRect();
  const push = document.querySelector('.empuje');
  const logo = document.querySelector<HTMLElement>('.rotulo');
  if (!view || !stage || !push || !logo) return {};
  // Si el juego se abre enseguida, la escena aún se está apartando del menú lateral: ese desvío desaparece y no cuenta
  const shift = new DOMMatrix(getComputedStyle(push).transform).m41;
  const [x, y] = [view.x - shift + view.width * SIGN.x - stage.x, view.y + view.height * SIGN.y - stage.y];
  return {
    '--dx': `${stage.width / 2 - x}px`,
    '--dy': `${stage.height * 0.4 - y}px`, // El 48 % de .rotulo, menos lo que sube
    '--e': logo.offsetWidth / (view.width * SIGN.width),
    '--origen': `${x}px ${y}px`,
  } as React.CSSProperties;
}

/**
 * De pulsar «Jugar» a que aparece el juego: la portada se despeja y la cámara avanza hacia el rótulo de la ciudad.
 * Al final queda el logotipo sobre la ciudad en píxeles, que es como empieza la pantalla de carga del juego.
 * Todo se mueve con transform y opacity: lo hace la tarjeta gráfica y no quita tiempo a la apertura.
 */
export function Opening({ progress, opening, animated, moment, leaving, onCancel }: Props) {
  const away = useAway();
  const [cancelling, setCancelling] = useState(false);
  const [started, setStarted] = useState(false);
  const [shot] = useState(startingShot);
  const [duration] = useState(lastOpeningTime);
  const since = useRef(0);
  const ready = progress.stage === 'ready';
  const last = useMemo(() => (ready ? landing() : {}), [ready]);
  const tip = useTip(!ready);

  useEffect(() => {
    const timer = window.setTimeout(() => setStarted(true), START_MS);
    return () => window.clearTimeout(timer);
  }, []);

  useEffect(() => {
    if (opening) since.current = performance.now();
  }, [opening]);

  useEffect(() => {
    if (ready && since.current) localStorage.setItem(TIME_KEY, String(Math.round(performance.now() - since.current)));
  }, [ready]);

  const step = Math.max(0, STEPS.findIndex((s) => s.stages.includes(progress.stage)));
  const filled = (i: number) => {
    if (i !== step) return i < step ? 1 : 0;
    if (ready) return 1;
    if (opening) return 0.92;
    const start = i ? STEPS[i - 1].end : 0;
    return Math.max(0.04, Math.min(1, (progress.percent - start) / (STEPS[i].end - start)));
  };
  const layer = (name: string) => landscape('ciudad', moment, name);
  const percent = Math.round(Math.min(1, progress.percent) * 100);

  const state = [ready ? 'lista' : !opening && 'con-menu', leaving && 'se-va', !animated ? 'fija' : away && started && !ready ? 'quieta' : '']
    .filter(Boolean)
    .join(' ');

  return (
    <section className={`apertura ${moment} ${state}`} style={last} aria-label="Apertura del juego">
      <div aria-hidden className={`escena ${moment}`}>
        <img src={layer('cielo')} alt="" />
        <img src={layer('nubes')} alt="" className="nubes" />
        <div className="empuje">
          <div className="avance" style={shot}>
            <img src={layer('ciudad')} alt="" />
            <img src={layer('haces-1')} alt="" className="haces" />
            <img src={layer('haces-2')} alt="" className="haces otros" />
          </div>
        </div>
        <Motes />
        <div className="grano" />
        <div className="penumbra" />
      </div>

      <div aria-hidden className="telon">
        {ready && <Motes />}
        <div className="horizonte">
          <i className="lejos" />
          <i className="noria" />
          <i className="cerca" />
        </div>
        <div className="rotulo">
          <img src="/img/logo.webp" alt="" />
          <div className="brillo">
            <i />
          </div>
        </div>
      </div>

      {/* Una vez que se abre el juego ya no hay nada que cancelar */}
      {!opening && !leaving && progress.stage !== 'launch' && (
        <button
          onClick={() => {
            setCancelling(true);
            onCancel();
          }}
          disabled={cancelling}
          className="boton menor absolute top-7 right-7 animate-aparece"
        >
          <X className="w-4 h-4" /> {cancelling ? 'Cancelando…' : 'Cancelar'}
        </button>
      )}

      <div className="avisos">
        <p role="status" className="text-lg font-bold">
          {opening ? (ready ? 'Todo listo.' : 'Abriendo Minecraft…') : progress.message}
          {!opening && <span className="ml-3 tabular-nums text-oro">{percent} %</span>}
        </p>
        <ol
          className="tramos"
          role="progressbar"
          aria-label="Progreso"
          aria-valuenow={opening ? undefined : percent}
        >
          {STEPS.map((s, i) => (
            <li key={s.label} className={i < step || ready ? 'hecho' : i === step ? 'actual' : ''}>
              <span className="tramo">
                <Fill to={filled(i)} ms={opening && i === step && !ready ? duration : 450} />
              </span>
              {s.label}
            </li>
          ))}
        </ol>
        <div className="h-9">
          {!opening && progress.stage !== 'launch' && !started ? (
            <p className="consejo">No cierres esta ventana mientras se prepara el juego.</p>
          ) : (
            tip && <TipLine key={tip.text} tip={tip} />
          )}
        </div>
      </div>
    </section>
  );
}

/** Un tramo de la línea. Empieza vacío para que se vea avanzar también si aparece ya con su valor. */
function Fill({ to, ms }: { to: number; ms: number }) {
  const [value, setValue] = useState(0);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setValue(to));
    return () => cancelAnimationFrame(frame);
  }, [to]);
  return <i style={{ transform: `scaleX(${value})`, transitionDuration: `${ms}ms` }} />;
}
