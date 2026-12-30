import type { Moment } from '../lib/daytime';

/** Cubre el launcher mientras se instala una versión nueva, hasta que se ve la ventana de esta o se carga la interfaz nueva. */
export function Installing({ moment, inside }: { moment: Moment; inside: boolean }) {
  return (
    <div data-momento={moment} className="instalando" role="status">
      <div className="escenario">
        <img src="/img/fondos/globo.webp" alt="" className="vuelo" />
        <img src="/img/logo.webp" alt="CalvosCraft" className="letras" />
        <p>{inside ? 'Aplicando las novedades…' : 'Instalando la actualización…'}</p>
        {!inside && <small>El launcher se abrirá de nuevo automáticamente.</small>}
      </div>
    </div>
  );
}
