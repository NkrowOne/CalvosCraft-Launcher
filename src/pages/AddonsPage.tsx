import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import {
  Sparkles,
  Image,
  Puzzle,
  Search,
  Download,
  Trash2,
  FolderPlus,
  CheckCircle2,
  Lock,
  Loader2,
} from 'lucide-react';
import { api } from '../lib/api';
import type { InstalledAddon, ModrinthSearchItem } from '../lib/types';

type AddonKind = 'shader' | 'resourcepack' | 'mod';

interface Props {
  onShaderChanged: (shader: string | null) => void;
}

const TABS: { id: AddonKind; label: string; subtitle: string; icon: typeof Sparkles; ext: string[] }[] = [
  {
    id: 'shader',
    label: 'Shaders (Iris)',
    subtitle: 'Iluminación, agua y sombras realistas. No afectan al servidor.',
    icon: Sparkles,
    ext: ['zip'],
  },
  {
    id: 'resourcepack',
    label: 'Texturas',
    subtitle: 'Paquetes de recursos visuales y sonidos locales.',
    icon: Image,
    ext: ['zip'],
  },
  {
    id: 'mod',
    label: 'Mods Opcionales',
    subtitle: 'Solo mods de cliente compatibles con Fabric 26.3. Las actualizaciones del modpack no los borran.',
    icon: Puzzle,
    ext: ['jar'],
  },
];

function formatBytes(bytes: number): string {
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

export function AddonsPage({ onShaderChanged }: Props) {
  const [kind, setKind] = useState<AddonKind>('shader');
  const [installed, setInstalled] = useState<InstalledAddon[]>([]);
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<ModrinthSearchItem[]>([]);
  const [searching, setSearching] = useState(false);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const currentTab = TABS.find((t) => t.id === kind)!;

  const reloadInstalled = async (targetKind: AddonKind = kind) => {
    try {
      const list = await api.listAddons(targetKind);
      setInstalled(list);
      if (targetKind === 'shader') {
        const active = list.find((s) => s.active)?.filename || null;
        onShaderChanged(active);
      }
    } catch (err) {
      setError(String(err));
    }
  };

  const runSearch = async (targetKind: AddonKind, q: string) => {
    setSearching(true);
    setError(null);
    try {
      const items = await api.searchModrinth(targetKind, q);
      setResults(items);
    } catch (err) {
      setError(String(err));
    } finally {
      setSearching(false);
    }
  };

  useEffect(() => {
    setQuery('');
    reloadInstalled(kind);
    runSearch(kind, '');
  }, [kind]);

  const handleInstall = async (item: ModrinthSearchItem) => {
    setInstallingId(item.project_id);
    setError(null);
    try {
      await api.installModrinth(kind, item.project_id);
      await reloadInstalled(kind);
    } catch (err) {
      setError(String(err));
    } finally {
      setInstallingId(null);
    }
  };

  const handleImport = async () => {
    setError(null);
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: currentTab.label, extensions: currentTab.ext }],
      });
      if (!selected || typeof selected !== 'string') return;
      await api.importAddon(kind, selected);
      await reloadInstalled(kind);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleDelete = async (filename: string) => {
    setError(null);
    try {
      await api.deleteAddon(kind, filename);
      await reloadInstalled(kind);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleToggleShader = async (filename: string, isActive: boolean) => {
    setError(null);
    try {
      const next = isActive ? null : filename;
      await api.activateShader(next);
      await reloadInstalled('shader');
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="h-full flex flex-col overflow-hidden p-7 gap-5 bg-[#060d1f]">
      <div className="flex items-start justify-between gap-4 shrink-0 border-b border-[#1c3561] pb-4">
        <div>
          <h1 className="font-display text-2xl font-extrabold text-white tracking-tight">
            Shaders, Texturas y Mods
          </h1>
          <p className="text-xs text-[#92a8cf] mt-1">{currentTab.subtitle}</p>
        </div>
        <button
          onClick={handleImport}
          className="btn-stone px-4 py-2 rounded-[3px] text-xs font-bold inline-flex items-center gap-2 cursor-pointer shrink-0"
        >
          <FolderPlus className="w-4 h-4 text-[#f5c542]" />
          <span>Importar archivo local</span>
        </button>
      </div>

      {/* Tabs */}
      <div className="flex gap-2 shrink-0">
        {TABS.map((t) => {
          const Icon = t.icon;
          const active = t.id === kind;
          return (
            <button
              key={t.id}
              onClick={() => setKind(t.id)}
              className={`px-4 py-2 rounded-[3px] text-xs font-bold flex items-center gap-2 border transition cursor-pointer ${
                active
                  ? 'bg-[#222630] border-[#5eb344] text-white'
                  : 'bg-[#0a1830] border-[#24406f] text-[#92a8cf] hover:text-white'
              }`}
            >
              <Icon className={`w-3.5 h-3.5 ${active ? 'text-[#5eb344]' : ''}`} />
              <span>{t.label}</span>
            </button>
          );
        })}
      </div>

      {error && (
        <div className="p-3 rounded-[3px] bg-[#2a1215] border border-[#b93842] text-rose-100 text-xs shrink-0">
          {error}
        </div>
      )}

      {/* Split view */}
      <div className="grid grid-cols-12 gap-5 flex-1 min-h-0">
        {/* Installed */}
        <div className="col-span-5 mc-panel rounded-[3px] flex flex-col min-h-0">
          <div className="px-4 py-2.5 border-b border-[#1c3561] bg-[#0d1f3d]">
            <span className="text-[11px] font-extrabold uppercase tracking-wider text-[#92a8cf]">
              Instalados ({installed.length})
            </span>
          </div>
          <div className="p-3 space-y-2 overflow-y-auto flex-1">
            {installed.length === 0 ? (
              <div className="p-6 text-center text-xs text-[#6b7280]">
                Nada instalado aquí todavía. Elige uno de Modrinth o importa un archivo local.
              </div>
            ) : (
              installed.map((item) => (
                <div
                  key={item.filename}
                  className={`p-3 rounded-[3px] border flex items-center justify-between gap-2.5 ${
                    kind === 'shader' && item.active
                      ? 'bg-[#1c261b] border-[#4aa331]'
                      : 'bg-[#060d1f] border-[#1c3561]'
                  }`}
                >
                  <div className="min-w-0">
                    <div className="text-xs font-bold text-white truncate flex items-center gap-1.5">
                      {item.managed_by_modpack && (
                        <span title="Incluido en el modpack oficial de CalvosCraft">
                          <Lock className="w-3.5 h-3.5 text-[#f5c542] shrink-0" />
                        </span>
                      )}
                      <span className="truncate">{item.filename}</span>
                    </div>
                    <div className="text-[11px] text-[#7b8394] mt-0.5">
                      {formatBytes(item.size_bytes)}
                      {item.managed_by_modpack && ' · Oficial CalvosCraft'}
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {kind === 'shader' && (
                      <button
                        onClick={() => handleToggleShader(item.filename, item.active)}
                        className={`px-2.5 py-1 rounded-[2px] text-[11px] font-bold cursor-pointer ${
                          item.active
                            ? 'bg-[#3c8527] text-white'
                            : 'btn-stone'
                        }`}
                      >
                        {item.active ? 'Activo' : 'Activar'}
                      </button>
                    )}
                    {!item.managed_by_modpack && (
                      <button
                        onClick={() => handleDelete(item.filename)}
                        title="Eliminar"
                        className="p-1.5 rounded-[2px] text-[#92a8cf] hover:text-[#ff6b6b] hover:bg-[#2a1215] cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>

        {/* Modrinth Catalog */}
        <div className="col-span-7 mc-panel rounded-[3px] flex flex-col min-h-0">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              runSearch(kind, query);
            }}
            className="p-3 border-b border-[#1c3561] bg-[#0d1f3d] flex gap-2"
          >
            <div className="relative flex-1">
              <Search className="w-4 h-4 text-[#6b7280] absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={`Buscar ${currentTab.label.toLowerCase()} en Modrinth...`}
                className="w-full pl-9 pr-3 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
              />
            </div>
            <button
              type="submit"
              disabled={searching}
              className="btn-stone px-4 py-2 rounded-[3px] text-xs font-bold cursor-pointer"
            >
              Buscar
            </button>
          </form>

          <div className="p-3 space-y-2 overflow-y-auto flex-1">
            {searching ? (
              <div className="py-12 flex items-center justify-center gap-2 text-xs text-[#f5c542]">
                <Loader2 className="w-4 h-4 animate-spin" /> Buscando en Modrinth...
              </div>
            ) : (
              results.map((item) => {
                const isInstalling = installingId === item.project_id;
                const maybeInstalled = installed.some((i) =>
                  i.filename.toLowerCase().includes(item.slug.toLowerCase().split('-')[0]),
                );
                return (
                  <div
                    key={item.project_id}
                    className="p-3 rounded-[3px] bg-[#060d1f] border border-[#1c3561] hover:border-[#3d4352] flex items-center gap-3 transition"
                  >
                    {item.icon_url ? (
                      <img
                        src={item.icon_url}
                        alt={item.title}
                        onError={(e) => {
                          (e.currentTarget as HTMLImageElement).src = '/img/app-icon-64.png';
                        }}
                        className="w-11 h-11 rounded-[3px] object-cover bg-[#0a1830] border border-[#24406f] shrink-0"
                      />
                    ) : (
                      <div className="w-11 h-11 rounded-[3px] bg-gradient-to-br from-[#13294f] to-[#0a1830] border border-[#2b4d82] flex items-center justify-center shrink-0">
                        {kind === 'shader' ? (
                          <Sparkles className="w-5 h-5 text-[#f5c542]" />
                        ) : kind === 'resourcepack' ? (
                          <Image className="w-5 h-5 text-[#5eb344]" />
                        ) : (
                          <Puzzle className="w-5 h-5 text-[#6ceaff]" />
                        )}
                      </div>
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="text-sm font-bold text-white truncate">{item.title}</div>
                      <div className="text-xs text-[#92a8cf] line-clamp-1">{item.description}</div>
                      <div className="text-[11px] text-[#6b7280] mt-0.5">
                        por {item.author} · {(item.downloads / 1000).toFixed(0)}k descargas
                      </div>
                    </div>
                    <button
                      onClick={() => handleInstall(item)}
                      disabled={isInstalling}
                      className="btn-oro px-3.5 py-2 rounded-[3px] text-xs font-bold inline-flex items-center gap-1.5 shrink-0 cursor-pointer"
                    >
                      {isInstalling ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : maybeInstalled ? (
                        <CheckCircle2 className="w-3.5 h-3.5" />
                      ) : (
                        <Download className="w-3.5 h-3.5" />
                      )}
                      <span>{isInstalling ? 'Instalando' : maybeInstalled ? 'Reinstalar' : 'Instalar'}</span>
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
