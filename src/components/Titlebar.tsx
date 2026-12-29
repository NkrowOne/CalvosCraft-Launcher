import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, X, Volume2, VolumeX } from 'lucide-react';

interface Props {
  musicEnabled: boolean;
  onToggleMusic: () => void;
}

const control = 'w-11 h-full flex items-center justify-center text-suave hover:text-white transition focus-visible:-outline-offset-3';

export function Titlebar({ musicEnabled, onToggleMusic }: Props) {
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const win = isTauri ? getCurrentWindow() : null;
  const music = musicEnabled ? 'Silenciar la música' : 'Activar la música';

  return (
    <header data-tauri-drag-region className="h-10 bg-[#050b1a] border-b border-[#1b3460] flex items-center justify-between shrink-0 z-50">
      <div data-tauri-drag-region className="flex items-center gap-2.5 pl-3.5">
        <img src="/img/app-icon-64.png" alt="" className="w-6 h-6 rounded-md pointer-events-none" />
        <span data-tauri-drag-region className="font-display font-extrabold text-sm">
          CalvosCraft
        </span>
      </div>

      <div className="flex items-stretch h-full">
        <button onClick={onToggleMusic} title={music} aria-label={music} className={`${control} hover:bg-panel`}>
          {musicEnabled ? <Volume2 className="w-4.5 h-4.5 text-oro" /> : <VolumeX className="w-4.5 h-4.5" />}
        </button>
        <span aria-hidden className="w-px my-2.5 mx-1 bg-[#1b3460]" />
        <button onClick={() => win?.minimize()} title="Minimizar" aria-label="Minimizar" className={`${control} hover:bg-panel`}>
          <Minus className="w-4 h-4" />
        </button>
        <button onClick={() => win?.toggleMaximize()} title="Maximizar" aria-label="Maximizar" className={`${control} hover:bg-panel`}>
          <Square className="w-3.5 h-3.5" />
        </button>
        <button onClick={() => win?.close()} title="Cerrar" aria-label="Cerrar" className={`${control} hover:bg-[#d5324f]`}>
          <X className="w-4.5 h-4.5" />
        </button>
      </div>
    </header>
  );
}
