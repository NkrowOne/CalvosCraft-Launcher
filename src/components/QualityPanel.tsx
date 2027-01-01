import { useEffect, useState } from 'react';
import { Check, Loader2 } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality, QualityLevel } from '../lib/types';

const LEVELS: { id: QualityLevel; label: string; text: string; recommended?: string }[] = [
  { id: 'fast', label: 'Rendimiento', text: 'Más fluido. Para ordenadores modestos.', recommended: 'Más fluido. Recomendada para tu ordenador.' },
  { id: 'balanced', label: 'Equilibrado', text: 'Buena imagen sin exigir demasiado.' },
  {
    id: 'high',
    label: 'Alta calidad',
    text: 'Con los shaders BSL. Requiere una buena tarjeta gráfica.',
    recommended: 'Con los shaders BSL. Recomendada para tu ordenador.',
  },
];

/** La calidad gráfica en un clic. `busy`: con el juego abierto no se puede cambiar. */
export function QualityPanel({ busy }: { busy: boolean }) {
  const [quality, setQuality] = useState<Quality | null>(null);
  const [saving, setSaving] = useState<QualityLevel | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [justChosen, setJustChosen] = useState(false);

  // También con el juego abierto: no se puede cambiar, pero sí ver
  useEffect(() => {
    setJustChosen(false);
    api
      .getQuality()
      .then(setQuality)
      .catch(() => {});
  }, [busy]);

  const choose = async (level: QualityLevel) => {
    setSaving(level);
    setError(null);
    setJustChosen(false);
    try {
      setQuality(await api.setQuality(level));
      setJustChosen(true);
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(null);
    }
  };

  const active = LEVELS.find((l) => l.id === quality?.level)?.label;
  let status = 'Ajusta de una vez la distancia de visión, las sombras, las partículas y los shaders.';
  if (saving) status = saving === 'high' && quality?.available ? 'Aplicando la calidad. La primera vez se descargan los shaders BSL…' : 'Aplicando la calidad…';
  else if (quality && !quality.available) status = `Empezarás con «${active}».${quality.level === 'high' ? ' Los shaders BSL se descargan al pulsar «Jugar».' : ''}`;
  else if (busy) status = active ? `Juegas con «${active}». Cierra el juego para cambiarla.` : 'Cierra el juego para cambiar la calidad.';
  else if (justChosen) status = `Guardado: «${active}» se aplicará la próxima vez que abras el juego.`;
  else if (quality?.changed) status = `Tienes elegida «${active}», con alguna opción cambiada por ti.`;
  else if (active) status = `Tienes elegida «${active}».`;
  else if (quality) status = 'Tienes una configuración propia. Al elegir una opción, se sustituirá.';

  return (
    <section className="panel px-6 py-5">
      <h2 className="font-display text-xl font-extrabold">Calidad gráfica</h2>
      <p role={error ? 'alert' : 'status'} className={`text-[13px] mt-1 ${error ? 'text-rojo' : justChosen ? 'text-verde font-bold' : 'text-suave'}`}>
        {error ?? status}
      </p>
      <div role="group" aria-label="Calidad gráfica" className="grid grid-cols-3 gap-2.5 mt-3">
        {LEVELS.map((l) => {
          const chosen = quality?.level === l.id;
          return (
            <button
              key={l.id}
              aria-pressed={chosen}
              disabled={busy || saving !== null || !quality}
              onClick={() => choose(l.id)}
              className={`relative px-3.5 py-2.5 rounded-xl border-2 text-left flex flex-col transition ${
                chosen
                  ? 'bg-panel-2 border-oro'
                  : `bg-[#071127] border-linea enabled:hover:border-azul ${saving === l.id ? '' : 'disabled:opacity-65'}`
              }`}
            >
              <span className="flex items-center justify-between text-sm font-bold">
                {l.label}
                {saving === l.id && <Loader2 aria-hidden className="w-4 h-4 animate-spin text-oro" />}
              </span>
              {/* Nace del marco: -0.5 cubre su grosor y las esquinas siguen su curva */}
              {chosen && (
                <span className="absolute -top-0.5 -right-0.5 flex items-center gap-1 rounded-tr-xl rounded-bl-xl bg-oro pl-2.5 pr-3 py-1 text-xs font-extrabold leading-4 text-noche">
                  <Check aria-hidden className="w-3.5 h-3.5" strokeWidth={3.5} /> Elegida
                </span>
              )}
              <span className={`text-[13px] leading-snug mt-0.5 ${chosen ? 'text-claro' : 'text-suave'}`}>
                {chosen && quality.changed && !busy
                  ? 'Con cambios tuyos. Púlsala para volver a sus valores.'
                  : ((quality?.recommended === l.id && l.recommended) || l.text)}
              </span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
