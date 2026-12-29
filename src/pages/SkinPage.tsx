import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { Check, Loader2, Plus, RotateCcw, Trash2, Upload, UserRound, X } from 'lucide-react';
import { SkinName } from '../components/SkinName';
import { SkinRender, skinTexture } from '../components/SkinRender';
import { SkinViewer3D } from '../components/SkinViewer3D';
import { Confirm, Notice, PageHeader, Segmented } from '../components/ui';
import { api } from '../lib/api';
import type { AccountsSnapshot, NavTab, PublicAccount, SavedSkin } from '../lib/types';

/** El alto de dos tarjetas de la colección (h-61) y su separación (gap-3.5) */
const TWO_CARDS = 'max-h-[calc(var(--spacing)*125.5)]';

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

const inUse = (name: string) => `Ahora llevas la skin «${name}». Se aplicará al entrar en el servidor.`;
const count = (n: number) => (n === 1 ? '1 skin' : `${n} skins`);

export function SkinPage({ account, onUpdate, onNavigate }: Props) {
  const [library, setLibrary] = useState<SavedSkin[]>([]);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [model, setModel] = useState<'classic' | 'slim'>('classic');

  const [adding, setAdding] = useState(false);
  const [nick, setNick] = useState('');
  const [removing, setRemoving] = useState<SavedSkin | null>(null);

  /** La skin que se está poniendo: la primera vez se sube y tarda unos segundos */
  const [equipping, setEquipping] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [errors, setErrors] = useState<string[]>([]);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    api.getSkinLibrary().then(setLibrary).catch(() => {});
  }, []);

  useEffect(() => {
    if (!account) {
      setPreviewUrl(null);
      return;
    }
    setModel(account.skin.variant === 'slim' ? 'slim' : 'classic');
    let current = true;
    skinTexture(account.skin, account.username).then((url) => current && setPreviewUrl(url));
    return () => {
      current = false;
    };
  }, [account]);

  /** Ejecuta una acción mostrando el aviso o el error que corresponda. */
  const run = async (task: () => Promise<string | null>) => {
    setErrors([]);
    setNotice(null);
    setBusy(true);
    try {
      setNotice(await task());
    } catch (err) {
      setErrors((prev) => [...prev, String(err)]);
    } finally {
      setBusy(false);
    }
  };

  const equip = async (id: string, name: string) => {
    setEquipping(id);
    try {
      onUpdate(await api.equipSavedSkin(id));
      return inUse(name);
    } finally {
      setEquipping(null);
    }
  };

  // Un solo archivo se pone directamente. Si son varios, se guardan y el jugador decide cuál lleva
  const handleUpload = () =>
    run(async () => {
      const files = await open({ multiple: true, filters: [{ name: 'Skins de Minecraft (PNG)', extensions: ['png'] }] });
      if (!files?.length) return null;
      const { library: skins, ids, repeated, errors: failed } = await api.addSkinsFromFiles(files);
      setLibrary(skins);
      setErrors(failed);
      if (!ids.length) return null;
      setAdding(false);
      const only = files.length === 1 && skins.find((s) => s.id === ids[0]);
      if (only) return equip(only.id, only.name);
      const fresh = ids.length - repeated;
      return [
        fresh > 0 && `${count(fresh)} ${fresh === 1 ? 'añadida' : 'añadidas'} a tu colección. Pulsa «Usar» en la que quieras llevar.`,
        repeated > 0 && `${count(repeated)} ya ${repeated === 1 ? 'estaba guardada' : 'estaban guardadas'}.`,
      ]
        .filter(Boolean)
        .join(' ');
    });

  // Se ve al momento. Si no se puede guardar, vuelve el nombre anterior
  const rename = async (id: string, name: string) => {
    const before = library;
    setLibrary(before.map((s) => (s.id === id ? { ...s, name } : s)));
    try {
      setLibrary(await api.renameSavedSkin(id, name));
    } catch (err) {
      setLibrary(before);
      setErrors([String(err)]);
    }
  };

  const handleCopy = () =>
    run(async () => {
      const [accounts, skins] = await api.setSkinFromUsername(nick.trim(), null);
      onUpdate(accounts);
      setLibrary(skins);
      setNick('');
      setAdding(false);
      return inUse(skins[0].name);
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

  const worn = library.find((s) => isSameSkin(account.skin, s.skin));

  return (
    <div className="escenario h-full flex flex-col p-7 gap-5">
      <PageHeader title="Skins" text="Visible para todos los jugadores del servidor.">
        <button onClick={() => setAdding((v) => !v)} className="boton oro">
          {adding ? <X className="w-5 h-5" /> : <Plus className="w-5 h-5" />}
          {adding ? 'Cerrar' : 'Añadir skin'}
        </button>
      </PageHeader>

      {errors.length > 0 && (
        <Notice kind="error" onClose={() => setErrors([])}>
          <ul className="max-h-24 overflow-y-auto space-y-1">
            {errors.map((e) => (
              <li key={e}>{e}</li>
            ))}
          </ul>
        </Notice>
      )}
      {notice && (
        <Notice kind="ok" onClose={() => setNotice(null)}>
          {notice}
        </Notice>
      )}

      <div className="flex gap-5 flex-1 min-h-0">
        <section className="w-[17.5rem] shrink-0 flex flex-col gap-4 min-h-0" aria-label="Skin en uso">
          <h2 className="font-display text-lg font-extrabold shrink-0">Skin en uso</h2>
          <div className={`panel w-full flex-1 min-h-0 p-4 flex flex-col items-center ${TWO_CARDS}`}>
            <div className="flex-1 min-h-0 w-full flex items-center justify-center">
              <SkinViewer3D skinUrl={previewUrl} model={model} />
            </div>
            {worn && (
              <div className="w-full mt-2">
                <SkinName key={worn.id} name={worn.name} onRename={(name) => rename(worn.id, name)} />
              </div>
            )}
            {/* Las skins de otro jugador y la de la propia cuenta ya traen sus brazos: el servidor no los cambia */}
            {source === 'custom' && (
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
            )}
            {removable && (
              <button onClick={handleClear} disabled={busy} className="boton menor mt-3">
                <RotateCcw className="w-4 h-4" /> {account.kind === 'microsoft' ? 'Restablecer' : 'Quitar skin'}
              </button>
            )}
          </div>
        </section>

        <section className="flex-1 min-w-0 flex flex-col gap-4 min-h-0" aria-label="Skins guardadas">
          {adding && (
            <div className="panel p-5 flex items-end gap-5 shrink-0 animate-aparece">
              <div>
                <p className="text-sm font-bold mb-2">Uno o varios archivos</p>
                <button onClick={handleUpload} disabled={busy} className="boton">
                  {busy ? <Loader2 className="w-4.5 h-4.5 animate-spin" /> : <Upload className="w-4.5 h-4.5" />} Elegir archivos PNG
                </button>
              </div>
              <form
                className="flex-1 min-w-0"
                onSubmit={(e) => {
                  e.preventDefault();
                  handleCopy();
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
            <div className={`panel flex-1 flex flex-col items-center justify-center text-center p-8 mt-11 ${TWO_CARDS}`}>
              <p className="font-display text-xl font-extrabold">No hay skins guardadas</p>
              <p className="text-sm text-suave mt-1.5">Pulsa «Añadir skin». Puedes elegir varios archivos a la vez.</p>
            </div>
          ) : (
            <>
              <div className="flex items-baseline gap-2.5 shrink-0">
                <h2 className="font-display text-lg font-extrabold">Tu colección</h2>
                <p className="text-[13px] text-claro">{count(library.length)}</p>
              </div>
                <ul className="grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] auto-rows-max gap-3.5 overflow-y-auto pr-1 flex-1">
                {library.map((item) => {
                  const active = isSameSkin(account.skin, item.skin);
                  return (
                    <li key={item.id} className={`panel h-61 p-3 flex flex-col gap-2.5 ${active ? 'border-verde ring-1 ring-inset ring-verde' : ''}`}>
                      <button
                        onClick={() => !busy && !active && run(() => equip(item.id, item.name))}
                        aria-disabled={busy || active} // Desactivado del todo no se podría girar
                        title={active ? 'En uso. Arrastra para girarla' : 'Pulsa para usarla. Arrastra para girarla'}
                        aria-label={active ? `${item.name}, en uso` : `Usar ${item.name}`}
                        className="h-32 rounded-lg flex items-center justify-center transition aria-disabled:cursor-default not-aria-disabled:hover:bg-panel-2"
                      >
                        <SkinRender skin={item.skin} />
                      </button>
                      <SkinName name={item.name} onRename={(name) => rename(item.id, name)} />
                      <div className="flex items-center gap-0.5">
                        {active ? (
                          <span className="flex-1 flex items-center whitespace-nowrap gap-1.5 text-[13px] font-bold text-verde">
                            <Check className="w-4.5 h-4.5" /> En uso
                          </span>
                        ) : (
                          <span className="flex-1">
                            <button
                              onClick={() => run(() => equip(item.id, item.name))}
                              disabled={busy}
                              aria-label={`Usar ${item.name}`}
                              className="boton menor"
                            >
                              {equipping === item.id && <Loader2 className="w-4 h-4 animate-spin" />}
                              {equipping === item.id ? 'Aplicando' : 'Usar'}
                            </button>
                          </span>
                        )}
                        {equipping !== item.id && (
                          <button title="Eliminar" aria-label={`Eliminar ${item.name}`} onClick={() => setRemoving(item)} disabled={busy} className="icono peligro !w-8">
                            <Trash2 className="w-4 h-4" />
                          </button>
                        )}
                      </div>
                    </li>
                  );
                })}
              </ul>
            </>
          )}
        </section>
      </div>

      {removing && (
        <Confirm
          title={`¿Eliminar «${removing.name}»?`}
          text="La skin se eliminará de tu colección."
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
