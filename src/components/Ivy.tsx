import { useEffect, useRef, useState } from 'react';
import { useAway } from '../lib/away';
import type { Moment } from '../lib/daytime';
import { IvyStage, type Gesture, type Mouth } from '../lib/ivy';

export interface Speech {
  /** Vacío: Ivy se calla y desaparece el bocadillo */
  text: string;
  /** Va detrás del texto, en dorado. Puede cambiar sin que Ivy repita la frase. */
  name?: string;
  gesture?: Gesture;
  /** No mira: se está escribiendo una contraseña */
  covered?: boolean;
}

const LETTER = 26; // Milisegundos por letra
const calm = () => window.matchMedia('(prefers-reduced-motion: reduce)').matches;

function mouthFor(letter: string): Mouth {
  if (/[aáeéoó]/i.test(letter)) return 'open';
  return /[\p{L}\d]/u.test(letter) ? 'small' : 'closed';
}

/** Escribe la frase letra a letra y mueve la boca de Ivy a la vez. */
function Bubble({ speech, started, onMouth }: { speech: Speech; started: boolean; onMouth: (mouth: Mouth) => void }) {
  const { text, name } = speech;
  const [shown, setShown] = useState({ text, letters: calm() ? text.length : 0 });
  const letters = shown.text === text ? shown.letters : 0;
  const done = letters >= text.length;

  useEffect(() => {
    if (!started) return;
    if (!text) {
      onMouth('open');
      return;
    }
    if (calm()) {
      setShown({ text, letters: text.length });
      return;
    }
    const start = performance.now();
    const timer = window.setInterval(() => {
      const count = Math.min(text.length, Math.floor((performance.now() - start) / LETTER));
      setShown({ text, letters: count });
      onMouth(count < text.length ? mouthFor(text[count]) : 'open');
      if (count === text.length) window.clearInterval(timer);
    }, LETTER * 2);
    return () => window.clearInterval(timer);
  }, [text, started, onMouth]);

  if (!text) return null;
  return (
    <div className="bocadillo">
      <span className="block text-[13px] font-extrabold text-[#5fd3b4]">Ivy</span>
      {text.slice(0, letters)}
      <span className="opacity-0">{text.slice(letters)}</span>
      {name && <b className={`block truncate text-oro transition-opacity ${done ? '' : 'opacity-0'}`}>{name}</b>}
    </div>
  );
}

/** Ivy recibe a quien entra, como en el servidor: saluda, explica cada paso y mira adonde se señala o se escribe. */
export function Ivy({ moment, speech }: { moment: Moment; speech: Speech }) {
  const boxRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<IvyStage | null>(null);
  const [state, setState] = useState<'loading' | 'ready' | 'failed'>('loading');
  const away = useAway();
  const mouthRef = useRef((mouth: Mouth) => stageRef.current?.setMouth(mouth));

  useEffect(() => {
    const box = boxRef.current;
    if (!box) return;
    const canvas = document.createElement('canvas');
    let stage: IvyStage;
    try {
      stage = new IvyStage(canvas, () => setState('ready'));
    } catch {
      setState('failed'); // Sin gráficos en 3D, se queda la imagen
      return;
    }
    stageRef.current = stage;
    box.append(canvas);
    stage.setStill(calm());
    const resize = new ResizeObserver(() => stage.resize(box.clientWidth, box.clientHeight));
    resize.observe(box);

    const lost = () => setState('failed');
    canvas.addEventListener('webglcontextlost', lost);
    const point = (e: PointerEvent) => stage.lookAt(e.clientX, e.clientY);
    const write = (e: Event) => {
      if (!(e.target instanceof HTMLInputElement)) return;
      const field = e.target.getBoundingClientRect();
      stage.lookAt(field.left + field.width / 3, field.top + field.height / 2);
    };
    window.addEventListener('pointermove', point);
    window.addEventListener('focusin', write);
    window.addEventListener('input', write);
    return () => {
      window.removeEventListener('pointermove', point);
      window.removeEventListener('focusin', write);
      window.removeEventListener('input', write);
      canvas.removeEventListener('webglcontextlost', lost);
      resize.disconnect();
      stage.dispose();
      canvas.remove();
      stageRef.current = null;
    };
  }, []);

  useEffect(() => stageRef.current?.setRunning(!away), [away]);
  useEffect(() => stageRef.current?.setMoment(moment), [moment]);
  useEffect(() => stageRef.current?.setCovered(!!speech.covered), [speech.covered]);
  useEffect(() => {
    if (speech.gesture) stageRef.current?.play(speech.gesture);
  }, [speech.text, speech.gesture]);

  return (
    <div aria-hidden className="recibidor">
      <div ref={boxRef} onClick={() => stageRef.current?.play('wave')} className={`ivy ${state === 'ready' ? '' : 'opacity-0'}`} />
      {state === 'failed' && <img src="/img/ivy-contenta.webp" alt="" className="ivy" />}
      <Bubble speech={speech} started={state !== 'loading'} onMouth={mouthRef.current} />
    </div>
  );
}
