import { useEffect, useState } from 'react';
import { Check, Gauge, X } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality, QualityLevel } from '../lib/types';

const REASON: Record<NonNullable<Quality['modest']>, string> = {
  memory: 'Tienes 8 GB de memoria o menos.',
  integrated: 'Tu tarjeta gráfica es integrada.',
  card: 'Tu gráfica tiene 2 GB o menos.',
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

/**
 * La primera vez, antes de jugar: con cuál empezará y el cambio a un clic. Encima del saludo, con el ancho de la tarjeta de
 * novedades, cabe justo bajo el rótulo de la ciudad. En una ventana pequeña lo taparía, y va junto a «Jugar» (`beside`).
 */
export function FirstQuality({ advice, beside = false }: { advice: Advice; beside?: boolean }) {
  return (
    <section
      aria-label="Calidad gráfica"
      title={advice.reason}
      className={`capa animate-aparece items-center gap-3 bg-noche/85 border border-linea whitespace-nowrap ${
        beside
          ? 'hidden max-[1100px]:flex baja:flex h-17 pl-4 pr-2 rounded-2xl'
          : 'flex max-[1100px]:hidden baja:hidden self-start w-[17.625rem] -mb-3 py-2 pl-4 pr-2 rounded-xl'
      }`}
    >
      <div className="flex-1 min-w-0 text-[13px] leading-[1.4]">
        <h2 className="flex items-center gap-2 font-bold">
          {!beside && <Gauge aria-hidden className="w-4 h-4 shrink-0 text-oro" />}
          Empezarás con «Rendimiento»
        </h2>
        {advice.error ? (
          <p role="alert" className="text-rojo whitespace-normal line-clamp-2">
            {advice.error}
          </p>
        ) : (
          <>
            {!beside && <p className="text-claro">{advice.reason}</p>}
            <button onClick={() => advice.choose('balanced')} className="font-bold text-oro hover:underline underline-offset-3">
              Cambiar a «Equilibrado»
            </button>
          </>
        )}
      </div>
      <button onClick={advice.close} aria-label="Cerrar aviso" className="shrink-0 self-start p-1 text-suave hover:text-white">
        <X className="w-4 h-4" />
      </button>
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
      className="capa animate-aparece flex items-center gap-3 max-[1100px]:gap-2 min-w-0 h-17 pl-3.5 pr-2 whitespace-nowrap rounded-2xl bg-noche/85 border border-linea"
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
