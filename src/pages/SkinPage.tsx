import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Check, Loader2, Pencil, Plus, RotateCcw, Trash2, Upload, UserRound, X } from 'lucide-react';
import { SkinViewer3D } from '../components/SkinViewer3D';
import { Confirm, Notice, PageHeader, Segmented } from '../components/ui';
import { api } from '../lib/api';
import type { AccountsSnapshot, NavTab, PublicAccount, SavedSkin } from '../lib/types';

interface Props {
  account: PublicAccount | null;
  onUpdate: (snap: AccountsSnapshot) => void;
  onNavigate: (tab: NavTab) => void;
}

function isSameSkin(a: PublicAccount['skin'], b: SavedSkin['skin']): boolean {
  if (a.local_file && b.local_file) return a.local_file === b.local_file;
  if (a.url && b.url) return a.url === b.url;
  if (a.mojang_nick && b.mojang_nick) return a.mojang_nick.toLowerCase() === b.mojang_nick.toLowerCase();
  return false;
}

const SAVED = 'Skin guardada. Se aplicará al entrar en el servidor.';

export function SkinPage({ account, onUpdate, onNavigate }: Props) {
  const [library, setLibrary] = useState<SavedSkin[]>([]);
  const [localPreviews, setLocalPreviews] = useState<Record<string, string>>({});
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [model, setModel] = useState<'classic' | 'slim'>('classic');

  const [adding, setAdding] = useState(false);
  const [nick, setNick] = useState('');
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');
  const [removing, setRemoving] = useState<SavedSkin | null>(null);

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    api.getSkinLibrary().then(setLibrary).catch(() => {});
  }, []);

  // Miniaturas de las skins subidas desde un archivo
  useEffect(() => {
    for (const item of library) {
      if (item.skin.local_file && !localPreviews[item.id]) {
        api
          .getLocalSkinPreview(item.skin.local_file)
          .then((url) => setLocalPreviews((prev) => ({ ...prev, [item.id]: url })))
          .catch(() => {});
      }
    }
  }, [library]);

  useEffect(() => {
    if (!account) {
      setPreviewUrl(null);
      return;
    }
    setModel(account.skin.variant === 'slim' ? 'slim' : 'classic');
    if (account.skin.local_file) {
      api
        .getLocalSkinPreview(account.skin.local_file)
        .then(setPreviewUrl)
        .catch(() => setPreviewUrl(account.skin.url));
    } else if (account.skin.url) {
      setPreviewUrl(account.skin.url.replace(/^http:/, 'https:'));
    } else {
      setPreviewUrl(`https://mc-heads.net/skin/${encodeURIComponent(account.skin.mojang_nick || account.username)}`);
    }
  }, [account]);

  /** Ejecuta una acción mostrando el aviso o el error que corresponda. */
  const run = async (task: () => Promise<string | null>) => {
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      setNotice(await task());
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const added = ([accounts, skins]: [AccountsSnapshot, SavedSkin[]]) => {
    onUpdate(accounts);
    setLibrary(skins);
    setNick('');
    setAdding(false);
    return SAVED;
  };

  const handleUpload = () =>
    run(async () => {
      const file = await open({ multiple: false, filters: [{ name: 'Skin de Minecraft (PNG)', extensions: ['png'] }] });
      return typeof file === 'string' ? added(await api.setSkinFromFile(file, model, null)) : null;
    });

  const handleModel = (next: 'classic' | 'slim') =>
    run(async () => {
      setModel(next);
      onUpdate(await api.setSkinVariant(next));
      return null;
    });

  // Una cuenta oficial ya trae la suya: quitarla solo tiene sentido si lleva otra
  const { source, mojang_nick } = account?.skin ?? {};
  const own = account?.kind === 'microsoft' && source === 'mojang' && mojang_nick === account.username;
  const removable = !own && (source === 'custom' || source === 'mojang');

  const handleClear = () =>
    run(async () => {
      onUpdate(await api.clearSkin());
      return 'Skin retirada. Se aplicará al entrar en el servidor.';
    });

  if (!account) {
    return (
      <div className="escenario h-full flex items-center justify-center p-7">
        <div className="panel max-w-sm text-center p-8">
          <h1 className="font-display text-2xl font-extrabold">Sin cuenta</h1>
          <p className="text-sm text-suave mt-2 mb-6">Añade una cuenta para elegir una skin.</p>
          <button onClick={() => onNavigate('accounts')} className="boton oro">
            Añadir cuenta
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="escenario h-full flex flex-col p-7 gap-5">
      <PageHeader title="Skins" text="Visible para todos los jugadores del servidor.">
        <button onClick={() => setAdding((v) => !v)} className="boton oro">
          {adding ? <X className="w-5 h-5" /> : <Plus className="w-5 h-5" />}
          {adding ? 'Cerrar' : 'Añadir skin'}
        </button>
      </PageHeader>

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

      <div className="flex gap-5 flex-1 min-h-0">
        <section className="panel w-[17.5rem] shrink-0 p-4 flex flex-col items-center min-h-0" aria-label="Skin en uso">
          <div className="flex-1 min-h-0 w-full flex items-center justify-center">
            <SkinViewer3D skinUrl={previewUrl} model={model} />
          </div>
          <div className="flex items-center gap-3 mt-3">
            <span className="text-[13px] font-bold text-suave">Brazos</span>
            <Segmented
              label="Brazos"
              value={model}
              onChange={handleModel}
              options={[
                { id: 'classic', label: 'Anchos' },
                { id: 'slim', label: 'Finos' },
              ]}
            />
          </div>
          {removable && (
            <button onClick={handleClear} disabled={busy} className="boton menor mt-3">
              <RotateCcw className="w-4 h-4" /> {account.kind === 'microsoft' ? 'Restablecer' : 'Quitar skin'}
            </button>
          )}
        </section>

        <section className="flex-1 min-w-0 flex flex-col gap-4 min-h-0" aria-label="Skins guardadas">
          {adding && (
            <div className="panel p-5 flex items-end gap-5 shrink-0 animate-aparece">
              <div>
                <p className="text-sm font-bold mb-2">Archivo</p>
                <button onClick={handleUpload} disabled={busy} className="boton">
                  {busy ? <Loader2 className="w-4.5 h-4.5 animate-spin" /> : <Upload className="w-4.5 h-4.5" />} Elegir PNG
                </button>
              </div>
              <form
                className="flex-1 min-w-0"
                onSubmit={(e) => {
                  e.preventDefault();
                  run(async () => added(await api.setSkinFromUsername(nick.trim(), null)));
                }}
              >
                <label htmlFor="nick" className="block text-sm font-bold mb-2">
                  Skin de otro jugador
                </label>
                <div className="flex gap-2.5">
                  <input
                    id="nick"
                    type="text"
                    placeholder="Nombre del jugador"
                    value={nick}
                    onChange={(e) => setNick(e.target.value)}
                    maxLength={16}
                    spellCheck={false}
                    className="campo"
                  />
                  <button type="submit" disabled={busy || nick.trim().length < 3} className="boton">
                    <UserRound className="w-4.5 h-4.5" /> Copiar
                  </button>
                </div>
              </form>
            </div>
          )}

          {library.length === 0 ? (
            <div className="panel flex-1 flex flex-col items-center justify-center text-center p-8">
              <p className="font-display text-xl font-extrabold">No hay skins guardadas</p>
              <p className="text-sm text-suave mt-1.5">Pulsa «Añadir skin» para guardar una.</p>
            </div>
          ) : (
            <ul className="grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] auto-rows-max gap-3.5 overflow-y-auto pr-1 flex-1">
              {library.map((item) => {
                const active = isSameSkin(account.skin, item.skin);
                const thumb = item.skin.mojang_nick
                  ? `https://mc-heads.net/body/${encodeURIComponent(item.skin.mojang_nick)}/120`
                  : localPreviews[item.id] || item.skin.url?.replace(/^http:/, 'https:') || '/img/app-icon-64.png';
                return (
                  <li key={item.id} className={`panel p-3 flex flex-col gap-2.5 ${active ? 'border-verde ring-1 ring-inset ring-verde' : ''}`}>
                    <div className="h-32 flex items-center justify-center">
                      <img
                        src={thumb}
                        alt=""
                        onError={(e) => {
                          e.currentTarget.onerror = null;
                          e.currentTarget.src = '/img/app-icon-64.png';
                        }}
                        className="max-h-full max-w-full object-contain"
                        style={{ imageRendering: 'pixelated' }}
                      />
                    </div>
                    {renamingId === item.id ? (
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          if (!renameDraft.trim()) return;
                          run(async () => {
                            setLibrary(await api.renameSavedSkin(item.id, renameDraft.trim()));
                            setRenamingId(null);
                            return null;
                          });
                        }}
                      >
                        <input
                          autoFocus
                          aria-label="Nombre de la skin"
                          value={renameDraft}
                          onChange={(e) => setRenameDraft(e.target.value)}
                          onBlur={() => setRenamingId(null)}
                          onKeyDown={(e) => e.key === 'Escape' && setRenamingId(null)}
                          maxLength={32}
                          className="campo !min-h-9 !px-2.5 !py-1 !text-sm"
                        />
                      </form>
                    ) : (
                      <p className="text-sm font-bold truncate min-h-9 leading-9" title={item.name}>
                        {item.name}
                      </p>
                    )}
                    <div className="flex items-center gap-0.5">
                      {active ? (
                        <span className="flex-1 flex items-center whitespace-nowrap gap-1.5 text-[13px] font-bold text-verde">
                          <Check className="w-4.5 h-4.5" /> En uso
                        </span>
                      ) : (
                        <span className="flex-1">
                          <button
                            onClick={() =>
                              run(async () => {
                                onUpdate(await api.equipSavedSkin(item.id));
                                return SAVED;
                              })
                            }
                            className="boton menor"
                          >
                            Usar
                          </button>
                        </span>
                      )}
                      <button
                        title="Cambiar nombre"
                        aria-label={`Cambiar nombre de ${item.name}`}
                        onClick={() => {
                          setRenamingId(item.id);
                          setRenameDraft(item.name);
                        }}
                        className="icono !w-8"
                      >
                        <Pencil className="w-4 h-4" />
                      </button>
                      <button title="Eliminar" aria-label={`Eliminar ${item.name}`} onClick={() => setRemoving(item)} className="icono peligro !w-8">
                        <Trash2 className="w-4 h-4" />
                      </button>
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </section>
      </div>

      {removing && (
        <Confirm
          title={`¿Eliminar «${removing.name}»?`}
          text="La skin se eliminará de la lista."
          action="Eliminar"
          onCancel={() => setRemoving(null)}
          onConfirm={() => {
            const { id } = removing;
            setRemoving(null);
            run(async () => {
              setLibrary(await api.deleteSavedSkin(id));
              return null;
            });
          }}
        />
      )}
    </div>
  );
}
