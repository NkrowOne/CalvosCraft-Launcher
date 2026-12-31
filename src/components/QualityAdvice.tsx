import { useEffect, useState } from 'react';
import { Check, Gauge, X } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality, QualityLevel } from '../lib/types';

const REASON: Record<NonNullable<Quality['modest']>, string> = {
  memory: 'Tu ordenador tiene 8 GB de memoria o menos.',
  integrated: 'Tu ordenador usa una tarjeta gráfica integrada.',
  card: 'Tu tarjeta gráfica tiene 2 GB de memoria o menos.',
};

interface Advice {
  kind: 'start' | 'set' | 'try';
  reason: string;
  error: string | null;
  choose: (level: QualityLevel, thank?: boolean) => void;
  close: () => void;
}

/** Lo que hay que decir sobre la calidad en un ordenador modesto, hasta que se responde. */
export function useQualityAdvice(busy: boolean): Advice | null {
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

  const kind = done ? 'set' : quality?.advice;
  if (busy || !quality?.modest || !kind) return null;
  return {
    kind,
    reason: REASON[quality.modest],
    error,
    choose: (level, thank = false) =>
      api
        .setQuality(level)
        .then((q) => {
          setQuality(q);
          setDone(thank);
        })
        .catch((err) => setError(String(err))),
    close: () => {
      setDone(false);
      setQuality(null);
      api.closeQualityAdvice().catch(() => {});
    },
  };
}

/** La primera vez, antes de jugar: con cuál empezará y el cambio a un clic. Su icono comparte eje con el saludo y «Jugar». */
export function FirstQuality({ advice }: { advice: Advice }) {
  return (
    <section
      aria-label="Calidad gráfica"
      className="capa animate-aparece flex items-start gap-3.5 max-w-[34rem] mb-2 baja:mb-1 px-4 py-3.5 rounded-xl bg-noche/85 border border-linea"
    >
      <span className="grid place-items-center w-9 h-9 shrink-0 rounded-lg bg-panel-2 text-oro">
        <Gauge aria-hidden className="w-5 h-5" />
      </span>
      <div className="min-w-0">
        <h2 className="text-sm font-bold">Empezarás con la calidad «Rendimiento»</h2>
        <p role={advice.error ? 'alert' : undefined} className={`text-[13px] leading-snug mt-0.5 ${advice.error ? 'text-rojo' : 'text-claro'}`}>
          {advice.error ?? `${advice.reason} Con esta calidad, el juego va más fluido. Puedes cambiarla en Ajustes.`}
        </p>
        <div className="flex flex-wrap gap-2.5 mt-2.5">
          <button onClick={advice.close} className="boton oro menor">
            Entendido
          </button>
          <button onClick={() => advice.choose('balanced')} className="boton menor">
            Usar «Equilibrado»
          </button>
        </div>
      </div>
    </section>
  );
}

/** A quien ya juega solo se le recomienda, en una línea junto a «Jugar». */
export function QualityTip({ advice }: { advice: Advice }) {
  const set = advice.kind === 'set';
  return (
    <section
      aria-label="Calidad gráfica"
      title={advice.reason}
      className="capa animate-aparece flex items-center gap-3 max-[1100px]:gap-2 min-w-0 h-17 pl-3.5 pr-2 max-[1100px]:pl-3 max-[1100px]:pr-1 whitespace-nowrap rounded-2xl bg-noche/85 border border-linea"
    >
      {set ? (
        <Check aria-hidden className="w-5 h-5 shrink-0 text-verde" />
      ) : (
        <Gauge aria-hidden className="w-5 h-5 shrink-0 text-oro max-[1100px]:hidden" />
      )}
      <p
        role={advice.error ? 'alert' : 'status'}
        className={`min-w-0 text-[13px] leading-snug ${advice.error ? 'text-rojo whitespace-normal line-clamp-3' : ''}`}
      >
        {advice.error ?? (
          <>
            <span className="block font-bold">{set ? 'Calidad «Rendimiento»' : '¿Te va a tirones?'}</span>
            <span className="block text-claro">{set ? 'Cámbiala en Ajustes.' : 'Prueba «Rendimiento».'}</span>
          </>
        )}
      </p>
      {!set && !advice.error && (
        <button onClick={() => advice.choose('fast', true)} className="boton menor shrink-0">
          Activar
        </button>
      )}
      <button onClick={advice.close} aria-label="Cerrar aviso" className="shrink-0 p-1 text-suave hover:text-white">
        <X className="w-4.5 h-4.5" />
      </button>
    </section>
  );
}
