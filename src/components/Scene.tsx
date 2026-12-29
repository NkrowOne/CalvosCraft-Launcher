import { useEffect, useState } from 'react';
import { useAway } from '../lib/away';
import { landscape, type Moment } from '../lib/daytime';

export type Place = 'ciudad' | 'parcelas' | 'calvos' | 'noria';

/** Motas en el aire: dónde está cada una, su tamaño, lo que tarda y por qué punto del recorrido empieza. */
const MOTES = Array.from({ length: 26 }, (_, i) => ({
  left: `${(i * 37 + 9) % 100}%`,
  top: `${20 + ((i * 53) % 75)}%`,
  width: `${3 + ((i * 7) % 4)}px`,
  '--viaje': `${(i % 2 ? 1 : -1) * (18 + ((i * 11) % 34))}px`,
  animationDuration: `${11 + ((i * 5) % 9)}s`,
  animationDelay: `${-((i * 17) % 20)}s`,
}));

export function Motes() {
  return (
    <div className="motas">
      {MOTES.map((style, i) => (
        <i key={i} style={style as React.CSSProperties} />
      ))}
    </div>
  );
}

interface Props {
  place: Place;
  moment: Moment;
  animated: boolean;
  paused: boolean;
}

/** El fondo de la portada, por capas: cielo, nubes, ciudad, haces de luz, motas y grano de película. */
export function Scene({ place, moment, animated, paused }: Props) {
  const away = useAway();
  const [shown, setShown] = useState<string | null>(null);

  const view = `${place}-${moment}`;

  // Si se detuviera mientras aparece, la portada quedaría a oscuras
  useEffect(() => {
    const timer = setTimeout(() => setShown(view), 2000);
    return () => clearTimeout(timer);
  }, [view]);

  const still = (paused || away) && shown === view;
  const state = !animated ? 'fija' : still ? 'quieta' : '';
  const layer = (name: string) => landscape(place, moment, name);
  return (
    <div key={view} aria-hidden className={`escena ${place} ${moment} ${state}`}>
      <img src={layer('cielo')} alt="" />
      <img src={layer('nubes')} alt="" className="nubes" />
      <div className="camara">
        {place === 'ciudad' && <img src="/img/fondos/globo.webp" alt="" className="globo" />}
        <img src={layer('ciudad')} alt="" />
        <img src={layer('haces-1')} alt="" className="haces" />
        <img src={layer('haces-2')} alt="" className="haces otros" />
      </div>
      <Motes />
      <div className="grano" />
      <div className="velo" />
    </div>
  );
}
