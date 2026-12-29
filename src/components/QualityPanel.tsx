import { useEffect, useState } from 'react';
import { Check, Loader2 } from 'lucide-react';
import { api } from '../lib/api';
import type { Quality, QualityLevel } from '../lib/types';

const LEVELS: { id: QualityLevel; label: string; text: string }[] = [
  { id: 'fast', label: 'Rendimiento', text: 'Más fluido. Para ordenadores modestos.' },
  { id: 'balanced', label: 'Equilibrado', text: 'Buena imagen sin exigir demasiado.' },
  { id: 'high', label: 'Alta calidad', text: 'Con los shaders BSL. Requiere una buena tarjeta gráfica.' },
];

/** La calidad gráfica en un clic. `busy`: con el juego abierto no se puede cambiar. */
export function QualityPanel({ busy }: { busy: boolean }) {
  const [quality, setQuality] = useState<Quality | null>(null);
  const [saving, setSaving] = useState<QualityLevel | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!busy)
      api
        .getQuality()
        .then(setQuality)
        .catch(() => {});
  }, [busy]);

  const choose = async (level: QualityLevel) => {
    setSaving(level);
    setError(null);
    try {
      setQuality(await api.setQuality(level));
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(null);
    }
  };

  let status = 'Ajusta de una vez la distancia de visión, las sombras, las partículas y los shaders.';
  if (busy) status = 'Cierra el juego para cambiar la calidad.';
  else if (quality && !quality.available) status = 'Abre el juego una vez para poder elegir la calidad.';
  else if (quality && !quality.level) status = 'Tienes una configuración propia. Al elegir una opción, se sustituirá.';

  return (
    <section className="panel px-6 py-5">
      <h2 className="font-display text-xl font-extrabold">Calidad gráfica</h2>
      <p role={error ? 'alert' : undefined} className={`text-[13px] mt-1 ${error ? 'text-rojo' : 'text-suave'}`}>
        {error ?? status}
      </p>
      <div role="group" aria-label="Calidad gráfica" className="grid grid-cols-3 gap-2.5 mt-3">
        {LEVELS.map((l) => {
          const chosen = quality?.level === l.id;
          return (
            <button
              key={l.id}
              aria-pressed={chosen}
              disabled={busy || saving !== null || !quality?.available}
              onClick={() => choose(l.id)}
              className={`px-3.5 py-2.5 rounded-xl border-2 text-left flex flex-col transition disabled:opacity-65 ${
                chosen ? 'bg-panel-2 border-oro' : 'bg-[#071127] border-linea enabled:hover:border-azul'
              }`}
            >
              <span className="flex items-center justify-between text-sm font-bold">
                {l.label}
                {chosen && !saving && <Check aria-hidden className="w-4.5 h-4.5 text-oro" />}
                {saving === l.id && <Loader2 className="w-4 h-4 animate-spin text-oro" />}
              </span>
              <span className={`text-[13px] leading-snug mt-0.5 ${chosen ? 'text-claro' : 'text-suave'}`}>{l.text}</span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
