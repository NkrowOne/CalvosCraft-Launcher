import type { Moment } from '../lib/daytime';

/** Cubre el launcher mientras se instala una versión nueva, hasta que se ve la ventana de esta. */
export function Installing({ moment }: { moment: Moment }) {
  return (
    <div data-momento={moment} className="instalando" role="status">
      <div className="escenario">
        <img src="/img/fondos/globo.webp" alt="" className="vuelo" />
        <img src="/img/logo.webp" alt="CalvosCraft" className="letras" />
        <p>Instalando la actualización…</p>
        <small>El launcher se abrirá de nuevo automáticamente.</small>
      </div>
    </div>
  );
}
