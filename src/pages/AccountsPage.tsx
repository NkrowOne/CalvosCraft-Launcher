import { useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { ArrowLeft, Check, Copy, ExternalLink, Eye, EyeOff, KeyRound, Loader2, Pencil, Play, Plus, ShieldCheck, Trash2 } from 'lucide-react';
import { Confirm, CopyAddress, Head, Notice, PageHeader } from '../components/ui';
import { api } from '../lib/api';
import type { AccountsSnapshot, DeviceCodeInfo, NavTab, PublicAccount } from '../lib/types';

interface Props {
  snapshot: AccountsSnapshot;
  onUpdate: (snap: AccountsSnapshot) => void;
  onNavigate: (tab: NavTab) => void;
}

type Step = 'list' | 'choose' | 'microsoft' | 'create';

export function AccountsPage({ snapshot, onUpdate, onNavigate }: Props) {
  const empty = snapshot.accounts.length === 0;
  const [step, setStep] = useState<Step>('list');
  const view: Step = step === 'list' && empty ? 'choose' : step;

  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [repeat, setRepeat] = useState('');
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [msFlow, setMsFlow] = useState<DeviceCodeInfo | null>(null);
  const [copied, setCopied] = useState(false);
  const [pageFailed, setPageFailed] = useState(false);
  // Cambia al salir de la pantalla de Microsoft: lo que conteste después ya no la mueve
  const flowRef = useRef(0);

  const [renaming, setRenaming] = useState<PublicAccount | null>(null);
  const [newName, setNewName] = useState('');
  const [confirmRename, setConfirmRename] = useState(false);
  const [removing, setRemoving] = useState<PublicAccount | null>(null);

  const stopPolling = () => {
    flowRef.current += 1;
  };
  useEffect(() => stopPolling, []);

  const go = (next: Step) => {
    stopPolling();
    setMsFlow(null);
    setError(null);
    setNotice(null);
    setStep(next);
  };

  const finish = (snap: AccountsSnapshot, text: string) => {
    go('list');
    onUpdate(snap);
    setNotice(text);
  };

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (password !== repeat) {
      setError('Las contraseñas no coinciden.');
      return;
    }
    setBusy(true);
    try {
      const next = await api.addCalvosAccount(username.trim(), password);
      setUsername('');
      setPassword('');
      setRepeat('');
      finish(next, 'Cuenta guardada. Ya puedes jugar.');
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleMicrosoft = async () => {
    go('microsoft');
    const flow = flowRef.current;
    const cancelled = () => flow !== flowRef.current;
    try {
      const info = await api.startMicrosoftLogin();
      if (cancelled()) return;
      setMsFlow(info);
      let wait = Math.max(3, info.interval || 5);
      const deadline = Date.now() + (info.expires_in || 900) * 1000;
      while (Date.now() < deadline) {
        await new Promise((done) => window.setTimeout(done, wait * 1000));
        if (cancelled()) return;
        const { accounts, slow_down } = await api.pollMicrosoftLogin(info.device_code);
        if (accounts) {
          onUpdate(accounts);
          if (!cancelled()) finish(accounts, 'Cuenta de Microsoft conectada. Ya puedes jugar.');
          return;
        }
        if (slow_down) wait += 5;
      }
      throw 'El código ha caducado. Solicita uno nuevo.';
    } catch (err) {
      if (cancelled()) return;
      go(empty ? 'choose' : 'list');
      setError(String(err));
    }
  };

  const copyCode = async () => {
    if (!msFlow) return;
    await navigator.clipboard.writeText(msFlow.user_code).then(
      () => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2500);
      },
      () => {},
    );
  };

  const handleRename = async () => {
    if (!renaming) return;
    setConfirmRename(false);
    setError(null);
    try {
      onUpdate(await api.renameCalvosAccount(renaming.id, newName.trim()));
      setRenaming(null);
      setNotice('Nombre actualizado.');
    } catch (err) {
      setError(String(err));
    }
  };

  const handleRemove = async () => {
    if (!removing) return;
    const id = removing.id;
    setRemoving(null);
    try {
      onUpdate(await api.removeAccount(id));
    } catch (err) {
      setError(String(err));
    }
  };

  const back = !(empty && view === 'choose') && view !== 'list' && (
    <button onClick={() => go(view === 'choose' ? 'list' : 'choose')} className="boton menor">
      <ArrowLeft className="w-4 h-4" /> Volver
    </button>
  );

  const alerts = (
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

  return (
    <div className="escenario h-full overflow-y-auto">
      <div className="min-h-full max-w-4xl mx-auto p-7 flex flex-col gap-5">
        {view === 'choose' && (
          <>
            <PageHeader title="Tipo de cuenta">{back}</PageHeader>
            {alerts}
            <div className="grid grid-cols-2 gap-5">
              {[
                {
                  icon: ShieldCheck,
                  title: 'Cuenta de Microsoft',
                  text: 'Para quienes tienen Minecraft Java. Conserva el nombre y la skin.',
                  action: 'Conectar',
                  run: handleMicrosoft,
                  color: 'text-verde',
                },
                {
                  icon: KeyRound,
                  title: 'Cuenta de CalvosCraft',
                  text: 'Para quienes no tienen Minecraft Java. Requiere un nombre y una contraseña.',
                  action: 'Crear cuenta',
                  run: () => go('create'),
                  color: 'text-oro',
                },
              ].map((o) => (
                <button
                  key={o.title}
                  onClick={o.run}
                  className="panel group p-7 text-left flex flex-col gap-3 hover:border-azul hover:bg-panel transition"
                >
                  <o.icon className={`w-11 h-11 ${o.color}`} />
                  <span className="font-display text-2xl font-extrabold mt-1">{o.title}</span>
                  <span className="text-[15px] text-suave leading-relaxed flex-1">{o.text}</span>
                  <span className="boton mt-3 self-start">{o.action}</span>
                </button>
              ))}
            </div>
          </>
        )}

        {view === 'microsoft' && (
          <>
            <PageHeader title="Cuenta de Microsoft">{back}</PageHeader>
            {alerts}
            <div className="panel p-7 max-w-xl">
              {msFlow && pageFailed && (
                <CopyAddress
                  title="No se ha podido abrir la página"
                  text="Copia la dirección, pégala en tu navegador e introduce el código."
                  address={msFlow.verification_uri}
                  onClose={() => setPageFailed(false)}
                />
              )}
              {msFlow ? (
                <ol className="flex flex-col gap-6">
                  <li>
                    <p className="font-bold">1. Copia el código</p>
                    <button
                      onClick={copyCode}
                      title="Copiar código"
                      className="mt-2.5 w-full flex items-center justify-between gap-4 px-5 py-3.5 rounded-xl bg-[#071127] border-2 border-linea hover:border-oro transition"
                    >
                      <span className="font-mono text-3xl font-extrabold tracking-[0.18em] text-oro">{msFlow.user_code}</span>
                      <span className="flex items-center gap-2 text-sm font-bold">
                        {copied ? <Check className="w-5 h-5 text-verde" /> : <Copy className="w-5 h-5" />}
                        {copied ? 'Copiado' : 'Copiar'}
                      </span>
                    </button>
                  </li>
                  <li>
                    <p className="font-bold">2. Introdúcelo en la página de Microsoft</p>
                    <button
                      onClick={() => {
                        copyCode();
                        openUrl(msFlow.verification_uri).catch(() => setPageFailed(true));
                      }}
                      className="boton oro mt-2.5"
                    >
                      <ExternalLink className="w-4.5 h-4.5" /> Abrir página
                    </button>
                  </li>
                  <li className="flex items-center gap-2.5 text-sm text-suave" role="status">
                    <Loader2 className="w-4.5 h-4.5 animate-spin" /> Esperando la confirmación de Microsoft…
                  </li>
                </ol>
              ) : (
                <p className="flex items-center gap-2.5 text-sm" role="status">
                  <Loader2 className="w-5 h-5 animate-spin text-oro" /> Solicitando el código a Microsoft…
                </p>
              )}
            </div>
          </>
        )}

        {view === 'create' && (
          <>
            <PageHeader title="Cuenta de CalvosCraft">{back}</PageHeader>
            {alerts}
            <form onSubmit={handleCreate} className="panel p-7 max-w-xl flex flex-col gap-5">
              <label className="block text-sm font-bold">
                Nombre de jugador
                <input
                  autoFocus
                  type="text"
                  required
                  pattern="[A-Za-z0-9_]{3,16}"
                  title="Entre 3 y 16 letras, números o guiones bajos"
                  maxLength={16}
                  spellCheck={false}
                  autoComplete="off"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  className="campo mt-2"
                />
                <span className="block mt-1.5 text-[13px] font-medium text-suave">Entre 3 y 16 letras o números, sin espacios.</span>
              </label>
              <div className="grid grid-cols-2 gap-4">
                <label className="block text-sm font-bold">
                  Contraseña
                  <input
                    type={visible ? 'text' : 'password'}
                    required
                    minLength={4}
                    maxLength={64}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    className="campo mt-2"
                  />
                </label>
                <label className="block text-sm font-bold">
                  Confirmar contraseña
                  <input
                    type={visible ? 'text' : 'password'}
                    required
                    minLength={4}
                    maxLength={64}
                    value={repeat}
                    onChange={(e) => setRepeat(e.target.value)}
                    className="campo mt-2"
                  />
                </label>
              </div>
              <div className="flex items-center justify-between gap-4 mt-1">
                <button type="button" onClick={() => setVisible((v) => !v)} className="flex items-center gap-2 text-sm font-bold text-suave hover:text-white">
                  {visible ? <EyeOff className="w-5 h-5" /> : <Eye className="w-5 h-5" />}
                  {visible ? 'Ocultar contraseña' : 'Mostrar contraseña'}
                </button>
                <button type="submit" disabled={busy} className="boton oro">
                  {busy && <Loader2 className="w-4.5 h-4.5 animate-spin" />} Crear cuenta
                </button>
              </div>
              <p className="text-[13px] text-suave border-t border-linea pt-4">
                Si ya tienes cuenta en el servidor, introduce el mismo nombre y la misma contraseña.
              </p>
            </form>
          </>
        )}

        {view === 'list' && (
          <>
            <PageHeader title="Cuentas">
              <button onClick={() => go('choose')} className="boton">
                <Plus className="w-5 h-5" /> Añadir cuenta
              </button>
              <button onClick={() => onNavigate('play')} className="boton verde">
                <Play className="w-4.5 h-4.5 fill-current" /> Continuar
              </button>
            </PageHeader>
            {alerts}
            <ul className="flex flex-col gap-3">
              {snapshot.accounts.map((acc) => {
                const active = acc.id === snapshot.active_account_id;
                const editing = renaming?.id === acc.id;
                return (
                  <li key={acc.id} className={`panel p-4 flex items-center gap-4 ${active ? 'border-2 border-verde' : ''}`}>
                    <Head nick={acc.skin.mojang_nick || acc.username} className="w-13 h-13" />
                    {editing ? (
                      <form
                        className="flex-1 flex items-center gap-2.5"
                        onSubmit={(e) => {
                          e.preventDefault();
                          if (newName.trim() !== acc.username) setConfirmRename(true);
                          else setRenaming(null);
                        }}
                      >
                        <input
                          autoFocus
                          aria-label="Nombre nuevo"
                          required
                          pattern="[A-Za-z0-9_]{3,16}"
                          title="Entre 3 y 16 letras, números o guiones bajos"
                          maxLength={16}
                          value={newName}
                          onChange={(e) => setNewName(e.target.value)}
                          className="campo max-w-64"
                        />
                        <button type="submit" className="boton oro">
                          Guardar
                        </button>
                        <button type="button" onClick={() => setRenaming(null)} className="boton">
                          Cancelar
                        </button>
                      </form>
                    ) : (
                      <>
                        <div className="flex-1 min-w-0">
                          <p className="font-display text-lg font-extrabold truncate">{acc.username}</p>
                          <p className="text-[13px] text-suave">
                            {acc.kind === 'microsoft' ? 'Cuenta de Microsoft' : acc.has_password ? 'Cuenta de CalvosCraft' : 'Cuenta de CalvosCraft, sin contraseña guardada'}
                          </p>
                        </div>
                        {active ? (
                          <span className="flex items-center gap-1.5 text-sm font-bold text-verde pr-1">
                            <Check className="w-5 h-5" /> En uso
                          </span>
                        ) : (
                          <button onClick={() => api.selectAccount(acc.id).then(onUpdate, (err) => setError(String(err)))} className="boton">
                            Usar
                          </button>
                        )}
                        {acc.kind === 'calvoscraft' && (
                          <button
                            title="Cambiar nombre"
                            aria-label={`Cambiar nombre de ${acc.username}`}
                            onClick={() => {
                              setRenaming(acc);
                              setNewName(acc.username);
                            }}
                            className="icono"
                          >
                            <Pencil className="w-4.5 h-4.5" />
                          </button>
                        )}
                        <button
                          title="Quitar cuenta"
                          aria-label={`Quitar cuenta ${acc.username}`}
                          onClick={() => setRemoving(acc)}
                          className="icono peligro"
                        >
                          <Trash2 className="w-4.5 h-4.5" />
                        </button>
                      </>
                    )}
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>

      {removing && (
        <Confirm
          title={`¿Quitar la cuenta ${removing.username}?`}
          text="La cuenta se quitará de este ordenador. El progreso en el servidor se conserva."
          action="Quitar"
          onConfirm={handleRemove}
          onCancel={() => setRemoving(null)}
        />
      )}
      {confirmRename && renaming && (
        <Confirm
          title={`¿Cambiar ${renaming.username} por ${newName.trim()}?`}
          text="El servidor te reconocerá como un jugador nuevo, sin inventario, monedas ni parcelas. El progreso actual queda asociado al nombre anterior."
          action="Cambiar nombre"
          onConfirm={handleRename}
          onCancel={() => setConfirmRename(false)}
        />
      )}
    </div>
  );
}
