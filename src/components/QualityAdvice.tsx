import { useEffect, useState } from 'react';
import { Gauge } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality } from '../lib/types';

const REASON: Record<NonNullable<Quality['modest']>, string> = {
  memory: 'Tu ordenador tiene 8 GB de memoria o menos.',
  integrated: 'Tu ordenador usa una tarjeta gráfica integrada.',
  card: 'Tu tarjeta gráfica tiene 2 GB de memoria o menos.',
};

const TITLE: Record<NonNullable<Quality['advice']>, string> = {
  start: 'Empezarás con la calidad «Rendimiento»',
  set: 'Juegas con la calidad «Rendimiento»',
  try: 'Te recomendamos la calidad «Rendimiento»',
};

/** En un ordenador modesto: qué calidad se le ha puesto o cuál le conviene, y cómo cambiarla. Se muestra hasta que se responde. */
export function QualityAdvice({ busy }: { busy: boolean }) {
  const [quality, setQuality] = useState<Quality | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (busy) return;
    api
      .getQuality()
      .then(setQuality)
      .catch(() => {});
  }, [busy]);

  if (busy || !quality?.advice || !quality.modest) return null;
  const recommended = quality.advice === 'try';

  const change = () =>
    api
      .setQuality(recommended ? 'fast' : 'balanced')
      .then(setQuality)
      .catch((err) => setError(String(err)));
  const close = () => {
    setQuality(null);
    api.closeQualityAdvice().catch(() => {});
  };

  return (
    <section
      aria-label="Calidad gráfica"
      className="capa animate-aparece flex items-start gap-3.5 max-w-[34rem] px-4 py-3.5 rounded-xl bg-noche/85 border border-linea"
    >
      <span className="grid place-items-center w-9 h-9 shrink-0 rounded-lg bg-panel-2 text-oro">
        <Gauge aria-hidden className="w-5 h-5" />
      </span>
      <div className="min-w-0">
        <h2 className="text-sm font-bold">{TITLE[quality.advice]}</h2>
        <p role={error ? 'alert' : undefined} className={`text-[13px] leading-snug mt-0.5 ${error ? 'text-rojo' : 'text-claro'}`}>
          {error ?? `${REASON[quality.modest]} Con esta calidad, el juego va más fluido. Puedes cambiarla en Ajustes.`}
        </p>
        <div className="flex flex-wrap gap-2.5 mt-2.5">
          {recommended ? (
            <>
              <button onClick={change} className="boton oro menor">Usar «Rendimiento»</button>
              <button onClick={close} className="boton menor">Ahora no</button>
            </>
          ) : (
            <>
              <button onClick={close} className="boton oro menor">Entendido</button>
              <button onClick={change} className="boton menor">Usar «Equilibrado»</button>
            </>
          )}
        </div>
      </div>
    </section>
  );
}
