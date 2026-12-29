import { useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  ShieldCheck,
  KeyRound,
  Trash2,
  Check,
  Copy,
  ExternalLink,
  Pencil,
  Loader2,
  UserPlus,
} from 'lucide-react';
import { api } from '../lib/api';
import type { AccountsSnapshot, DeviceCodeInfo } from '../lib/types';

interface Props {
  snapshot: AccountsSnapshot;
  onUpdate: (snap: AccountsSnapshot) => void;
}

export function AccountsPage({ snapshot, onUpdate }: Props) {
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [passwordConfirm, setPasswordConfirm] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [msFlow, setMsFlow] = useState<DeviceCodeInfo | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);
  const pollRef = useRef<number | null>(null);

  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState('');

  useEffect(() => {
    return () => {
      if (pollRef.current) window.clearInterval(pollRef.current);
    };
  }, []);

  const handleAddCalvos = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setNotice(null);
    if (password.length < 4) {
      setError('Escribe una contraseña de al menos 4 caracteres para crear y sincronizar tu cuenta en CalvosCraft.');
      return;
    }
    if (password !== passwordConfirm) {
      setError('Las dos contraseñas no coinciden.');
      return;
    }
    setBusy(true);
    try {
      const next = await api.addCalvosAccount(username.trim(), password);
      onUpdate(next);
      setUsername('');
      setPassword('');
      setPasswordConfirm('');
      setNotice(
        '¡Cuenta CalvosCraft creada! Al pulsar Jugar se registrará/sincronizará automáticamente en minecraft.calvos.gg sin pedir /register ni /login.',
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleStartMicrosoft = async () => {
    setError(null);
    setNotice(null);
    setBusy(true);
    try {
      const info = await api.startMicrosoftLogin();
      setMsFlow(info);
      setBusy(false);

      if (pollRef.current) window.clearInterval(pollRef.current);
      const intervalMs = Math.max(3, info.interval || 5) * 1000;
      pollRef.current = window.setInterval(async () => {
        try {
          const result = await api.pollMicrosoftLogin(info.device_code);
          if (result) {
            if (pollRef.current) window.clearInterval(pollRef.current);
            pollRef.current = null;
            setMsFlow(null);
            onUpdate(result);
            setNotice('¡Cuenta de Microsoft vinculada! Entrarás directo sin contraseña.');
          }
        } catch (err) {
          if (pollRef.current) window.clearInterval(pollRef.current);
          pollRef.current = null;
          setMsFlow(null);
          setError(String(err));
        }
      }, intervalMs);
    } catch (err) {
      setBusy(false);
      setError(String(err));
    }
  };

  const cancelMsFlow = () => {
    if (pollRef.current) window.clearInterval(pollRef.current);
    pollRef.current = null;
    setMsFlow(null);
  };

  const copyAndOpenMs = async () => {
    if (!msFlow) return;
    try {
      await navigator.clipboard.writeText(msFlow.user_code);
      setCopiedCode(true);
      setTimeout(() => setCopiedCode(false), 2500);
    } catch {
      // ignore
    }
    await openUrl(msFlow.verification_uri).catch(() => {});
  };

  const handleRename = async (accountId: string) => {
    setError(null);
    try {
      const next = await api.renameCalvosAccount(accountId, renameValue.trim());
      onUpdate(next);
      setRenamingId(null);
      setNotice('Nombre de jugador actualizado.');
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="h-full overflow-y-auto p-7 space-y-6 bg-[#060d1f]">
      <div className="border-b border-[#1c3561] pb-4">
        <h1 className="font-display text-2xl font-extrabold text-white tracking-tight">
          Cuentas y Acceso
        </h1>
        <p className="text-xs text-[#92a8cf] mt-1">
          Con cuenta de Microsoft entras directo. Sin cuenta de Microsoft, regístrala aquí una vez y el launcher entra por ti sin pedir{' '}
          <code className="text-[#f5c542]">/login</code>.
        </p>
      </div>

      {error && (
        <div className="p-3 rounded-[3px] bg-[#2a1215] border border-[#b93842] text-rose-100 text-xs">
          {error}
        </div>
      )}
      {notice && (
        <div className="p-3 rounded-[3px] bg-[#1a2c18] border border-[#3c8527] text-emerald-100 text-xs">
          {notice}
        </div>
      )}

      <div className="grid grid-cols-2 gap-5">
        {/* Microsoft Account */}
        <div className="mc-panel p-5 rounded-[3px] flex flex-col justify-between gap-4">
          <div className="space-y-2">
            <div className="inline-flex items-center gap-1.5 text-[#5eb344] text-[11px] font-extrabold uppercase tracking-wider">
              <ShieldCheck className="w-3.5 h-3.5" /> Cuenta Oficial
            </div>
            <h2 className="font-display text-lg font-bold text-white">Iniciar con Microsoft</h2>
            <p className="text-xs text-[#92a8cf] leading-relaxed">
              Para jugadores con Minecraft Java comprado. Mantienes tu skin oficial y entras al instante sin contraseña.
            </p>
          </div>

          {!msFlow ? (
            <button
              onClick={handleStartMicrosoft}
              disabled={busy}
              className="btn-stone w-full py-3 rounded-[3px] font-bold text-xs uppercase tracking-wide flex items-center justify-center gap-2 cursor-pointer"
            >
              {busy ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <ShieldCheck className="w-4 h-4 text-[#5eb344]" />
              )}
              <span>Conectar cuenta de Microsoft</span>
            </button>
          ) : (
            <div className="p-4 rounded-[3px] bg-[#050b1a] border border-[#3c8527] space-y-3">
              <div className="text-xs text-[#d1d5db]">
                Abre Microsoft en tu navegador e introduce este código:
              </div>
              <div className="flex items-center justify-between px-4 py-2.5 rounded-[3px] bg-[#181b21] border border-[#2b4d82]">
                <span className="font-mono text-2xl font-extrabold tracking-widest text-[#f5c542]">
                  {msFlow.user_code}
                </span>
                <button
                  onClick={copyAndOpenMs}
                  className="text-xs font-bold text-[#f5c542] hover:underline flex items-center gap-1 cursor-pointer"
                >
                  {copiedCode ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                  {copiedCode ? 'Copiado' : 'Copiar'}
                </button>
              </div>
              <div className="flex gap-2">
                <button
                  onClick={copyAndOpenMs}
                  className="btn-oro flex-1 py-2 rounded-[3px] font-bold text-xs flex items-center justify-center gap-1.5 cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Copiar y abrir navegador
                </button>
                <button
                  onClick={cancelMsFlow}
                  className="btn-stone px-3 py-2 rounded-[3px] text-xs font-bold cursor-pointer"
                >
                  Cancelar
                </button>
              </div>
            </div>
          )}
        </div>

        {/* CalvosCraft Account */}
        <form
          onSubmit={handleAddCalvos}
          className="mc-panel p-5 rounded-[3px] flex flex-col justify-between gap-4"
        >
          <div className="space-y-3">
            <div className="inline-flex items-center gap-1.5 text-[#f5c542] text-[11px] font-extrabold uppercase tracking-wider">
              <KeyRound className="w-3.5 h-3.5" /> Sin cuenta de Microsoft
            </div>
            <h2 className="font-display text-lg font-bold text-white">Crear cuenta en CalvosCraft</h2>
            <p className="text-xs text-[#92a8cf]">
              Si no tienes Microsoft, crea aquí tu cuenta una sola vez. Al entrar se registra y sincroniza sola en{' '}
              <strong className="text-white">minecraft.calvos.gg</strong> sin pedir{' '}
              <code className="text-[#f5c542]">/register</code> ni <code className="text-[#f5c542]">/login</code>.
            </p>

            <div className="space-y-2 pt-1">
              <input
                type="text"
                required
                minLength={3}
                maxLength={16}
                placeholder="Tu nombre en el juego (ej. CalvoPro)"
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="w-full px-3.5 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
              />
              <div className="grid grid-cols-2 gap-2">
                <input
                  type="password"
                  required
                  minLength={4}
                  maxLength={64}
                  placeholder="Contraseña (mín. 4)"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="w-full px-3 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
                />
                <input
                  type="password"
                  required
                  minLength={4}
                  maxLength={64}
                  placeholder="Repite la contraseña"
                  value={passwordConfirm}
                  onChange={(e) => setPasswordConfirm(e.target.value)}
                  className="w-full px-3 py-2 rounded-[3px] bg-[#050b1a] border border-[#24406f] focus:border-[#f5c542] focus:outline-none text-xs text-white placeholder-[#6b7280]"
                />
              </div>
            </div>
          </div>

          <button
            type="submit"
            disabled={busy || username.trim().length < 3 || password.length < 4}
            className="btn-oro w-full py-3 rounded-[3px] font-bold text-xs uppercase tracking-wide flex items-center justify-center gap-2 cursor-pointer"
          >
            <UserPlus className="w-4 h-4" />
            <span>Crear y sincronizar cuenta</span>
          </button>
        </form>
      </div>

      {/* Saved Accounts */}
      <div className="space-y-3">
        <h3 className="font-display text-base font-bold text-white">Perfiles guardados</h3>
        {snapshot.accounts.length === 0 ? (
          <div className="mc-panel p-6 rounded-[3px] text-center text-xs text-[#92a8cf]">
            Todavía no hay ningún perfil guardado. Conecta Microsoft o crea una cuenta CalvosCraft arriba.
          </div>
        ) : (
          <div className="space-y-2">
            {snapshot.accounts.map((acc) => {
              const isActive = acc.id === snapshot.active_account_id;
              const avatar = `https://mc-heads.net/avatar/${encodeURIComponent(
                acc.skin.mojang_nick || acc.username,
              )}/64`;
              return (
                <div
                  key={acc.id}
                  className={`p-3.5 rounded-[3px] border flex items-center justify-between gap-4 transition ${
                    isActive
                      ? 'bg-[#12264a] border-[#5eb344]'
                      : 'bg-[#0a1830] border-[#24406f] hover:border-[#434857]'
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <img
                      src={avatar}
                      alt={acc.username}
                      onError={(e) => {
                        (e.currentTarget as HTMLImageElement).src = '/img/app-icon-64.png';
                      }}
                      className="w-10 h-10 rounded-[2px] border border-[#2d5291] bg-[#050b1a]"
                      style={{ imageRendering: 'pixelated' }}
                    />
                    <div className="min-w-0">
                      {renamingId === acc.id ? (
                        <div className="flex items-center gap-2">
                          <input
                            type="text"
                            value={renameValue}
                            onChange={(e) => setRenameValue(e.target.value)}
                            maxLength={16}
                            className="px-2.5 py-1 rounded-[2px] bg-[#050b1a] border border-[#f5c542] text-xs text-white"
                          />
                          <button
                            onClick={() => handleRename(acc.id)}
                            className="px-2.5 py-1 rounded-[2px] bg-[#3c8527] text-white text-xs font-bold cursor-pointer"
                          >
                            Guardar
                          </button>
                          <button
                            onClick={() => setRenamingId(null)}
                            className="px-2 py-1 rounded-[2px] bg-[#262932] text-xs text-[#92a8cf] cursor-pointer"
                          >
                            Cancelar
                          </button>
                        </div>
                      ) : (
                        <div className="font-display font-bold text-sm text-white flex items-center gap-2">
                          <span className="truncate">{acc.username}</span>
                          {isActive && (
                            <span className="text-[10px] font-extrabold uppercase px-1.5 py-0.5 rounded-[2px] bg-[#3c8527] text-white">
                              En uso
                            </span>
                          )}
                        </div>
                      )}
                      <div className="text-[11px] text-[#92a8cf] mt-0.5">
                        {acc.kind === 'microsoft'
                          ? 'Microsoft Oficial · Autologin verificado'
                          : acc.has_password
                          ? 'Cuenta CalvosCraft · Auto-login guardado (sin /login)'
                          : 'Cuenta CalvosCraft · Sin contraseña guardada'}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    {!isActive && (
                      <button
                        onClick={() => api.selectAccount(acc.id).then(onUpdate)}
                        className="btn-stone px-3.5 py-1.5 rounded-[3px] text-xs font-bold cursor-pointer"
                      >
                        Seleccionar
                      </button>
                    )}
                    {acc.kind === 'calvoscraft' && (
                      <button
                        title="Cambiar nombre"
                        onClick={() => {
                          setRenamingId(acc.id);
                          setRenameValue(acc.username);
                        }}
                        className="p-2 rounded-[3px] bg-[#060d1f] border border-[#24406f] text-[#92a8cf] hover:text-[#f5c542] cursor-pointer"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
                    )}
                    <button
                      title="Eliminar cuenta"
                      onClick={() => api.removeAccount(acc.id).then(onUpdate)}
                      className="p-2 rounded-[3px] bg-[#060d1f] border border-[#24406f] text-[#92a8cf] hover:text-[#ff6b6b] cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
