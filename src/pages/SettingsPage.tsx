import { useState } from 'react';
import { openPath } from '@tauri-apps/plugin-opener';
import {
  Cpu,
  Monitor,
  FolderOpen,
  Wrench,
  Terminal,
  Save,
  Check,
  Copy,
  Music,
  Volume2,
  VolumeX,
} from 'lucide-react';
import type { LauncherSettings, SystemInfo } from '../lib/types';

interface Props {
  settings: LauncherSettings;
  sysInfo: SystemInfo | null;
  logs: string[];
  onSave: (s: LauncherSettings) => Promise<void>;
  onRepairModpack: () => void;
}

const RESOLUTIONS = [
  { label: '1280 × 720', w: 1280, h: 720 },
  { label: '1600 × 900', w: 1600, h: 900 },
  { label: '1920 × 1080', w: 1920, h: 1080 },
  { label: '2560 × 1440', w: 2560, h: 1440 },
];

export function SettingsPage({
  settings,
  sysInfo,
  logs,
  onSave,
  onRepairModpack,
}: Props) {
  const [draft, setDraft] = useState<LauncherSettings>(settings);
  const [saved, setSaved] = useState(false);
  const [copiedLogs, setCopiedLogs] = useState(false);

  const maxRamMb = Math.min(16384, Math.max(4096, Math.floor((sysInfo?.total_ram_mb || 8192) * 0.75)));

  const handleSave = async () => {
    await onSave(draft);
    setSaved(true);
    setTimeout(() => setSaved(false), 2000);
  };

  const handleCopyLogs = async () => {
    try {
      await navigator.clipboard.writeText(logs.join('\n'));
      setCopiedLogs(true);
      setTimeout(() => setCopiedLogs(false), 2000);
    } catch {
      // ignore
    }
  };

  return (
    <div className="h-full overflow-y-auto p-7 space-y-5 bg-[#060d1f]">
      <div className="flex items-center justify-between border-b border-[#1c3561] pb-4">
        <div>
          <h1 className="font-display text-2xl font-extrabold text-white tracking-tight">
            Ajustes del Launcher
          </h1>
          <p className="text-xs text-[#8ea5cc] mt-0.5">
            Música de inicio, memoria RAM, pantalla, reparación del modpack y registro en directo.
          </p>
        </div>
        <button
          onClick={handleSave}
          className="btn-oro px-5 py-2.5 rounded-[3px] font-bold text-xs uppercase tracking-wide inline-flex items-center gap-2 cursor-pointer"
        >
          {saved ? <Check className="w-4 h-4" /> : <Save className="w-4 h-4" />}
          <span>{saved ? 'Guardado' : 'Guardar cambios'}</span>
        </button>
      </div>

      {/* Música de inicio del launcher */}
      <div className="mc-panel p-5 rounded-[3px] space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <Music className="w-4 h-4 text-[#f5c542]" />
            <div>
              <div className="text-sm font-bold text-white">Música de inicio del launcher</div>
              <div className="text-[11px] text-[#8ea5cc]">
                Suena al abrir el launcher (volumen recomendado: 80%). Puedes silenciarla cuando quieras.
              </div>
            </div>
          </div>

          <button
            onClick={() => setDraft({ ...draft, music_enabled: !draft.music_enabled })}
            className={`px-3.5 py-1.5 rounded-[3px] text-xs font-bold border inline-flex items-center gap-1.5 cursor-pointer transition ${
              draft.music_enabled
                ? 'bg-[#173623] border-[#4aa331] text-[#8be372]'
                : 'bg-[#102242] border-[#294980] text-[#8ea5cc]'
            }`}
          >
            {draft.music_enabled ? <Volume2 className="w-3.5 h-3.5" /> : <VolumeX className="w-3.5 h-3.5" />}
            <span>{draft.music_enabled ? 'Activada' : 'Silenciada'}</span>
          </button>
        </div>

        <div className="grid grid-cols-12 gap-5 items-center pt-1">
          <div className="col-span-7 space-y-1.5">
            <div className="flex justify-between text-xs font-bold">
              <span className="text-[#d1dff5]">Volumen de música</span>
              <span className="text-[#f5c542] tabular-nums">{draft.music_volume}%</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              step={5}
              disabled={!draft.music_enabled}
              value={draft.music_volume}
              onChange={(e) => setDraft({ ...draft, music_volume: Number(e.target.value) })}
              className="w-full accent-[#f5c542] cursor-pointer disabled:opacity-40"
            />
          </div>

          <div className="col-span-5 flex items-center justify-end">
            <label className="flex items-center gap-2 text-xs font-semibold text-[#d1dff5] cursor-pointer">
              <input
                type="checkbox"
                checked={draft.music_pause_on_game}
                onChange={(e) =>
                  setDraft({ ...draft, music_pause_on_game: e.target.checked })
                }
                className="accent-[#f5c542] w-3.5 h-3.5"
              />
              Pausar música al abrir Minecraft
            </label>
          </div>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-5">
        {/* RAM */}
        <div className="mc-panel p-5 rounded-[3px] space-y-3">
          <div className="flex items-center justify-between">
            <span className="text-sm font-bold text-white flex items-center gap-2">
              <Cpu className="w-4 h-4 text-[#f5c542]" /> Memoria RAM asignada
            </span>
            <span className="font-display text-lg font-extrabold text-[#6ceaff]">
              {(draft.ram_mb / 1024).toFixed(1)} GB
            </span>
          </div>
          <input
            type="range"
            min={2048}
            max={maxRamMb}
            step={512}
            value={draft.ram_mb}
            onChange={(e) => setDraft({ ...draft, ram_mb: Number(e.target.value) })}
            className="w-full accent-[#f5c542] cursor-pointer"
          />
          <div className="flex justify-between text-[11px] text-[#8ea5cc]">
            <span>2 GB</span>
            <span>
              Recomendado: {((sysInfo?.recommended_ram_mb || 4096) / 1024).toFixed(0)} GB (PC:{' '}
              {sysInfo ? `${Math.round(sysInfo.total_ram_mb / 1024)} GB` : '—'})
            </span>
            <span>{(maxRamMb / 1024).toFixed(0)} GB</span>
          </div>
        </div>

        {/* Display */}
        <div className="mc-panel p-5 rounded-[3px] space-y-3">
          <div className="text-sm font-bold text-white flex items-center gap-2">
            <Monitor className="w-4 h-4 text-[#6ceaff]" /> Ventana y arranque
          </div>
          <div className="flex flex-wrap gap-1.5">
            {RESOLUTIONS.map((r) => {
              const active = draft.width === r.w && draft.height === r.h;
              return (
                <button
                  key={r.label}
                  onClick={() => setDraft({ ...draft, width: r.w, height: r.h })}
                  className={`px-2.5 py-1.5 rounded-[3px] text-xs font-bold border cursor-pointer ${
                    active
                      ? 'bg-[#13294f] border-[#f5c542] text-[#f5c542]'
                      : 'bg-[#060d1f] border-[#24406f] text-[#8ea5cc] hover:text-white'
                  }`}
                >
                  {r.label}
                </button>
              );
            })}
          </div>
          <div className="flex flex-wrap gap-4 pt-1">
            <label className="flex items-center gap-2 text-xs text-[#d1dff5] cursor-pointer">
              <input
                type="checkbox"
                checked={draft.fullscreen}
                onChange={(e) => setDraft({ ...draft, fullscreen: e.target.checked })}
                className="accent-[#f5c542]"
              />
              Pantalla completa
            </label>
            <label className="flex items-center gap-2 text-xs text-[#d1dff5] cursor-pointer">
              <input
                type="checkbox"
                checked={draft.auto_connect}
                onChange={(e) => setDraft({ ...draft, auto_connect: e.target.checked })}
                className="accent-[#f5c542]"
              />
              Entrar directo a minecraft.calvos.gg
            </label>
          </div>
        </div>
      </div>

      {/* Maintenance & Folder */}
      <div className="mc-panel p-4 rounded-[3px] flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-0.5 min-w-0">
          <div className="text-sm font-bold text-white">Carpeta de instalación y mantenimiento</div>
          <div className="text-xs text-[#92a8cf] font-mono truncate">
            {sysInfo?.game_dir || 'Carpeta de CalvosCraft'}
          </div>
        </div>
        <div className="flex items-center gap-2.5">
          {sysInfo && (
            <button
              onClick={() => openPath(sysInfo.game_dir).catch(() => {})}
              className="btn-stone px-4 py-2 rounded-[3px] text-xs font-bold inline-flex items-center gap-2 cursor-pointer"
            >
              <FolderOpen className="w-4 h-4 text-[#f5c542]" />
              Abrir carpeta
            </button>
          )}
          <button
            onClick={onRepairModpack}
            className="btn-stone px-4 py-2 rounded-[3px] text-xs font-bold inline-flex items-center gap-2 cursor-pointer"
          >
            <Wrench className="w-4 h-4 text-[#5eb344]" />
            Reparar modpack
          </button>
        </div>
      </div>

      {/* Live Game Console */}
      <div className="mc-panel rounded-[3px] overflow-hidden">
        <div className="px-4 py-2.5 bg-[#0d1f3d] border-b border-[#24406f] flex items-center justify-between">
          <span className="text-xs font-bold text-[#d1d5db] flex items-center gap-2">
            <Terminal className="w-4 h-4 text-[#f5c542]" /> Registro de Minecraft ({logs.length} líneas)
          </span>
          <button
            onClick={handleCopyLogs}
            className="text-xs font-bold text-[#f5c542] hover:underline inline-flex items-center gap-1 cursor-pointer"
          >
            {copiedLogs ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
            {copiedLogs ? 'Copiado' : 'Copiar registro'}
          </button>
        </div>
        <pre className="p-4 h-40 overflow-y-auto text-[11px] leading-relaxed font-mono text-[#92a8cf] bg-[#050b1a] select-text">
          {logs.length === 0
            ? 'Aquí aparecerán los mensajes cuando abras CalvosCraft.'
            : logs.slice(-250).join('\n')}
        </pre>
      </div>
    </div>
  );
}
