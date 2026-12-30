import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { ArrowLeft, Check, Copy, ExternalLink, Loader2, Pencil, Play, Plus, Trash2 } from 'lucide-react';
import { CalvosForm } from '../components/CalvosForm';
import { Ivy, type Speech } from '../components/Ivy';
import { MicrosoftLogo } from '../components/MicrosoftLogo';
import { Confirm, CopyAddress, Head, Notice, PageHeader } from '../components/ui';
import { api } from '../lib/api';
import type { Moment } from '../lib/daytime';
import type { AccountAction, AccountForm, AccountIssue, AccountsSnapshot, DeviceCodeInfo, NavTab, PublicAccount } from '../lib/types';

interface Props {
  snapshot: AccountsSnapshot;
  moment: Moment;
  /** Para llegar con el formulario ya abierto */
  initialForm: AccountForm | null;
  /** Para llegar con el acceso de Microsoft ya abierto y volver a jugar al terminar */
  reconnecting: boolean;
  onReconnected: () => void;
  onUpdate: (snap: AccountsSnapshot) => void;
  onNavigate: (tab: NavTab) => void;
}

type Step = 'list' | 'choose' | 'microsoft';

const ISSUES: Record<AccountIssue, string> = {
  wrong_password: 'El servidor no ha aceptado la contraseña',
  no_account: 'No hay ninguna cuenta con este nombre en el servidor',
  name_taken: 'Este nombre ya tiene una cuenta, con otra contraseña',
};

/** La página de Microsoft con el código ya escrito, si es la que lo admite. */
function withCode({ verification_uri, user_code }: DeviceCodeInfo) {
  return /^https:\/\/www\.microsoft\.com\/link$/.test(verification_uri) ? `${verification_uri}?otc=${encodeURIComponent(user_code)}` : verification_uri;
}

/** El formulario con el que se resuelve lo que ha dicho el servidor. */
export function formFor(account: PublicAccount, action?: AccountAction): AccountForm {
  return { action: action ?? (account.issue === 'name_taken' ? 'register' : 'login'), username: account.username, replaces: account.id };
}

/** Lo que dice Ivy al elegir: al pasar por una cuenta, explica para quién es. */
const CHOOSE: Record<PublicAccount['kind'] | 'none' | 'another' | 'failed', Speech> = {
  none: { text: '¡Hola! Soy Ivy.\n¿Con qué cuenta vas a jugar?', gesture: 'wave' },
  another: { text: '¡Hola!\n¿Qué cuenta quieres añadir?', gesture: 'wave' },
  failed: { text: 'Vaya, no ha salido bien.\n¿Probamos otra vez?', gesture: 'point' },
  microsoft: { text: '¿Tienes Minecraft Java?\nPues es esta: conservas tu nombre y tu skin.' },
  calvoscraft: { text: '¿No tienes Minecraft Java?\nTe basta con un nombre y una contraseña.' },
};

function AccountKindCard({ logo, text, onInterest, children }: { logo: ReactNode; text: string; onInterest: () => void; children: ReactNode }) {
  return (
    <section
      onPointerEnter={onInterest}
      onFocus={onInterest}
      className="tipo-cuenta"
    >
      <h2 className="h-13 flex items-center">{logo}</h2>
      <p className="text-[15px] text-suave leading-relaxed text-balance">{text}</p>
      <div className="flex flex-wrap gap-2.5 mt-auto pt-1">{children}</div>
    </section>
  );
}

export function AccountsPage({ snapshot, moment, initialForm, reconnecting, onReconnected, onUpdate, onNavigate }: Props) {
  const empty = snapshot.accounts.length === 0;
  const [step, setStep] = useState<Step>('list');
  const [form, setForm] = useState(initialForm);
  const view = form ? null : step === 'list' && empty ? 'choose' : step;

  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [msFlow, setMsFlow] = useState<DeviceCodeInfo | null>(null);
  const [copied, setCopied] = useState(false);
  const [opened, setOpened] = useState(false);
  const [pageFailed, setPageFailed] = useState(false);
  // Cambia al salir de la pantalla de Microsoft: lo que conteste después ya no la mueve
  const flowRef = useRef(0);

  const [renaming, setRenaming] = useState<PublicAccount | null>(null);
  const [newName, setNewName] = useState('');
  const [confirmRename, setConfirmRename] = useState(false);
  const [removing, setRemoving] = useState<PublicAccount | null>(null);

  const [interest, setInterest] = useState<PublicAccount['kind'] | null>(null);
  const [formSpeech, setFormSpeech] = useState<Speech>({ text: '' });
  const say = useCallback((speech: Speech) => setFormSpeech(speech), []);

  const stopPolling = () => {
    flowRef.current += 1;
  };
  useEffect(() => stopPolling, []);

  const go = (next: Step) => {
    stopPolling();
    setMsFlow(null);
    setOpened(false);
    setPageFailed(false);
    setInterest(null);
    setError(null);
    setNotice(null);
    setForm(null);
    setStep(next);
  };

  const openForm = (action: AccountAction) => {
    go('choose');
    setForm({ action, username: '', replaces: null });
  };

  const finish = (snap: AccountsSnapshot, text: string) => {
    go('list');
    onUpdate(snap);
    setNotice(text);
  };

  const handleMicrosoft = async () => {
    go('microsoft');
    const flow = flowRef.current;
    const cancelled = () => flow !== flowRef.current;
    try {
      const info = await api.startMicrosoftLogin();
      if (cancelled()) return;
      info.verification_uri = withCode(info);
      if (reconnecting) {
        setOpened(true);
        openUrl(info.verification_uri).catch(() => setPageFailed(true));
      }
      setMsFlow(info);
      let wait = Math.max(3, info.interval || 5);
      const deadline = Date.now() + (info.expires_in || 900) * 1000;
      while (Date.now() < deadline) {
        await new Promise((done) => window.setTimeout(done, wait * 1000));
        if (cancelled()) return;
        const { accounts, slow_down } = await api.pollMicrosoftLogin(info.device_code);
        if (accounts) {
          onUpdate(accounts);
          if (cancelled()) return;
          if (reconnecting) onReconnected();
          else finish(accounts, 'Cuenta de Microsoft conectada. Ya puedes jugar.');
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

  useEffect(() => {
    if (reconnecting) handleMicrosoft();
  }, []);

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
    <button onClick={() => go(view === 'choose' || form?.replaces ? 'list' : 'choose')} className="boton menor">
      <ArrowLeft className="w-4 h-4" /> Volver
    </button>
  );

  const title = form ? (
    <img src="/img/logo.webp" alt="Cuenta de CalvosCraft" className="h-10" />
  ) : view === 'microsoft' ? (
    <span className="flex items-center gap-3.5">
      <MicrosoftLogo className="w-8 h-8" /> Cuenta de Microsoft
    </span>
  ) : (
    'Tipo de cuenta'
  );

  const speech: Speech = form
    ? formSpeech
    : view !== 'microsoft'
      ? CHOOSE[interest ?? (error ? 'failed' : empty ? 'none' : 'another')]
      : !msFlow
        ? { text: 'Un momento, que le pido el código a Microsoft.', gesture: 'nod' }
        : pageFailed
          ? { text: 'La página no se ha abierto. Copia la dirección y pégala en tu navegador.', gesture: 'point' }
          : opened
            ? { text: 'Termina en el navegador. En cuanto Microsoft me avise, seguimos.', gesture: 'nod' }
            : { text: 'Aquí tienes tu código.\nPulsa «Abrir página» y sigue los pasos.', gesture: 'point' };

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
      <div className={`min-h-full mx-auto p-7 flex flex-col gap-5 ${view === 'list' ? 'max-w-4xl' : 'max-w-5xl'}`}>
        {view !== 'list' && (
          <>
            <PageHeader title={title}>{back}</PageHeader>
            {!form && alerts}
            <div className="panel con-ivy">
              <Ivy moment={moment} speech={speech} />

              <div key={form ? 'form' : view} className="min-w-0 p-7 baja:p-5 flex flex-col gap-5 animate-aparece">
                {view === 'choose' && (
                  <>
                    <AccountKindCard
                      logo={
                        <>
                          <MicrosoftLogo className="w-10 h-10 mr-3.5" />
                          <span className="font-display text-2xl font-extrabold">Cuenta de Microsoft</span>
                        </>
                      }
                      text="Si adquiriste Minecraft Java, usa tu cuenta. Conservas el nombre y la skin."
                      onInterest={() => setInterest('microsoft')}
                    >
                      <button onClick={handleMicrosoft} className="boton">
                        Iniciar sesión con Microsoft
                      </button>
                    </AccountKindCard>
                    <AccountKindCard
                      logo={<img src="/img/logo.webp" alt="Cuenta de CalvosCraft" className="h-13" />}
                      text="Si no tienes Minecraft Java, basta con un nombre y una contraseña."
                      onInterest={() => setInterest('calvoscraft')}
                    >
                      <button onClick={() => openForm('login')} className="boton">
                        Iniciar sesión
                      </button>
                      <button onClick={() => openForm('register')} className="boton">
                        Registrarse
                      </button>
                    </AccountKindCard>
                  </>
                )}

                {view === 'microsoft' && (
                  <>
                    {pageFailed && msFlow && (
                      <CopyAddress
                        title="No se ha podido abrir la página"
                        text="Copia la dirección, pégala en tu navegador e introduce el código."
                        address={msFlow.verification_uri}
                        onClose={() => setPageFailed(false)}
                      />
                    )}
                    {msFlow ? (
                      <ol className="flex-1 flex flex-col gap-7">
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
                              setOpened(true);
                              openUrl(msFlow.verification_uri).catch(() => setPageFailed(true));
                            }}
                            className="boton oro mt-2.5"
                          >
                            <ExternalLink className="w-4.5 h-4.5" /> Abrir página
                          </button>
                        </li>
                        <li className="mt-auto pt-5 border-t border-linea flex items-center gap-2.5 text-sm text-suave" role="status">
                          <Loader2 className="w-4.5 h-4.5 animate-spin" /> Esperando la confirmación de Microsoft…
                        </li>
                      </ol>
                    ) : (
                      <p className="flex items-center gap-2.5 text-sm" role="status">
                        <Loader2 className="w-5 h-5 animate-spin text-oro" /> Solicitando el código a Microsoft…
                      </p>
                    )}
                  </>
                )}

                {form && <CalvosForm start={form} onSay={say} onDone={finish} />}
              </div>
            </div>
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
                          <p className={`text-[13px] ${acc.issue ? 'text-rojo' : 'text-suave'}`}>
                            {acc.issue ? ISSUES[acc.issue] : acc.kind === 'microsoft' ? 'Cuenta de Microsoft' : acc.has_password ? 'Cuenta de CalvosCraft' : 'Cuenta de CalvosCraft, sin contraseña guardada'}
                          </p>
                        </div>
                        {acc.issue && (
                          <button onClick={() => setForm(formFor(acc))} className="boton oro">
                            Corregir
                          </button>
                        )}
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
