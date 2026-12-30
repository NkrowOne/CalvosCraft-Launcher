import { useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { Check, ChevronDown, Copy, ExternalLink, FolderOpen, Loader2, RefreshCw, ShieldAlert, Wrench } from 'lucide-react';
import { NubimioLogo } from '../components/NubimioLogo';
import { QualityPanel } from '../components/QualityPanel';
import { CopyAddress, PageHeader, Switch } from '../components/ui';
import type { HostsIssue, LauncherSettings, ModpackStatus, SystemInfo, UpdateChannel, UpdateCheck } from '../lib/types';

interface Props {
  settings: LauncherSettings;
  sysInfo: SystemInfo | null;
  modpack: ModpackStatus | null;
  logs: string[];
  busy: boolean;
  showLogs: boolean;
  hostsIssue: HostsIssue | null;
  hostsError: string | null;
  fixingHosts: boolean;
  updateCheck: UpdateCheck;
  /** La versión nueva que se ha encontrado */
  updateVersion: string | null;
  updateReady: boolean;
  onSave: (s: LauncherSettings) => void;
  onChangeChannel: (c: UpdateChannel) => void;
  onCheckUpdates: () => void;
  onRepairModpack: () => void;
  onRepairHosts: () => void;
  onOpenGameFolder: () => void;
}

const RESOLUTIONS = [
  { w: 1280, h: 720 },
  { w: 1600, h: 900 },
  { w: 1920, h: 1080 },
  { w: 2560, h: 1440 },
];

const gb = (mb: number) => `${(mb / 1024).toLocaleString('es-ES', { maximumFractionDigits: 1 })} GB`;

const NUBIMIO = 'https://www.nubimio.com';

const CHANNELS: { id: UpdateChannel; label: string; text: string }[] = [
  { id: 'stable', label: 'Estable', text: 'Versiones probadas y recomendadas.' },
  { id: 'beta', label: 'Beta', text: 'Novedades anticipadas. Puede contener errores.' },
];

export function SettingsPage({
  settings,
  sysInfo,
  modpack,
  logs,
  busy,
  showLogs,
  hostsIssue,
  hostsError,
  fixingHosts,
  updateCheck,
  updateVersion,
  updateReady,
  onSave,
  onChangeChannel,
  onCheckUpdates,
  onRepairModpack,
  onRepairHosts,
  onOpenGameFolder,
}: Props) {
  const [copied, setCopied] = useState(false);
  const [failedAddress, setFailedAddress] = useState<string | null>(null);
  const logBox = useRef<HTMLPreElement>(null);
  const hasLogs = logs.length > 0;

  // Lo último que ha escrito el juego está al final
  const showLastLines = () => {
    if (logBox.current) logBox.current.scrollTop = logBox.current.scrollHeight;
  };
  useEffect(showLastLines, [hasLogs]);

  /** También salta al entrar en la página con el registro ya abierto */
  const handleToggleLogs = (e: React.ToggleEvent<HTMLDetailsElement>) => {
    if (!e.currentTarget.open) return;
    showLastLines();
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    e.currentTarget.scrollIntoView({ behavior: still ? 'auto' : 'smooth', block: 'center' });
  };
  const change = (part: Partial<LauncherSettings>) => onSave({ ...settings, ...part });

  const maxRam = Math.min(16384, Math.max(4096, Math.floor(((sysInfo?.total_ram_mb || 8192) * 0.75) / 512) * 512));
  const goodRam = sysInfo?.recommended_ram_mb || 4096;
  const resolution = `${settings.width}x${settings.height}`;

  const beta = sysInfo?.launcher_version.includes('-beta') ?? false;
  let updateText = `Tienes la versión ${sysInfo?.launcher_version || '…'}.`;
  if (updateCheck === 'checking') updateText = 'Buscando actualizaciones…';
  else if (updateCheck === 'failed') updateText = 'No se han podido comprobar las actualizaciones. Inténtalo de nuevo.';
  else if (updateVersion) updateText = updateReady ? `La versión ${updateVersion} está lista para instalarse.` : `Descargando la versión ${updateVersion}…`;
  else if (beta && settings.update_channel === 'stable') updateText = 'Conservarás la versión beta actual hasta que se publique la próxima estable.';
  else if (updateCheck === 'latest') updateText = `Tienes la última versión: ${sysInfo?.launcher_version || '…'}.`;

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

        <QualityPanel busy={busy} />

        <div className="grid grid-cols-2 gap-5">
          <div className="flex flex-col gap-5">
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

            <section className="panel px-6 py-5 flex-1">
              <h2 className="font-display text-xl font-extrabold">Mantenimiento</h2>
              <p className="text-[13px] text-suave mt-1 mb-4">La reparación descarga de nuevo los mods y abre el juego. Las partidas y los extras se conservan.</p>
              <div className="flex flex-wrap gap-2.5">
                <button onClick={onRepairModpack} disabled={busy} className="boton">
                  <Wrench className="w-4.5 h-4.5" /> Reparar y jugar
                </button>
                <button onClick={onOpenGameFolder} className="boton">
                  <FolderOpen className="w-4.5 h-4.5" /> Abrir carpeta
                </button>
                {hostsIssue && (
                  <button onClick={onRepairHosts} disabled={fixingHosts} className="boton oro">
                    {fixingHosts ? <Loader2 className="w-4.5 h-4.5 animate-spin" /> : <ShieldAlert className="w-4.5 h-4.5" />}
                    {fixingHosts ? 'Corrigiendo…' : 'Corregir archivo hosts'}
                  </button>
                )}
              </div>
              {hostsIssue && (
                <p className="text-[13px] text-[#ffb4be] mt-3">
                  {hostsError ?? `El archivo hosts de tu sistema desvía ${hostsIssue.domains.join(', ')}, e impide iniciar sesión.`}
                </p>
              )}
            </section>
          </div>

          <div className="flex flex-col gap-5">
            <section className="panel px-6 py-5">
              <h2 className="font-display text-xl font-extrabold mb-2">Launcher</h2>
              <Switch label="Volver a abrir al salir del juego" checked={settings.reopen_after_game} onChange={(v) => change({ reopen_after_game: v })} />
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
              </div>
            </section>

            <section className="panel px-6 py-5 flex-1 flex flex-col">
              <h2 className="font-display text-xl font-extrabold">Actualizaciones</h2>
              <div role="group" aria-label="Canal de actualizaciones" className="grid grid-cols-2 gap-2.5 mt-3 flex-1">
                {CHANNELS.map((c) => {
                  const active = settings.update_channel === c.id;
                  return (
                    <button
                      key={c.id}
                      aria-pressed={active}
                      onClick={() => onChangeChannel(c.id)}
                      className={`px-3.5 py-2.5 rounded-xl border-2 text-left flex flex-col transition ${
                        active ? 'border-oro bg-panel-2' : 'border-linea bg-[#071127] hover:border-azul'
                      }`}
                    >
                      <span className="flex items-center justify-between text-sm font-bold">
                        {c.label}
                        {active && <Check aria-hidden className="w-4.5 h-4.5 text-oro" />}
                      </span>
                      <span className={`text-[13px] leading-snug mt-0.5 ${active ? 'text-claro' : 'text-suave'}`}>{c.text}</span>
                    </button>
                  );
                })}
              </div>
              <div className="flex items-center justify-between gap-4 pt-4">
                <p className="text-[13px] text-suave" role="status">
                  {updateText}
                </p>
                <button
                  onClick={onCheckUpdates}
                  disabled={updateCheck === 'checking' || (updateVersion !== null && !updateReady && updateCheck !== 'failed')}
                  className="boton shrink-0"
                >
                  {updateCheck === 'checking' ? <Loader2 className="w-4.5 h-4.5 animate-spin" /> : <RefreshCw className="w-4.5 h-4.5" />} Buscar
                </button>
              </div>
            </section>
          </div>
        </div>

        <details open={showLogs} onToggle={handleToggleLogs} className="panel group">
          <summary className="flex items-center justify-between gap-4 px-6 py-4 cursor-pointer list-none text-sm font-bold rounded-[14px]">
            Registro del juego
            <ChevronDown className="w-5 h-5 text-suave transition-transform group-open:rotate-180" />
          </summary>
          <div className="px-6 pb-6">
            <pre ref={logBox} className="h-52 p-4 overflow-auto rounded-xl bg-[#050b1a] border border-linea text-[13px] leading-relaxed font-mono text-suave select-text">
              {logs.length === 0 ? 'Los mensajes aparecerán al iniciar el juego.' : logs.slice(-250).join('\n')}
            </pre>
            <button onClick={handleCopy} disabled={logs.length === 0} className="boton menor mt-3">
              {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
              {copied ? 'Copiado' : 'Copiar registro'}
            </button>
          </div>
        </details>

        <footer className="panel px-6 py-5 flex items-center justify-between gap-8">
          <div className="min-w-0">
            <p className="text-[13px] font-bold text-suave">Desarrollado y alojado por</p>
            <button
              onClick={() => openUrl(NUBIMIO).catch(() => setFailedAddress(NUBIMIO))}
              title="Abrir nubimio.com"
              aria-label="Nubimio: abrir nubimio.com"
              className="group mt-2.5 flex items-center gap-3 rounded-md"
            >
              <NubimioLogo className="h-7 w-auto" />
              <ExternalLink aria-hidden className="w-4 h-4 text-suave transition group-hover:text-white" />
            </button>
          </div>
          <dl className="grid grid-cols-[auto_auto] gap-x-4 gap-y-0.5 text-[13px] select-text shrink-0">
            {[
              ['Launcher', sysInfo?.launcher_version || '…'],
              ['Modpack', modpack?.installed_version || 'Sin instalar'],
              ['Minecraft', modpack?.minecraft || '26.3'],
              ['Fabric', modpack?.fabric_loader || '0.20.1'],
            ].map(([name, version]) => (
              <div key={name} className="contents">
                <dt className="text-suave">{name}</dt>
                <dd className="font-bold tabular-nums text-right">{version}</dd>
              </div>
            ))}
          </dl>
        </footer>
      </div>

      {failedAddress && (
        <CopyAddress
          title="No se ha podido abrir la página"
          text="Copia la dirección y pégala en tu navegador."
          address={failedAddress}
          onClose={() => setFailedAddress(null)}
        />
      )}
    </div>
  );
}
