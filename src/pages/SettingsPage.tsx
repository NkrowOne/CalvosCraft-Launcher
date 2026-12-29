import { useState } from 'react';
import { Check, ChevronDown, Copy, FolderOpen, Wrench } from 'lucide-react';
import { PageHeader, Switch } from '../components/ui';
import type { LauncherSettings, ModpackStatus, SystemInfo } from '../lib/types';

interface Props {
  settings: LauncherSettings;
  sysInfo: SystemInfo | null;
  modpack: ModpackStatus | null;
  logs: string[];
  busy: boolean;
  showLogs: boolean;
  onSave: (s: LauncherSettings) => void;
  onRepairModpack: () => void;
  onOpenGameFolder: () => void;
}

const RESOLUTIONS = [
  { w: 1280, h: 720 },
  { w: 1600, h: 900 },
  { w: 1920, h: 1080 },
  { w: 2560, h: 1440 },
];

const gb = (mb: number) => `${(mb / 1024).toLocaleString('es-ES', { maximumFractionDigits: 1 })} GB`;

export function SettingsPage({
  settings,
  sysInfo,
  modpack,
  logs,
  busy,
  showLogs,
  onSave,
  onRepairModpack,
  onOpenGameFolder,
}: Props) {
  const [copied, setCopied] = useState(false);
  const change = (part: Partial<LauncherSettings>) => onSave({ ...settings, ...part });

  const maxRam = Math.min(16384, Math.max(4096, Math.floor(((sysInfo?.total_ram_mb || 8192) * 0.75) / 512) * 512));
  const goodRam = sysInfo?.recommended_ram_mb || 4096;
  const resolution = `${settings.width}x${settings.height}`;

  const handleCopy = () =>
    navigator.clipboard.writeText(logs.join('\n')).then(
      () => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      },
      () => {},
    );

  return (
    <div className="escenario h-full overflow-y-auto">
      <div className="max-w-5xl mx-auto p-7 flex flex-col gap-5">
        <PageHeader title="Ajustes" text="Los cambios se guardan automáticamente." />

        <div className="grid grid-cols-2 gap-5 items-start">
          <section className="panel px-6 py-5">
            <h2 className="font-display text-xl font-extrabold mb-2">Juego</h2>
            <Switch label="Conexión automática al servidor" checked={settings.auto_connect} onChange={(v) => change({ auto_connect: v })} />
            <Switch label="Pantalla completa" checked={settings.fullscreen} onChange={(v) => change({ fullscreen: v })} />
            <label className={`flex items-center justify-between gap-6 py-2.5 text-sm font-bold ${settings.fullscreen ? 'opacity-70' : ''}`}>
              Resolución
              <select
                value={resolution}
                disabled={settings.fullscreen}
                onChange={(e) => {
                  const [width, height] = e.target.value.split('x').map(Number);
                  change({ width, height });
                }}
                className="campo !w-40 !min-h-10"
              >
                {!RESOLUTIONS.some((r) => `${r.w}x${r.h}` === resolution) && (
                  <option value={resolution}>
                    {settings.width} × {settings.height}
                  </option>
                )}
                {RESOLUTIONS.map((r) => (
                  <option key={r.w} value={`${r.w}x${r.h}`}>
                    {r.w} × {r.h}
                  </option>
                ))}
              </select>
            </label>
            <div className="pt-2.5 mt-2.5 border-t border-linea">
              <label htmlFor="ram" className="flex items-baseline justify-between text-sm font-bold">
                Memoria asignada
                <span className="font-display text-xl font-extrabold text-oro tabular-nums">{gb(settings.ram_mb)}</span>
              </label>
              <input
                id="ram"
                type="range"
                min={2048}
                max={maxRam}
                step={512}
                value={settings.ram_mb}
                onChange={(e) => change({ ram_mb: Number(e.target.value) })}
                className="deslizador"
              />
              <p className="text-[13px] text-suave flex items-center justify-between min-h-6">
                Recomendado: {gb(goodRam)}
                {settings.ram_mb !== goodRam && (
                  <button onClick={() => change({ ram_mb: goodRam })} className="font-bold text-cian hover:underline">
                    Restablecer
                  </button>
                )}
              </p>
            </div>
          </section>

          <div className="flex flex-col gap-5">
            <section className="panel px-6 py-5">
              <h2 className="font-display text-xl font-extrabold mb-2">Launcher</h2>
              <Switch label="Fondo animado" checked={settings.animated_background} onChange={(v) => change({ animated_background: v })} />
              <Switch label="Música" checked={settings.music_enabled} onChange={(v) => change({ music_enabled: v })} />
              <div className={settings.music_enabled ? '' : 'opacity-70'}>
                <label className="flex items-center justify-between gap-6 py-2.5 text-sm font-bold">
                  Volumen
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={5}
                    disabled={!settings.music_enabled}
                    value={settings.music_volume}
                    onChange={(e) => change({ music_volume: Number(e.target.value) })}
                    className="deslizador max-w-44"
                  />
                </label>
                <Switch label="Detener al iniciar el juego" checked={settings.music_pause_on_game} onChange={(v) => change({ music_pause_on_game: v })} />
              </div>
            </section>

            <section className="panel px-6 py-5">
              <h2 className="font-display text-xl font-extrabold">Mantenimiento</h2>
              <p className="text-[13px] text-suave mt-1 mb-4">La reparación descarga de nuevo los mods. Las partidas y los extras se conservan.</p>
              <div className="flex gap-2.5">
                <button onClick={onRepairModpack} disabled={busy} className="boton">
                  <Wrench className="w-4.5 h-4.5" /> Reparar
                </button>
                <button onClick={onOpenGameFolder} className="boton">
                  <FolderOpen className="w-4.5 h-4.5" /> Abrir carpeta
                </button>
              </div>
            </section>
          </div>
        </div>

        <details open={showLogs} className="panel group">
          <summary className="flex items-center justify-between gap-4 px-6 py-4 cursor-pointer list-none text-sm font-bold rounded-[14px]">
            Registro del juego
            <ChevronDown className="w-5 h-5 text-suave transition-transform group-open:rotate-180" />
          </summary>
          <div className="px-6 pb-6">
            <pre className="h-52 p-4 overflow-auto rounded-xl bg-[#050b1a] border border-linea text-[13px] leading-relaxed font-mono text-suave select-text">
              {logs.length === 0 ? 'Los mensajes aparecerán al iniciar el juego.' : logs.slice(-250).join('\n')}
            </pre>
            <button onClick={handleCopy} disabled={logs.length === 0} className="boton menor mt-3">
              {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
              {copied ? 'Copiado' : 'Copiar registro'}
            </button>
          </div>
        </details>

        <p className="text-[13px] text-claro text-center select-text">
          Launcher {sysInfo?.launcher_version || '1.0.0'} · Modpack {modpack?.installed_version || 'sin instalar'} · Minecraft {modpack?.minecraft || '26.3'} · Fabric{' '}
          {modpack?.fabric_loader || '0.20.1'} · Alojado por Nubimio.com
        </p>
      </div>
    </div>
  );
}
