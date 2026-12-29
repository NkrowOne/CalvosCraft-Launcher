import { useState } from 'react';
import {
  Play,
  RefreshCw,
  AlertCircle,
  Sparkles,
  DownloadCloud,
  ChevronRight,
  Compass,
  Mic,
  Gift,
  FolderOpen,
} from 'lucide-react';
import type {
  LaunchProgress,
  LauncherSettings,
  ModpackStatus,
  NavTab,
  PublicAccount,
  ServerStatus,
} from '../lib/types';

interface Props {
  account: PublicAccount | null;
  server: ServerStatus | null;
  modpack: ModpackStatus | null;
  settings: LauncherSettings | null;
  activeShader: string | null;
  launching: boolean;
  gameRunning: boolean;
  progress: LaunchProgress | null;
  error: string | null;
  onLaunch: (forceRepair?: boolean) => void;
  onNavigate: (tab: NavTab) => void;
  onToggleAutoConnect: () => void;
  onOpenGameFolder: () => void;
}

/** Auténtico medidor de señal de 5 barras de Minecraft multijugador */
function MinecraftSignalBars({ online, pingMs }: { online: boolean; pingMs: number }) {
  const activeBars = !online ? 0 : pingMs < 60 ? 5 : pingMs < 120 ? 4 : pingMs < 200 ? 3 : 2;
  return (
    <div
      className="flex items-end gap-[2px] h-3.5 relative"
      title={online ? `${pingMs} ms` : 'Sin conexión'}
    >
      {[20, 40, 60, 80, 100].map((h, idx) => (
        <span
          key={h}
          style={{ height: `${h}%` }}
          className={`w-[3px] block ${idx < activeBars ? 'bg-[#55ff55]' : 'bg-[#2a426e]'}`}
        />
      ))}
      {!online && (
        <span className="absolute -inset-y-1 inset-x-0 flex items-center justify-center text-xs font-extrabold text-[#ff5555]">
          ×
        </span>
      )}
    </div>
  );
}

const SUN_MOTES = [
  { left: '12%', top: '34%', size: 4, dur: '8s', delay: '0s' },
  { left: '25%', top: '22%', size: 3, dur: '11s', delay: '1.4s' },
  { left: '48%', top: '44%', size: 4, dur: '9.5s', delay: '0.7s' },
  { left: '68%', top: '28%', size: 3, dur: '10s', delay: '2.1s' },
  { left: '84%', top: '38%', size: 4, dur: '8.5s', delay: '2.9s' },
];

const HIGHLIGHTS = [
  {
    id: 'ciudad',
    image: '/img/hero-calvoscraft.png',
    thumb: '/img/01-la-plaza.webp',
    tag: 'CIUDAD Y PARCELAS',
    title: 'La Plaza de CalvosCraft',
    desc: 'Tu primera parcela pequeña es gratis. Sube hasta 3 parcelas con amigos.',
    icon: Compass,
  },
  {
    id: 'noria',
    image: '/img/03-la-noria.webp',
    thumb: '/img/03-la-noria.webp',
    tag: 'EVENTOS Y PREMIOS',
    title: 'La Noria y Calvomática',
    desc: 'Regalo diario de Ivy, gorros exclusivos, auras y premio gordo asegurado.',
    icon: Gift,
  },
  {
    id: 'noche',
    image: '/img/07-la-ciudad-de-noche.webp',
    thumb: '/img/07-la-ciudad-de-noche.webp',
    tag: 'VOZ Y SUPERVIVENCIA',
    title: 'Voz por cercanía y PvP',
    desc: 'Habla con la tecla X, gestos con B y aventura salvaje fuera de la ciudad.',
    icon: Mic,
  },
];

export function PlayPage({
  account,
  server,
  modpack,
  settings,
  activeShader,
  launching,
  gameRunning,
  progress,
  error,
  onLaunch,
  onNavigate,
  onToggleAutoConnect,
  onOpenGameFolder,
}: Props) {
  const [heroSrc, setHeroSrc] = useState('/img/hero-calvoscraft.png');

  return (
    <div className="h-full flex flex-col bg-[#060d1f] overflow-hidden">
      {/* Main Stage above Mojang Play Dock */}
      <div className="flex-1 min-h-0 flex flex-col overflow-hidden">
        {/* Panoramic Sunlit Hero Artwork */}
        <div className="relative h-[365px] shrink-0 overflow-hidden border-b border-[#1c3561]">
          <img
            src={heroSrc}
            alt="CalvosCraft"
            className="w-full h-full object-cover object-center animate-hero-life transition-opacity duration-500"
          />

          {/* CalvosCraft midnight-blue atmospheric vignette */}
          <div className="absolute inset-0 bg-gradient-to-b from-[#050b1a]/55 via-transparent to-[#060d1f]" />

          {/* Sunlit floating dust motes */}
          <div className="absolute inset-0 pointer-events-none overflow-hidden">
            {SUN_MOTES.map((m, i) => (
              <span
                key={i}
                className="sun-mote absolute rounded-[1px] bg-[#fff4c2] shadow-[0_0_8px_#ffd86b]"
                style={
                  {
                    left: m.left,
                    top: m.top,
                    width: m.size,
                    height: m.size,
                    '--dur': m.dur,
                    '--delay': m.delay,
                  } as React.CSSProperties
                }
              />
            ))}
          </div>

          {/* Top Bar Overlay: Version Plate + Authentic Minecraft Server Row */}
          <div className="absolute top-4 inset-x-6 flex items-start justify-between gap-4 z-10">
            <div className="flex flex-col gap-2">
              <div className="inline-flex items-center gap-2.5 px-3 py-1.5 bg-[#07142b]/88 backdrop-blur-sm border border-[#2d5291] rounded-[3px] shadow-lg">
                <span className="text-[11px] font-extrabold tracking-widest uppercase text-[#f5c542]">
                  JAVA {modpack?.minecraft || '26.3'}
                </span>
                <span className="w-px h-3 bg-[#2d5291]" />
                <span className="text-[11px] font-bold text-[#6ceaff]">
                  Fabric {modpack?.fabric_loader || '0.20.1'}
                </span>
              </div>

              {modpack?.update_available && (
                <div className="inline-flex items-center gap-1.5 px-3 py-1 bg-[#f5c542] text-[#211502] rounded-[3px] text-[11px] font-extrabold shadow-lg">
                  <DownloadCloud className="w-3.5 h-3.5" />
                  <span>Actualización v{modpack.latest_version} lista al jugar</span>
                </div>
              )}
            </div>

            {/* Authentic Minecraft Server Plate (CalvosCraft + 5-bar ping + player heads) */}
            <div
              title="minecraft.calvos.gg"
              className="bg-[#07142b]/90 backdrop-blur-sm border-2 border-[#325b9e] rounded-[3px] px-3.5 py-2 shadow-2xl flex items-center gap-3"
            >
              <img
                src="/img/app-icon-64.png"
                alt="CalvosCraft"
                className="w-9 h-9 rounded-[2px] border border-[#f5c542]/50 shrink-0"
              />
              <div className="min-w-0">
                <div className="flex items-center gap-2.5">
                  <span className="font-display font-extrabold text-sm text-white tracking-tight">
                    CalvosCraft
                  </span>
                  <MinecraftSignalBars
                    online={Boolean(server?.online)}
                    pingMs={server?.ping_ms || 0}
                  />
                  <span className="text-xs font-extrabold text-[#f5c542] tabular-nums">
                    {server ? `${server.players_online}/${server.players_max}` : '—'}
                  </span>
                </div>

                <div className="flex items-center gap-2 mt-1">
                  {server?.sample_players && server.sample_players.length > 0 ? (
                    <>
                      <div className="flex -space-x-1">
                        {server.sample_players.slice(0, 5).map((nick) => (
                          <img
                            key={nick}
                            src={`https://mc-heads.net/avatar/${encodeURIComponent(nick)}/24`}
                            alt={nick}
                            title={nick}
                            onError={(e) => {
                              (e.currentTarget as HTMLImageElement).src = '/img/app-icon-64.png';
                            }}
                            className="w-4 h-4 rounded-[2px] border border-[#07142b]"
                            style={{ imageRendering: 'pixelated' }}
                          />
                        ))}
                      </div>
                      <span className="text-[11px] text-[#b9cbe8] truncate max-w-[160px]">
                        {server.sample_players.join(', ')}
                      </span>
                    </>
                  ) : (
                    <span className="text-[11px] text-[#8ea5cc]">
                      {server?.online ? `Latencia ${server.ping_ms} ms` : 'Comprobando servidor...'}
                    </span>
                  )}
                </div>
              </div>
            </div>
          </div>

          {/* Bottom Caption inside Panorama */}
          <div className="absolute bottom-4 left-6 right-6 flex items-end justify-between z-10">
            <div>
              <div className="text-[11px] font-extrabold uppercase tracking-[0.18em] text-[#f5c542] drop-shadow-[0_2px_4px_rgba(0,0,0,0.95)]">
                Servidor Oficial · Calvos Inc.
              </div>
              <p className="text-sm font-semibold text-white/95 drop-shadow-[0_2px_8px_rgba(0,0,0,0.95)]">
                Modpack oficial con voz por cercanía, mapa, Sodium e Iris Shaders actualizado automáticamente.
              </p>
            </div>
            {heroSrc !== '/img/hero-calvoscraft.png' && (
              <button
                onClick={() => setHeroSrc('/img/hero-calvoscraft.png')}
                className="px-2.5 py-1 rounded-[2px] bg-[#07142b]/85 border border-[#325b9e] text-[11px] font-bold text-[#f5c542] hover:bg-[#0d2247] cursor-pointer"
              >
                Volver a portada
              </button>
            )}
          </div>
        </div>

        {/* Lower World Showcase Strip */}
        <div className="flex-1 min-h-0 px-6 py-4 flex flex-col justify-center gap-2.5 bg-gradient-to-b from-[#060d1f] to-[#081329]">
          {error && (
            <div className="p-2.5 bg-[#2e101c] border border-[#e13b66] rounded-[3px] text-rose-100 text-xs flex items-center gap-2">
              <AlertCircle className="w-4 h-4 text-[#ff6b8a] shrink-0" />
              <span className="truncate">{error}</span>
            </div>
          )}

          <div className="flex items-center justify-between">
            <span className="text-[11px] font-extrabold uppercase tracking-[0.16em] text-[#6ceaff]">
              Explora CalvosCraft
            </span>
            <span className="text-[11px] text-[#7f97bf]">
              Pulsa una postal para verla en grande · Tecla K para sombras, X para hablar
            </span>
          </div>

          <div className="grid grid-cols-3 gap-4 flex-1 min-h-0 max-h-[168px]">
            {HIGHLIGHTS.map((card) => {
              const Icon = card.icon;
              const selected = heroSrc === card.image;
              return (
                <button
                  key={card.id}
                  onClick={() => setHeroSrc(card.image)}
                  className={`group relative rounded-[3px] overflow-hidden border text-left transition cursor-pointer flex flex-col justify-end p-3 ${
                    selected
                      ? 'border-[#f5c542] shadow-[0_0_0_1px_#f5c542]'
                      : 'border-[#24406f] hover:border-[#3f96e8]'
                  }`}
                >
                  <img
                    src={card.thumb}
                    alt={card.title}
                    className="absolute inset-0 w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                  />
                  <div className="absolute inset-0 bg-gradient-to-t from-[#050b1a] via-[#050b1a]/65 to-transparent" />
                  <div className="relative z-10">
                    <div className="inline-flex items-center gap-1 text-[10px] font-extrabold tracking-wider uppercase text-[#f5c542]">
                      <Icon className="w-3 h-3" />
                      <span>{card.tag}</span>
                    </div>
                    <div className="font-display font-bold text-sm text-white leading-tight mt-0.5">
                      {card.title}
                    </div>
                    <div className="text-[11px] text-[#c7d7f0] line-clamp-2 mt-0.5 leading-snug">
                      {card.desc}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Launch Progress Strip */}
      {launching && progress && (
        <div className="bg-[#0a1830] border-t border-[#24406f] px-6 py-2 shrink-0">
          <div className="flex justify-between text-xs font-bold mb-1">
            <span className="text-[#6ceaff]">{progress.message}</span>
            <span className="text-[#9bb0d4] tabular-nums">{Math.round(progress.percent * 100)}%</span>
          </div>
          <div className="h-2 bg-[#050b1a] border border-[#24406f] overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-[#3f96e8] via-[#6ceaff] to-[#f5c542] transition-all duration-200"
              style={{ width: `${Math.max(4, Math.min(100, progress.percent * 100))}%` }}
            />
          </div>
        </div>
      )}

      {/* Iconic Mojang-Style Bottom Play Dock in CalvosCraft Midnight Blue */}
      <div className="h-20 bg-[#071226] border-t border-[#1e3969] px-6 flex items-center justify-between gap-4 shrink-0 relative z-20">
        {/* Left: Active Modpack & Shader + Quick Game Folder Button */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={() => onNavigate('addons')}
            className="flex items-center gap-3 px-3 py-1.5 rounded-[3px] hover:bg-[#102447] border border-transparent hover:border-[#2d5291] transition text-left cursor-pointer max-w-[235px]"
          >
            <img
              src="/img/app-icon-64.png"
              alt="Modpack"
              className="w-10 h-10 rounded-[3px] border border-[#2d5291] shrink-0"
            />
            <div className="min-w-0">
              <div className="text-xs font-extrabold text-white flex items-center gap-1.5">
                <span>Modpack v{modpack?.installed_version || modpack?.latest_version || '1.0.0'}</span>
                <ChevronRight className="w-3.5 h-3.5 text-[#6ceaff]" />
              </div>
              <div className="text-[11px] text-[#8ea5cc] truncate flex items-center gap-1 mt-0.5">
                <Sparkles className="w-3 h-3 text-[#f5c542] shrink-0" />
                <span className="truncate">
                  {activeShader ? activeShader.replace(/\.zip$/i, '') : 'Sin shaders activos'}
                </span>
              </div>
            </div>
          </button>

          <button
            onClick={onOpenGameFolder}
            title="Abrir carpeta de archivos del juego"
            className="p-2.5 rounded-[3px] bg-[#0c1d3a] hover:bg-[#13294f] border border-[#24406f] hover:border-[#f5c542] text-[#f5c542] transition cursor-pointer shrink-0"
          >
            <FolderOpen className="w-4 h-4" />
          </button>
        </div>

        {/* Center: Signature Protruding Mojang Emerald JUGAR Button */}
        <div className="-mt-6">
          {account ? (
            <button
              onClick={() => onLaunch(false)}
              disabled={launching || gameRunning}
              className="btn-mojang px-14 py-3.5 rounded-[3px] font-display font-extrabold text-2xl tracking-[0.08em] uppercase flex items-center gap-3 cursor-pointer"
            >
              {launching ? (
                <>
                  <RefreshCw className="w-6 h-6 animate-spin" />
                  <span>PREPARANDO</span>
                </>
              ) : gameRunning ? (
                <>
                  <Play className="w-6 h-6 fill-current" />
                  <span>JUGANDO</span>
                </>
              ) : (
                <>
                  <Play className="w-6 h-6 fill-current" />
                  <span>JUGAR</span>
                </>
              )}
            </button>
          ) : (
            <button
              onClick={() => onNavigate('accounts')}
              className="btn-oro px-10 py-3.5 rounded-[3px] font-display font-extrabold text-xl tracking-wide uppercase cursor-pointer"
            >
              INICIAR SESIÓN
            </button>
          )}
        </div>

        {/* Right: Direct Join & RAM quick control */}
        <div className="flex flex-col items-end gap-1 min-w-[235px]">
          <label className="flex items-center gap-2 text-xs font-semibold text-[#dce6f7] cursor-pointer">
            <input
              type="checkbox"
              checked={settings?.auto_connect ?? true}
              onChange={onToggleAutoConnect}
              className="accent-[#f5c542] w-3.5 h-3.5"
            />
            Entrar directo a minecraft.calvos.gg
          </label>
          <button
            onClick={() => onNavigate('settings')}
            className="text-[11px] font-bold text-[#8ea5cc] hover:text-[#6ceaff] transition cursor-pointer"
          >
            {settings ? `${(settings.ram_mb / 1024).toFixed(1)} GB RAM` : '4.0 GB RAM'} ·{' '}
            {account
              ? account.kind === 'microsoft'
                ? 'Microsoft'
                : account.has_password
                ? 'Auto-login activo'
                : 'Sin contraseña'
              : 'Sin cuenta'}
          </button>
        </div>
      </div>
    </div>
  );
}
