import { useEffect, useRef, useState } from 'react';
import { landscape, type Moment } from '../lib/daytime';
import { calm } from '../lib/turn';
import { Wheel, WHEEL_BOX } from '../lib/noria';

const percent = (part: number, whole: number) => `${(part / whole) * 100}%`;
const PLACE = {
  left: percent(WHEEL_BOX.x, 1680),
  top: percent(WHEEL_BOX.y, 1050),
  width: percent(WHEEL_BOX.width, 1680),
  height: percent(WHEEL_BOX.height, 1050),
};

interface Props {
  moment: Moment;
  turning: boolean;
  onLoad: () => void;
}

/** La ciudad de la noria con la rueda girando. Si el equipo no puede dibujarla, la imagen con la rueda quieta. */
export function Ferris({ moment, turning, onLoad }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const wheel = useRef<Wheel | null>(null);
  const [drawn, setDrawn] = useState(true);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    try {
      wheel.current = new Wheel(element, moment);
    } catch {
      setDrawn(false);
      return;
    }
    const lost = () => setDrawn(false);
    element.addEventListener('webglcontextlost', lost);
    const size = new ResizeObserver(() => wheel.current?.resize(element.clientWidth));
    size.observe(element);
    return () => {
      element.removeEventListener('webglcontextlost', lost);
      size.disconnect();
      wheel.current?.dispose();
      wheel.current = null;
    };
  }, [moment]);

  useEffect(() => wheel.current?.turn(turning && !calm()), [turning, moment]);

  return (
    <>
      <img src={landscape('noria', moment, drawn ? 'sin-rueda' : 'ciudad')} alt="" onLoad={onLoad} onError={onLoad} />
      {drawn && (
        <div className="encaje">
          <div>
            <canvas ref={canvas} style={PLACE} />
          </div>
        </div>
      )}
    </>
  );
}
