import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import {
  Upload,
  Search,
  Eye,
  Loader2,
  UserCheck,
  Plus,
  Trash2,
  Pencil,
  Check,
  X,
  Shirt,
} from 'lucide-react';
import { SkinViewer3D } from '../components/SkinViewer3D';
import { api } from '../lib/api';
import type { AccountsSnapshot, PublicAccount, SavedSkin } from '../lib/types';

interface Props {
  account: PublicAccount | null;
  onUpdate: (snap: AccountsSnapshot) => void;
}

function isSameSkin(a: PublicAccount['skin'], b: SavedSkin['skin']): boolean {
  if (a.local_file && b.local_file) return a.local_file === b.local_file;
  if (a.url && b.url) return a.url === b.url;
  if (a.mojang_nick && b.mojang_nick) {
    return a.mojang_nick.toLowerCase() === b.mojang_nick.toLowerCase();
  }
  return false;
}

export function SkinPage({ account, onUpdate }: Props) {
  const [library, setLibrary] = useState<SavedSkin[]>([]);
  const [localPreviews, setLocalPreviews] = useState<Record<string, string>>({});
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [model, setModel] = useState<'classic' | 'slim'>('classic');
  const [anim, setAnim] = useState<'idle' | 'walk'>('walk');

  const [newName, setNewName] = useState('');
  const [nickSearch, setNickSearch] = useState('');
  const [showAddForm, setShowAddForm] = useState(false);

  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    api
      .getSkinLibrary()
      .then((items) => setLibrary(items))
      .catch(() => {});
  }, []);

  // Load local data URL previews for any uploaded PNG skins in library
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
      setPreviewUrl(account.skin.url);
    } else {
      setPreviewUrl(
        `https://mc-heads.net/skin/${encodeURIComponent(
          account.skin.mojang_nick || account.username,
        )}`,
      );
    }
  }, [account]);

  const handleUploadFile = async () => {
    setError(null);
    setNotice(null);
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: 'Skin de Minecraft (PNG)', extensions: ['png'] }],
      });
      if (!selected || typeof selected !== 'string') return;

      setBusy(true);
      const [nextAccounts, nextLibrary] = await api.setSkinFromFile(
        selected,
        model,
        newName.trim() || null,
      );
      onUpdate(nextAccounts);
      setLibrary(nextLibrary);
      setNewName('');
      setShowAddForm(false);
      setNotice('Skin guardada en tu biblioteca y equipada. Todos la verán al entrar.');
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCopyFromNick = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!nickSearch.trim()) return;
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      const [nextAccounts, nextLibrary] = await api.setSkinFromUsername(
        nickSearch.trim(),
        newName.trim() || null,
      );
      onUpdate(nextAccounts);
      setLibrary(nextLibrary);
      setNickSearch('');
      setNewName('');
      setShowAddForm(false);
      setNotice('Skin importada a tu biblioteca y equipada para todos los jugadores.');
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleEquip = async (skinId: string) => {
    setError(null);
    setNotice(null);
    try {
      const next = await api.equipSavedSkin(skinId);
      onUpdate(next);
      setNotice('Skin cambiada. Se sincronizará automáticamente al entrar a CalvosCraft.');
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRename = async (skinId: string) => {
    if (!renameDraft.trim()) return;
    setError(null);
    try {
      const next = await api.renameSavedSkin(skinId, renameDraft.trim());
      setLibrary(next);
      setRenamingId(null);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleDelete = async (skinId: string) => {
    setError(null);
    try {
      const next = await api.deleteSavedSkin(skinId);
      setLibrary(next);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleModelChange = async (nextModel: 'classic' | 'slim') => {
    setModel(nextModel);
    if (!account) return;
    try {
      const next = await api.setSkinVariant(nextModel);
      onUpdate(next);
    } catch {
      // ignore
    }
  };

  if (!account) {
    return (
      <div className="h-full flex items-center justify-center p-7 bg-[#060d1f]">
        <div className="mc-panel max-w-md text-center space-y-2 p-6 rounded-[3px]">
          <h2 className="font-display text-xl font-bold text-white">Primero inicia sesión</h2>
          <p className="text-xs text-[#92a8cf]">
            Conecta tu cuenta de Microsoft o crea una cuenta CalvosCraft para gestionar tu biblioteca de skins.
          </p>
        </div>
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col overflow-hidden p-7 gap-4 bg-[#060d1f]">
      {/* Header */}
      <div className="flex items-start justify-between gap-4 border-b border-[#1c3561] pb-3.5 shrink-0">
        <div>
          <h1 className="font-display text-2xl font-extrabold text-white tracking-tight">
            Aspectos y Biblioteca de Skins
          </h1>
          <p className="text-xs text-[#92a8cf] mt-0.5">
            Guarda todas las skins que quieras y cambia entre ellas en 1 clic.{' '}
            <strong className="text-white">Visibles para todos (Java y Bedrock)</strong> en CalvosCraft.
          </p>
        </div>
        <div className="flex items-center gap-2.5 shrink-0">
          <div className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-[3px] bg-[#1b2b18] border border-[#3c8527] text-[#8be372] text-[11px] font-extrabold uppercase tracking-wide">
            <Eye className="w-3.5 h-3.5" /> Visible para todos
          </div>
          <button
            onClick={() => setShowAddForm((v) => !v)}
            className="btn-oro px-4 py-1.5 rounded-[3px] font-bold text-xs uppercase tracking-wide inline-flex items-center gap-1.5 cursor-pointer"
          >
            <Plus className="w-4 h-4" />
            <span>Nueva skin</span>
          </button>
        </div>
      </div>

      {error && (
        <div className="p-2.5 rounded-[3px] bg-[#2a1215] border border-[#b93842] text-rose-100 text-xs shrink-0">
          {error}
        </div>
      )}
      {notice && (
        <div className="p-2.5 rounded-[3px] bg-[#1a2c18] border border-[#3c8527] text-emerald-100 text-xs shrink-0">
          {notice}
        </div>
      )}

      {/* Main Split: 3D Stage (Left) + Skin Library & Add Panel (Right) */}
      <div className="grid grid-cols-12 gap-5 flex-1 min-h-0">
        {/* Left: Live 3D Skin Showcase */}
        <div className="col-span-4 mc-panel rounded-[3px] p-4 flex flex-col items-center justify-between bg-gradient-to-b from-[#102447] via-[#0a1830] to-[#050b1a] min-h-0">
          <div className="w-full flex items-center justify-between text-[11px] font-bold text-[#92a8cf]">
            <span>Aspecto actual</span>
            <div className="flex gap-1 bg-[#050b1a] p-0.5 rounded-[3px] border border-[#24406f]">
              <button
                onClick={() => setAnim('walk')}
                className={`px-2 py-0.5 rounded-[2px] text-[10px] cursor-pointer ${
                  anim === 'walk' ? 'bg-[#2a2e38] text-[#f5c542]' : 'text-[#92a8cf]'
                }`}
              >
                Caminar
              </button>
              <button
                onClick={() => setAnim('idle')}
                className={`px-2 py-0.5 rounded-[2px] text-[10px] cursor-pointer ${
                  anim === 'idle' ? 'bg-[#2a2e38] text-[#f5c542]' : 'text-[#92a8cf]'
                }`}
              >
                Quieto
              </button>
            </div>
          </div>

          <div className="flex-1 flex items-center justify-center min-h-0">
            <SkinViewer3D
              skinUrl={previewUrl}
              model={model}
              animation={anim}
              width={235}
              height={305}
            />
          </div>

          <div className="w-full space-y-2.5 border-t border-[#1c3561] pt-3">
            <div className="text-center text-xs font-bold text-white truncate">
              {account.username}
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              <button
                onClick={() => handleModelChange('classic')}
                className={`py-1.5 rounded-[3px] text-[11px] font-bold border cursor-pointer transition ${
                  model === 'classic'
                    ? 'bg-[#253b1f] border-[#4aa331] text-white'
                    : 'bg-[#060d1f] border-[#24406f] text-[#92a8cf]'
                }`}
              >
                Clásico (Steve)
              </button>
              <button
                onClick={() => handleModelChange('slim')}
                className={`py-1.5 rounded-[3px] text-[11px] font-bold border cursor-pointer transition ${
                  model === 'slim'
                    ? 'bg-[#253b1f] border-[#4aa331] text-white'
                    : 'bg-[#060d1f] border-[#24406f] text-[#92a8cf]'
                }`}
              >
                Fino (Alex)
              </button>
            </div>
          </div>
        </div>

        {/* Right: Add Skin Drawer + Saved Skin Library Grid */}
        <div className="col-span-8 flex flex-col gap-4 min-h-0">
          {/* Quick Add Bar (always accessible or expanded via "Nueva skin") */}
          {showAddForm && (
            <div className="mc-panel p-4 rounded-[3px] space-y-3 shrink-0 border-[#f5c542]/50">
              <div className="flex items-center justify-between">
                <span className="text-xs font-extrabold uppercase tracking-wider text-[#f5c542]">
                  Añadir nueva skin a la biblioteca
                </span>
                <button
                  onClick={() => setShowAddForm(false)}
                  className="text-[#92a8cf] hover:text-white cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>

              <input
                type="text"
                placeholder="Nombre para guardarla (opcional, ej. Traje de Gala)"
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                maxLength={32}
                className="w-full px-3 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
              />

              <div className="grid grid-cols-12 gap-2.5">
                <button
                  type="button"
                  onClick={handleUploadFile}
                  disabled={busy}
                  className="col-span-5 btn-oro py-2 px-3 rounded-[3px] font-bold text-xs inline-flex items-center justify-center gap-1.5 cursor-pointer"
                >
                  {busy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Upload className="w-3.5 h-3.5" />}
                  <span>Subir archivo .PNG</span>
                </button>

                <form onSubmit={handleCopyFromNick} className="col-span-7 flex gap-2">
                  <div className="relative flex-1">
                    <Search className="w-3.5 h-3.5 text-[#6b7280] absolute left-2.5 top-1/2 -translate-y-1/2" />
                    <input
                      type="text"
                      placeholder="O copiar de jugador (ej. ItsNkrow)"
                      value={nickSearch}
                      onChange={(e) => setNickSearch(e.target.value)}
                      maxLength={16}
                      className="w-full pl-8 pr-2.5 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
                    />
                  </div>
                  <button
                    type="submit"
                    disabled={busy || nickSearch.trim().length < 3}
                    className="btn-stone px-3.5 py-2 rounded-[3px] font-bold text-xs inline-flex items-center gap-1.5 cursor-pointer"
                  >
                    <UserCheck className="w-3.5 h-3.5 text-[#5eb344]" />
                    <span>Importar</span>
                  </button>
                </form>
              </div>
            </div>
          )}

          {/* Skin Library Container */}
          <div className="mc-panel rounded-[3px] flex flex-col flex-1 min-h-0">
            <div className="px-4 py-2.5 border-b border-[#1c3561] bg-[#0d1f3d] flex items-center justify-between shrink-0">
              <span className="text-[11px] font-extrabold uppercase tracking-wider text-[#d1d5db] flex items-center gap-2">
                <Shirt className="w-3.5 h-3.5 text-[#f5c542]" />
                Tu Biblioteca ({library.length} {library.length === 1 ? 'skin guardada' : 'skins guardadas'})
              </span>
              {!showAddForm && (
                <div className="flex items-center gap-2">
                  <button
                    onClick={handleUploadFile}
                    disabled={busy}
                    className="text-[11px] font-bold text-[#f5c542] hover:underline inline-flex items-center gap-1 cursor-pointer"
                  >
                    <Upload className="w-3 h-3" /> Subir PNG
                  </button>
                  <span className="text-[#3a3f4d]">·</span>
                  <button
                    onClick={() => setShowAddForm(true)}
                    className="text-[11px] font-bold text-[#5eb344] hover:underline inline-flex items-center gap-1 cursor-pointer"
                  >
                    <Search className="w-3 h-3" /> Copiar de jugador
                  </button>
                </div>
              )}
            </div>

            <div className="p-4 overflow-y-auto flex-1">
              <div className="grid grid-cols-3 gap-3.5">
                {/* New Skin Tile (just like Mojang Launcher!) */}
                <button
                  onClick={() => setShowAddForm(true)}
                  className="min-h-[188px] rounded-[3px] border border-dashed border-[#2d5291] hover:border-[#f5c542] bg-[#081329] hover:bg-[#191c24] flex flex-col items-center justify-center gap-2 p-4 transition cursor-pointer group"
                >
                  <div className="w-11 h-11 rounded-[3px] bg-[#12264a] border border-[#2b4d82] group-hover:border-[#f5c542] flex items-center justify-center transition">
                    <Plus className="w-6 h-6 text-[#92a8cf] group-hover:text-[#f5c542]" />
                  </div>
                  <span className="text-xs font-bold text-[#d1d5db] group-hover:text-white">
                    Añadir skin
                  </span>
                  <span className="text-[10px] text-[#7b8394] text-center">
                    Subir PNG o copiar de un nick
                  </span>
                </button>

                {/* Saved Skins Cards */}
                {library.map((item) => {
                  const active = isSameSkin(account.skin, item.skin);
                  const bodyThumb = item.skin.mojang_nick
                    ? `https://mc-heads.net/body/${encodeURIComponent(item.skin.mojang_nick)}/90`
                    : localPreviews[item.id] || item.skin.url || '/img/app-icon-64.png';

                  return (
                    <div
                      key={item.id}
                      className={`rounded-[3px] border p-3 flex flex-col justify-between gap-2 transition relative ${
                        active
                          ? 'bg-[#1c261b] border-[#5eb344]'
                          : 'bg-[#09152b] border-[#24406f] hover:border-[#4b5263]'
                      }`}
                    >
                      {/* Top row: Name + Edit/Delete */}
                      <div className="flex items-center justify-between gap-1">
                        {renamingId === item.id ? (
                          <div className="flex items-center gap-1 flex-1 min-w-0">
                            <input
                              type="text"
                              value={renameDraft}
                              onChange={(e) => setRenameDraft(e.target.value)}
                              maxLength={32}
                              className="w-full px-1.5 py-0.5 rounded-[2px] bg-[#050b1a] border border-[#f5c542] text-[11px] text-white"
                              autoFocus
                            />
                            <button
                              onClick={() => handleRename(item.id)}
                              className="p-1 text-[#5eb344] hover:text-white cursor-pointer"
                            >
                              <Check className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        ) : (
                          <>
                            <span
                              title={item.name}
                              className="text-xs font-bold text-white truncate"
                            >
                              {item.name}
                            </span>
                            <div className="flex items-center gap-0.5 shrink-0">
                              <button
                                title="Renombrar"
                                onClick={() => {
                                  setRenamingId(item.id);
                                  setRenameDraft(item.name);
                                }}
                                className="p-1 rounded-[2px] text-[#7b8394] hover:text-[#f5c542] cursor-pointer"
                              >
                                <Pencil className="w-3 h-3" />
                              </button>
                              <button
                                title="Borrar de la biblioteca"
                                onClick={() => handleDelete(item.id)}
                                className="p-1 rounded-[2px] text-[#7b8394] hover:text-[#ff6b6b] cursor-pointer"
                              >
                                <Trash2 className="w-3 h-3" />
                              </button>
                            </div>
                          </>
                        )}
                      </div>

                      {/* Center: Miniature Skin Body Render */}
                      <div className="h-24 flex items-center justify-center bg-[#050b1a]/70 rounded-[2px] border border-[#1c3561] py-1.5">
                        <img
                          src={bodyThumb}
                          alt={item.name}
                          onError={(e) => {
                            (e.currentTarget as HTMLImageElement).src = '/img/app-icon-64.png';
                          }}
                          className="h-20 w-auto object-contain drop-shadow"
                          style={{ imageRendering: 'pixelated' }}
                        />
                      </div>

                      {/* Bottom: Model tag + Equip button */}
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[10px] font-bold uppercase text-[#92a8cf]">
                          {item.skin.variant === 'slim' ? 'Alex' : 'Steve'}
                        </span>
                        {active ? (
                          <span className="px-2.5 py-1 rounded-[2px] bg-[#3c8527] text-white text-[11px] font-extrabold uppercase">
                            En uso
                          </span>
                        ) : (
                          <button
                            onClick={() => handleEquip(item.id)}
                            className="btn-stone px-3 py-1 rounded-[2px] text-[11px] font-bold cursor-pointer"
                          >
                            Usar
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
