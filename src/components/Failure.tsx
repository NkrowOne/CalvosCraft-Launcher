import { Component, type ReactNode } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { api } from '../lib/api';

/** Si la interfaz falla, vuelve la anterior. Si no hay otra, se explica en lugar de dejar la ventana vacía. */
export class Failure extends Component<{ children: ReactNode }, { failed: boolean; alone: boolean }> {
  state = { failed: false, alone: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch() {
    api
      .pageFailed()
      .catch(() => false)
      .then((changed) => {
        if (changed) return;
        this.setState({ alone: true });
        api.pageReady().then(api.pageDrawn).catch(() => {});
      });
  }

  render() {
    if (!this.state.failed) return this.props.children;
    if (!this.state.alone) return null;
    return (
      <div className="h-screen flex flex-col items-center justify-center gap-5 bg-noche text-texto text-center px-8" role="alert">
        <h1 className="font-display text-2xl font-extrabold">El launcher ha encontrado un error</h1>
        <p className="text-claro">Cárgalo de nuevo. Si el error se repite, cierra el launcher y vuelve a abrirlo.</p>
        <div className="flex gap-3">
          <button onClick={() => window.location.reload()} className="boton oro">
            Cargar de nuevo
          </button>
          <button onClick={() => getCurrentWindow().close()} className="boton">
            Cerrar
          </button>
        </div>
      </div>
    );
  }
}
