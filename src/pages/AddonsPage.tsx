import { useEffect, useRef, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Check, ChevronRight, Download, FolderPlus, Image, Loader2, Puzzle, Search, Sparkles, Trash2 } from 'lucide-react';
import { AddonDetail } from '../components/AddonDetail';
import { Marker } from '../components/Marker';
import { Confirm, Notice, PageHeader, Segmented } from '../components/ui';
import { api } from '../lib/api';
import type { AddonPage, InstalledAddon, ModrinthSearchItem } from '../lib/types';

type AddonKind = 'shader' | 'resourcepack' | 'mod';

const TABS: { id: AddonKind; label: string; text: string; icon: typeof Sparkles; ext: string[] }[] = [
  { id: 'shader', label: 'Shaders', text: 'Iluminación, agua y sombras avanzadas.', icon: Sparkles, ext: ['zip'] },
  { id: 'resourcepack', label: 'Texturas', text: 'Aspecto de los bloques y los objetos.', icon: Image, ext: ['zip'] },
  { id: 'mod', label: 'Mods', text: 'Funciones adicionales para el juego.', icon: Puzzle, ext: ['jar'] },
];

const size = (bytes: number) =>
  bytes >= 1_048_576
    ? `${(bytes / 1_048_576).toLocaleString('es-ES', { maximumFractionDigits: 1 })} MB`
    : `${Math.max(1, Math.round(bytes / 1024))} KB`;

export const downloads = (n: number) =>
  n >= 1_000_000
    ? `${(n / 1_000_000).toLocaleString('es-ES', { maximumFractionDigits: 1 })} millones`
    : n >= 1000
      ? `${Math.round(n / 1000)} mil`
      : `${n}`;

/** El nombre del archivo sin extensión, versión ni guiones. */
const readable = (filename: string) =>
  filename
    .replace(/\.(zip|jar)(\.disabled)?$/i, '')
    .replace(/[-_ ]?[rv]?\d[\w.+-]*$/i, '')
    .replace(/[-_]+/g, ' ')
    .trim() || filename;

/** `gameRunning`: el juego guarda sus opciones al cerrarse y se perdería lo que se cambie aquí */
export function AddonsPage({ gameRunning }: { gameRunning: boolean }) {
  const [kind, setKind] = useState<AddonKind>('shader');
  const [view, setView] = useState<'catalog' | 'installed'>('catalog');
  const [installed, setInstalled] = useState<InstalledAddon[]>([]);
  const [projects, setProjects] = useState<string[]>([]);
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<ModrinthSearchItem[]>([]);
  const [searching, setSearching] = useState(false);
  const [installingId, setInstallingId] = useState<string | null>(null);
  const [removing, setRemoving] = useState<InstalledAddon | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  /** La página abierta: mientras llega, ya se ve el nombre */
  const [page, setPage] = useState<{ title: string; data: AddonPage | null } | null>(null);
  const latest = useRef(0);
  const shown = useRef(kind); // Lo que llegue de otra pestaña ya no interesa
  const latestPage = useRef(0);

  const tab = TABS.find((t) => t.id === kind)!;

  const reload = async (target: AddonKind) => {
    // Sin conexión no se sabe cuáles son del catálogo, pero tampoco hay catálogo
    api
      .getInstalledProjects(target)
      .then((ids) => target === shown.current && setProjects(ids))
      .catch(() => {});
    const items = await api.listAddons(target);
    if (target === shown.current) setInstalled(items);
  };

  const search = async (target: AddonKind, text: string) => {
    const turn = ++latest.current;
    setSearching(true);
    setError(null);
    try {
      const items = await api.searchModrinth(target, text);
      if (turn === latest.current) setResults(items);
    } catch (err) {
      if (turn === latest.current) {
        setResults([]);
        setError(String(err));
      }
    } finally {
      if (turn === latest.current) setSearching(false);
    }
  };

  useEffect(() => {
    shown.current = kind;
    setQuery('');
    setResults([]);
    setInstalled([]);
    setProjects([]);
    setNotice(null);
    search(kind, '');
    reload(kind).catch((err) => setError(String(err)));
  }, [kind]);

  const run = async (task: () => Promise<string | null>) => {
    setError(null);
    setNotice(null);
    try {
      setNotice(await task());
      await reload(kind);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleInstall = async (item: { project_id: string; title: string }) => {
    setInstallingId(item.project_id);
    await run(async () => {
      const added = await api.installModrinth(kind, item.project_id);
      setProjects((ids) => [...ids, item.project_id]);
      const extra = added.length - 1;
      if (!added[0].active) return `${item.title} se ha instalado. Abre el juego una vez y actívalo después en «Instalados».`;
      const how =
        kind !== 'mod'
          ? ' y activado'
          : extra === 1
            ? ' junto con otro mod necesario'
            : extra > 1
              ? ` junto con otros ${extra} mods necesarios`
              : '';
      return `${item.title} se ha instalado${how}. Estará disponible al iniciar el juego.`;
    });
    setInstallingId(null);
  };

  const openPage = async (title: string, load: () => Promise<AddonPage>) => {
    const turn = ++latestPage.current;
    setError(null);
    setNotice(null);
    setPage({ title, data: null });
    try {
      const data = await load();
      if (turn === latestPage.current) setPage({ title: data.title, data });
    } catch (err) {
      if (turn !== latestPage.current) return;
      setPage(null);
      setError(String(err));
    }
  };

  const closePage = () => {
    latestPage.current++;
    setPage(null);
    setError(null);
    setNotice(null);
  };

  const handleImport = () =>
    run(async () => {
      const file = await open({ multiple: false, filters: [{ name: tab.label, extensions: tab.ext }] });
      if (typeof file !== 'string') return null;
      await api.importAddon(kind, file);
      setView('installed');
      return 'Archivo añadido.';
    });

  const own = installed.filter((i) => !i.managed_by_modpack);
  const official = installed.length - own.length;

  const messages = (
    <>
      {error && (
        <Notice kind="error" onClose={() => setError(null)}>
          {error}
        </Notice>
      )}
      {notice && (
        <Notice kind="ok" onClose={() => setNotice(null)}>
          {notice}
        </Notice>
      )}
    </>
  );

  /** Lo que se puede hacer con un extra del catálogo, en la lista y en su página */
  const installButton = (item: { project_id: string; title: string }) => {
    const busy = installingId === item.project_id;
    return projects.includes(item.project_id) ? (
      <span className="flex items-center gap-1.5 text-sm font-bold text-verde pr-2 shrink-0 animate-aparece">
        <Check className="w-5 h-5" /> Instalado
      </span>
    ) : (
      <button onClick={() => handleInstall(item)} disabled={gameRunning || installingId !== null} className="boton shrink-0">
        {busy ? <Loader2 className="w-4.5 h-4.5 animate-spin" /> : <Download className="w-4.5 h-4.5" />}
        {busy ? 'Instalando' : 'Instalar'}
      </button>
    );
  };

  return (
    <div className="relative h-full">
      <div inert={page !== null} className="escenario h-full flex flex-col p-7 gap-5">
        <PageHeader title="Extras" text={tab.text}>
          <button onClick={handleImport} disabled={gameRunning} className="boton">
            <FolderPlus className="w-5 h-5" /> Añadir archivo
          </button>
        </PageHeader>

        <div className="flex items-center justify-between gap-4 shrink-0">
          <div role="tablist" aria-label="Tipo de extra" className="relative isolate flex gap-2">
            <Marker className="rounded-xl bg-panel-2 border-2 border-oro" />
            {TABS.map((t) => (
              <button
                key={t.id}
                role="tab"
                aria-selected={t.id === kind}
                onClick={() => setKind(t.id)}
                className={`flex items-center gap-2 h-11 px-4 rounded-xl border-2 text-sm font-bold transition ${
                  t.id === kind ? 'border-transparent text-white' : 'bg-panel/80 border-linea text-suave hover:text-white'
                }`}
              >
                <t.icon className={`w-4.5 h-4.5 ${t.id === kind ? 'text-oro' : ''}`} />
                {t.label}
              </button>
            ))}
          </div>
          <Segmented
            label="Qué mostrar"
            value={view}
            onChange={setView}
            options={[
              { id: 'catalog', label: 'Catálogo' },
              { id: 'installed', label: `Instalados (${own.length})` },
            ]}
          />
        </div>

        {gameRunning && <p className="text-sm font-bold text-claro shrink-0">El juego está abierto. Ciérralo para cambiar los extras.</p>}
        {!page && messages}

        <section className="panel flex-1 min-h-0 flex flex-col overflow-hidden">
          {view === 'catalog' ? (
            <>
              <form
                role="search"
                onSubmit={(e) => {
                  e.preventDefault();
                  search(kind, query);
                }}
                className="flex gap-2.5 p-4 border-b border-linea shrink-0"
              >
                <div className="relative flex-1">
                  <Search className="w-5 h-5 text-suave absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="search"
                    aria-label={`Buscar ${tab.label.toLowerCase()}`}
                    placeholder={`Buscar ${tab.label.toLowerCase()}`}
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    className="campo !pl-11"
                  />
                </div>
                <button type="submit" disabled={searching} className="boton">
                  Buscar
                </button>
              </form>
              <ul className="desfile flex-1 overflow-y-auto divide-y divide-[#1f3a69]">
                {searching ? (
                  <li role="status" className="py-16 flex items-center justify-center gap-2.5 text-sm font-bold">
                    <Loader2 className="w-5 h-5 animate-spin text-oro" /> Buscando…
                  </li>
                ) : results.length === 0 ? (
                  <li className="py-16 text-center text-sm text-suave">Sin resultados.</li>
                ) : (
                  results.map((item) => {
                    return (
                      <li key={item.project_id} className="flex items-center gap-4 px-4 py-1.5">
                        <button
                          onClick={() => openPage(item.title, () => api.getAddonPage(item.project_id))}
                          title="Ver su página"
                          className="fila group"
                        >
                          {item.icon_url ? (
                            <img
                              src={item.icon_url}
                              alt=""
                              onError={(e) => {
                                e.currentTarget.onerror = null;
                                e.currentTarget.src = '/img/app-icon-64.png';
                                e.currentTarget.classList.remove('rounded-xl');
                              }}
                              className="w-14 h-14 rounded-xl object-cover shrink-0"
                            />
                          ) : (
                            <span className="w-14 h-14 rounded-xl bg-panel-2 flex items-center justify-center shrink-0">
                              <tab.icon className="w-6 h-6 text-oro" />
                            </span>
                          )}
                          <div className="min-w-0 flex-1">
                            <p className="font-bold truncate group-hover:text-cian">{item.title}</p>
                            <p className="text-[13px] text-suave line-clamp-2">{item.description}</p>
                            <p className="text-[13px] text-suave mt-0.5">{downloads(item.downloads)} de descargas</p>
                          </div>
                          <ChevronRight className="w-5 h-5 shrink-0 text-suave group-hover:text-white" />
                        </button>
                        {installButton(item)}
                      </li>
                    );
                  })
                )}
              </ul>
            </>
          ) : (
            <ul key={kind} className="desfile flex-1 overflow-y-auto divide-y divide-[#1f3a69]">
              {own.length === 0 && (
                <li className="py-16 text-center">
                  <p className="font-display text-xl font-extrabold">Sin {tab.label.toLowerCase()}</p>
                  <button onClick={() => setView('catalog')} className="boton mt-5">
                    Ver catálogo
                  </button>
                </li>
              )}
              {own.map((item) => (
                <li key={item.filename} className="flex items-center gap-4 px-4 py-1.5">
                  <button
                    onClick={() => openPage(readable(item.filename), () => api.getInstalledAddonPage(kind, item.filename))}
                    title="Ver su página"
                    className="fila group"
                  >
                    <span className="w-11 h-11 rounded-xl bg-panel-2 flex items-center justify-center shrink-0">
                      <tab.icon className={`w-5 h-5 ${item.active ? 'text-oro' : 'text-suave'}`} />
                    </span>
                    <div className="min-w-0 flex-1" title={item.filename}>
                      <p className="font-bold truncate group-hover:text-cian">{readable(item.filename)}</p>
                      <p className="text-[13px] text-suave">{size(item.size_bytes)}</p>
                    </div>
                    <ChevronRight className="w-5 h-5 shrink-0 text-suave group-hover:text-white" />
                  </button>
                  <button
                    onClick={() =>
                      run(async () => {
                        await api.setAddonActive(kind, item.filename, !item.active);
                        return null;
                      })
                    }
                    disabled={gameRunning}
                    aria-pressed={item.active}
                    title={item.active ? 'Pulsa para desactivarlo sin eliminarlo' : undefined}
                    className={`boton w-33 ${item.active ? 'verde' : ''}`}
                  >
                    {item.active && <Check className="w-4.5 h-4.5" />}
                    {item.active ? 'Activado' : 'Activar'}
                  </button>
                  <button
                    title="Eliminar"
                    aria-label={`Eliminar ${readable(item.filename)}`}
                    onClick={() => setRemoving(item)}
                    disabled={gameRunning}
                    className="icono peligro"
                  >
                    <Trash2 className="w-4.5 h-4.5" />
                  </button>
                </li>
              ))}
              {official > 0 && (
                <li className="px-4 py-4 text-[13px] text-suave">CalvosCraft incluye {official} mods propios, que se actualizan automáticamente.</li>
              )}
            </ul>
          )}
        </section>
      </div>
      {page && (
        <AddonDetail title={page.title} page={page.data} icon={tab.icon} messages={messages} onBack={closePage}>
          {page.data && installButton(page.data)}
        </AddonDetail>
      )}
      {removing && (
        <Confirm
          title={`¿Eliminar «${readable(removing.filename)}»?`}
          text="El archivo se eliminará de este ordenador."
          action="Eliminar"
          onCancel={() => setRemoving(null)}
          onConfirm={() => {
            const { filename } = removing;
            setRemoving(null);
            run(async () => {
              await api.deleteAddon(kind, filename);
              return null;
            });
          }}
        />
      )}
    </div>
  );
}
