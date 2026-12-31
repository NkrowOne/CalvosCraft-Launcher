import { useEffect, useRef, useState } from 'react';
import { Check, Gauge, X } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality, QualityLevel } from '../lib/types';

const REASON: Record<NonNullable<Quality['modest']>, string> = {
  memory: 'Tu ordenador tiene 8 GB de memoria o menos.',
  integrated: 'Tu ordenador usa una tarjeta gráfica integrada.',
  card: 'Tu tarjeta gráfica tiene 2 GB de memoria o menos.',
};

const OPTIONS: { id: QualityLevel; label: string; text: string }[] = [
  { id: 'fast', label: 'Rendimiento', text: 'El juego va más fluido. Se ve hasta menos distancia y con menos efectos.' },
  { id: 'balanced', label: 'Equilibrado', text: 'Se ve más lejos y con más detalle, pero puede ir a tirones.' },
];

/** La primera vez, antes de jugar: se elige en el centro de la ventana, con la recomendada ya marcada. */
function FirstQuality({ reason, onChoose, onClose }: { reason: string; onChoose: (level: QualityLevel) => void; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [picked, setPicked] = useState<QualityLevel>('fast');
  useEffect(() => {
    ref.current?.showModal();
  }, []);

  return (
    <dialog
      ref={ref}
      aria-labelledby="primera-calidad"
      onCancel={onClose}
      className="panel m-auto w-[min(34rem,90vw)] p-7 bg-[#0b1937]! text-texto text-center backdrop:bg-noche/75 animate-aparece"
    >
      <span className="grid place-items-center w-14 h-14 mx-auto rounded-2xl bg-panel-2 text-oro">
        <Gauge aria-hidden className="w-8 h-8" />
      </span>
      <h2 id="primera-calidad" tabIndex={-1} autoFocus style={{ outline: 'none' }} className="mt-4 font-display text-2xl font-extrabold">
        Elige la calidad gráfica
      </h2>
      <p className="mt-1.5 text-sm text-claro text-balance">{reason} Te recomendamos «Rendimiento».</p>

      <div role="group" aria-label="Calidad gráfica" className="grid grid-cols-2 gap-3 mt-5">
        {OPTIONS.map((o) => {
          const chosen = o.id === picked;
          return (
            <button
              key={o.id}
              aria-pressed={chosen}
              onClick={() => setPicked(o.id)}
              className={`flex flex-col text-left p-4 rounded-xl border-2 transition ${chosen ? 'bg-panel-2 border-oro' : 'bg-[#071127] border-linea hover:border-azul'}`}
            >
              <span className="flex items-center justify-between w-full text-base font-bold">
                {o.label}
                <span
                  aria-hidden
                  className={`grid place-items-center w-5.5 h-5.5 rounded-full border-2 ${chosen ? 'bg-oro border-oro text-noche' : 'border-linea'}`}
                >
                  {chosen && <Check className="w-3.5 h-3.5" strokeWidth={3.5} />}
                </span>
              </span>
              <span className={`mt-1.5 text-[13px] leading-snug ${chosen ? 'text-claro' : 'text-suave'}`}>{o.text}</span>
            </button>
          );
        })}
      </div>

      <button onClick={() => onChoose(picked)} className="boton oro mt-6 min-w-44">
        Continuar
      </button>
      <p className="mt-3 text-[13px] text-suave">Puedes cambiarla cuando quieras en Ajustes.</p>
    </dialog>
  );
}

/** En un ordenador modesto. A quien ya juega solo se le recomienda, en una línea junto a «Jugar». */
export function QualityAdvice({ busy }: { busy: boolean }) {
  const [quality, setQuality] = useState<Quality | null>(null);
  const [done, setDone] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (busy) return;
    setDone(false);
    api
      .getQuality()
      .then(setQuality)
      .catch(() => {});
  }, [busy]);

  if (busy || !quality?.modest || !(quality.advice || done)) return null;

  const choose = (level: QualityLevel, thank: boolean) =>
    api
      .setQuality(level)
      .then((q) => {
        setQuality(q);
        setDone(thank);
      })
      .catch((err) => setError(String(err)));
  const close = () => {
    setQuality(null);
    api.closeQualityAdvice().catch(() => {});
  };

  if (quality.advice === 'start') {
    return <FirstQuality reason={REASON[quality.modest]} onChoose={(level) => choose(level, false)} onClose={close} />;
  }

  const set = done || quality.advice === 'set';
  return (
    <section
      aria-label="Calidad gráfica"
      title={REASON[quality.modest]}
      className="capa animate-aparece flex items-center gap-3 max-[1100px]:gap-2 min-w-0 h-17 pl-3.5 pr-2 whitespace-nowrap rounded-2xl bg-noche/85 border border-linea"
    >
      {set ? <Check aria-hidden className="w-5 h-5 shrink-0 text-verde" /> : <Gauge aria-hidden className="w-5 h-5 shrink-0 text-oro max-[1100px]:hidden" />}
      <p role={error ? 'alert' : 'status'} className={`min-w-0 text-[13px] leading-snug ${error ? 'text-rojo whitespace-normal line-clamp-3' : ''}`}>
        {error ?? (
          <>
            <span className="block font-bold">{set ? 'Calidad «Rendimiento»' : '¿Te va a tirones?'}</span>
            <span className="block text-claro">{set ? 'Cámbiala en Ajustes.' : 'Prueba «Rendimiento».'}</span>
          </>
        )}
      </p>
      {!set && !error && (
        <button onClick={() => choose('fast', true)} className="boton menor shrink-0">
          Activar
        </button>
      )}
      <button onClick={close} aria-label="Cerrar aviso" className="shrink-0 p-1 text-suave hover:text-white">
        <X className="w-4.5 h-4.5" />
      </button>
    </section>
  );
}
