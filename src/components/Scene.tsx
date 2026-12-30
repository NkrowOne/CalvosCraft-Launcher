import { useEffect, useState } from 'react';
import { useAway } from '../lib/away';
import { landscape, type Moment } from '../lib/daytime';
import { Ferris } from './Ferris';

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

/** El fondo de la portada. Al cambiar de paisaje, el nuevo aparece sobre el anterior, sin pasar por negro. */
export function Scene({ place, moment, animated, paused }: Props) {
  const view = `${place}-${moment}`;
  const [views, setViews] = useState([{ view, place, moment }]);
  if (views[views.length - 1].view !== view) setViews([...views.filter((v) => v.view !== view).slice(-1), { view, place, moment }]);
  return views.map((v) => (
    <Landscape
      key={v.view}
      place={v.place}
      moment={v.moment}
      animated={animated}
      paused={paused}
      onShown={() => setViews((all) => (all[all.length - 1].view === v.view ? all.slice(-1) : all))}
    />
  ));
}

/** Un paisaje, por capas: cielo, nubes, ciudad, haces de luz, motas y grano de película. */
function Landscape({ place, moment, animated, paused, onShown }: Props & { onShown: () => void }) {
  const away = useAway();
  const [loaded, setLoaded] = useState(false);
  const [shown, setShown] = useState(false);

  // Si se detuviera mientras aparece, la portada quedaría a oscuras
  useEffect(() => {
    if (!loaded) return;
    const timer = setTimeout(() => {
      setShown(true);
      onShown();
    }, 1000);
    return () => clearTimeout(timer);
  }, [loaded]);

  const still = (paused || away) && shown;
  const state = !loaded ? 'espera' : !animated ? 'fija' : still ? 'quieta' : '';
  const layer = (name: string) => landscape(place, moment, name);
  return (
    <div aria-hidden className={`escena ${place} ${moment} ${state}`}>
      <img src={layer('cielo')} alt="" />
      <img src={layer('nubes')} alt="" className="nubes" />
      <div className="camara">
        {place === 'ciudad' && (
          <span className="globo">
            <img src="/img/fondos/globo.webp" alt="" />
          </span>
        )}
        {place === 'noria' ? (
          <Ferris moment={moment} turning={animated && !paused && !away} onLoad={() => setLoaded(true)} />
        ) : (
          <img src={layer('ciudad')} alt="" onLoad={() => setLoaded(true)} onError={() => setLoaded(true)} />
        )}
        <img src={layer('haces-1')} alt="" className="haces" />
        <img src={layer('haces-2')} alt="" className="haces otros" />
      </div>
      <Motes />
      <div className="grano" />
      <div className="velo" />
    </div>
  );
}
