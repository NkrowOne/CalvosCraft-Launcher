import { useEffect, useState } from 'react';

export type Place = 'ciudad' | 'parcelas' | 'calvos' | 'noche';

/** Motas en el aire: dónde está cada una, su tamaño, lo que tarda y por qué punto del recorrido empieza. */
const MOTES = Array.from({ length: 26 }, (_, i) => ({
  left: `${(i * 37 + 9) % 100}%`,
  top: `${20 + ((i * 53) % 75)}%`,
  width: `${3 + ((i * 7) % 4)}px`,
  '--viaje': `${(i % 2 ? 1 : -1) * (18 + ((i * 11) % 34))}px`,
  animationDuration: `${11 + ((i * 5) % 9)}s`,
  animationDelay: `${-((i * 17) % 20)}s`,
}));

/** El fondo de la portada, por capas: cielo, nubes, ciudad, haces de luz, motas y grano de película. */
export function Scene({ place, animated, paused }: { place: Place; animated: boolean; paused: boolean }) {
  const [away, setAway] = useState(false);
  const [shown, setShown] = useState<Place | null>(null);

  // En segundo plano no se anima, para no gastar mientras se juega o se usa otro programa
  useEffect(() => {
    const check = () => setAway(document.hidden || !document.hasFocus());
    window.addEventListener('focus', check);
    window.addEventListener('blur', check);
    document.addEventListener('visibilitychange', check);
    return () => {
      window.removeEventListener('focus', check);
      window.removeEventListener('blur', check);
      document.removeEventListener('visibilitychange', check);
    };
  }, []);

  // Si se detuviera mientras aparece, la portada quedaría a oscuras
  useEffect(() => {
    const timer = setTimeout(() => setShown(place), 2000);
    return () => clearTimeout(timer);
  }, [place]);

  const still = (paused || away) && shown === place;
  const state = !animated ? 'fija' : still ? 'quieta' : '';
  const layer = (name: string) => `/img/fondos/${place}-${name}.webp`;
  return (
    <div key={place} aria-hidden className={`escena ${place} ${state}`}>
      <img src={layer('cielo')} alt="" />
      <img src={layer('nubes')} alt="" className="nubes" />
      <div className="camara">
        {place === 'ciudad' && <img src="/img/fondos/globo.webp" alt="" className="globo" />}
        <img src={layer('ciudad')} alt="" />
        <img src={layer('haces-1')} alt="" className="haces" />
        <img src={layer('haces-2')} alt="" className="haces otros" />
      </div>
      <div className="motas">
        {MOTES.map((style, i) => (
          <i key={i} style={style as React.CSSProperties} />
        ))}
      </div>
      <div className="grano" />
      <div className="velo" />
    </div>
  );
}
