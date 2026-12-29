import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, X, Volume2, VolumeX } from 'lucide-react';

interface Props {
  version: string;
  musicEnabled: boolean;
  onToggleMusic: () => void;
}

export function Titlebar({ version, musicEnabled, onToggleMusic }: Props) {
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const win = isTauri ? getCurrentWindow() : null;

  return (
    <header
      data-tauri-drag-region
      className="h-9 bg-[#0e0f12] border-b border-[#242730] flex items-center justify-between px-3 shrink-0 z-50"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5">
        <img
          src="/img/app-icon-64.png"
          alt="CalvosCraft"
          className="w-5 h-5 rounded-[3px] pointer-events-none shadow"
        />
        <span
          data-tauri-drag-region
          className="font-display font-bold text-xs tracking-wide uppercase text-[#e5e7eb]"
        >
          CalvosCraft Launcher
        </span>
        <span className="text-[10px] font-bold px-1.5 py-0.5 rounded-[2px] bg-[#1e2129] text-[#9ca3af] border border-[#2f3442]">
          v{version}
        </span>
      </div>

      <div className="flex items-center gap-1">
        <button
          onClick={onToggleMusic}
          title={musicEnabled ? 'Silenciar música del launcher' : 'Activar música del launcher'}
          className={`h-7 px-2 rounded-[3px] flex items-center gap-1.5 text-[11px] font-semibold transition cursor-pointer ${
            musicEnabled
              ? 'text-[#f5c542] hover:bg-[#1e2129]'
              : 'text-[#6b7280] hover:bg-[#1e2129] hover:text-[#d1d5db]'
          }`}
        >
          {musicEnabled ? (
            <>
              <Volume2 className="w-3.5 h-3.5" />
              <span className="flex items-end gap-[2px] h-2.5">
                <i className="w-[2px] h-full bg-[#f5c542] eq-bar" style={{ animationDelay: '0s' }} />
                <i className="w-[2px] h-full bg-[#f5c542] eq-bar" style={{ animationDelay: '0.25s' }} />
                <i className="w-[2px] h-full bg-[#f5c542] eq-bar" style={{ animationDelay: '0.45s' }} />
              </span>
            </>
          ) : (
            <VolumeX className="w-3.5 h-3.5" />
          )}
        </button>

        <div className="w-px h-4 bg-[#242730] mx-1" />

        <button
          onClick={() => win?.minimize()}
          title="Minimizar"
          className="w-8 h-7 rounded-[2px] flex items-center justify-center text-[#9ca3af] hover:bg-[#23262f] hover:text-white transition"
        >
          <Minus className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={() => win?.toggleMaximize()}
          title="Maximizar"
          className="w-8 h-7 rounded-[2px] flex items-center justify-center text-[#9ca3af] hover:bg-[#23262f] hover:text-white transition"
        >
          <Square className="w-3 h-3" />
        </button>
        <button
          onClick={() => win?.close()}
          title="Cerrar"
          className="w-8 h-7 rounded-[2px] flex items-center justify-center text-[#9ca3af] hover:bg-[#c83232] hover:text-white transition"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>
    </header>
  );
}
