import { useId, useLayoutEffect, useState } from 'react';
import { Check, Eye, EyeOff, Loader2 } from 'lucide-react';
import { api } from '../lib/api';
import type { AccountAction, AccountForm, AccountsSnapshot } from '../lib/types';
import { DiscordLink } from './DiscordButton';
import type { Speech } from './Ivy';
import { Notice, Segmented } from './ui';

const NAME = /^[A-Za-z0-9_]{3,16}$/;
const MIN_PASSWORD = 4; // Las mismas medidas que el servidor
const MAX_PASSWORD = 64;

type Field = 'name' | 'password' | null;

interface Props {
  start: AccountForm;
  onSay: (speech: Speech) => void;
  onDone: (snap: AccountsSnapshot, text: string) => void;
}

/** Lo que dice Ivy según lo que se esté rellenando. */
function speechFor({ register, known, name, field, visible, matched, forgotten, error }: {
  register: boolean;
  known: boolean;
  name: string;
  field: Field;
  visible: boolean;
  matched: boolean;
  forgotten: boolean;
  error: boolean;
}): Speech {
  if (error) return { text: 'Casi.\nLee el aviso y lo corregimos.', gesture: 'point' };
  if (field === 'password') {
    if (visible) return { text: 'Ojo, que ahora se ve la contraseña.' };
    if (register && matched) return { text: '¡Coinciden!\nY no he mirado, palabra.', covered: true };
    return { text: register ? 'Elige una que no uses en otros sitios.\nYo no miro.' : 'Escríbela sin prisa, que yo no miro.', covered: true };
  }
  if (forgotten) return { text: 'Le pasa a cualquiera.\nPide ayuda en Discord.', gesture: 'nod' };
  if (register) return known ? { text: 'Encantada,', name, gesture: 'nod' } : { text: '¡Qué bien, gente nueva!\n¿Cómo te llamas?', gesture: 'wave' };
  return known ? { text: 'Hola de nuevo,', name, gesture: 'nod' } : { text: '¡Hola de nuevo!\nRecuérdame tu nombre.', gesture: 'wave' };
}

function PasswordField({
  label,
  value,
  onChange,
  visible,
  onToggle,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  visible: boolean;
  /** Sin esto, la casilla no lleva el botón para mostrarla */
  onToggle?: () => void;
}) {
  const id = useId();
  const title = visible ? 'Ocultar contraseña' : 'Mostrar contraseña';
  return (
    <div className="min-w-0">
      <label htmlFor={id} className="block text-sm font-bold">
        {label}
      </label>
      <div className="relative mt-2">
        <input
          id={id}
          data-field="password"
          type={visible ? 'text' : 'password'}
          required
          minLength={MIN_PASSWORD}
          maxLength={MAX_PASSWORD}
          spellCheck={false}
          autoComplete="off"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className={`campo ${onToggle ? '!pr-12' : ''}`}
        />
        {onToggle && (
          <button
            type="button"
            onClick={onToggle}
            title={title}
            aria-label={title}
            className="absolute right-1.5 inset-y-0 w-10 flex items-center justify-center text-suave hover:text-white"
          >
            {visible ? <EyeOff className="w-5 h-5" /> : <Eye className="w-5 h-5" />}
          </button>
        )}
      </div>
    </div>
  );
}

/** Lo que se pide, con una marca cuando ya se cumple. */
function Rule({ met, children }: { met: boolean; children: string }) {
  return (
    <li className={`flex items-center gap-1.5 transition-colors ${met ? 'text-verde' : 'text-suave'}`}>
      <span className={`w-4 h-4 rounded-full border-2 flex items-center justify-center shrink-0 ${met ? 'border-verde bg-verde text-noche' : 'border-linea'}`}>
        {met && <Check className="w-3 h-3" strokeWidth={4} />}
      </span>
      {children}
    </li>
  );
}

/** Iniciar sesión o registrarse con una cuenta de CalvosCraft. */
export function CalvosForm({ start, onSay, onDone }: Props) {
  const [action, setAction] = useState(start.action);
  const [name, setName] = useState(start.username);
  const [password, setPassword] = useState('');
  const [repeat, setRepeat] = useState('');
  const [visible, setVisible] = useState(false);
  const [forgotten, setForgotten] = useState(false);
  const [field, setField] = useState<Field>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const register = action === 'register';
  const username = name.trim();
  const known = NAME.test(username);
  const matched = password.length >= MIN_PASSWORD && password === repeat;

  useLayoutEffect(() => {
    onSay(speechFor({ register, known, name: username, field, visible, matched, forgotten, error: !!error }));
  }, [onSay, register, known, username, field, visible, matched, forgotten, error]);

  const change = (next: AccountAction) => {
    setAction(next);
    setField(null);
    setForgotten(false);
    setRepeat('');
    setError(null);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setError(null);
    if (register && password !== repeat) {
      setError('Las contraseñas no coinciden.');
      return;
    }
    setBusy(true);
    try {
      const snap = await api.addCalvosAccount(username, password, action, start.replaces);
      onDone(
        snap,
        register
          ? `Datos guardados. La cuenta ${username} se creará en el servidor al pulsar «Jugar».`
          : `Datos guardados. El servidor comprobará la contraseña de ${username} al pulsar «Jugar».`,
      );
    } catch (err) {
      setError(String(err));
      setBusy(false);
    }
  };

  return (
    <form
      onSubmit={handleSubmit}
      onInput={() => setError(null)}
      onFocus={(e) => e.target instanceof HTMLInputElement && setField(e.target.dataset.field === 'password' ? 'password' : 'name')}
      className="flex-1 flex flex-col gap-5 baja:gap-3.5"
    >
      <Segmented
        wide
        label="Qué quieres hacer"
        value={action}
        onChange={change}
        options={[
          { id: 'login', label: 'Iniciar sesión' },
          { id: 'register', label: 'Registrarse' },
        ]}
      />

      <label className="block text-sm font-bold">
        Nombre de jugador
        <input
          autoFocus
          type="text"
          required
          pattern="\s*[A-Za-z0-9_]{3,16}\s*"
          title="Entre 3 y 16 letras sin tilde, números o guiones bajos"
          maxLength={16}
          spellCheck={false}
          autoComplete="off"
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="campo mt-2"
        />
        <span className="block mt-1.5 text-[13px] font-medium text-suave">
          {register ? 'Entre 3 y 16 letras sin tilde, números o guiones bajos.' : 'Escríbelo igual que al registrarte, con sus mayúsculas.'}
        </span>
      </label>

      {register ? (
        <div>
          <div className="grid grid-cols-2 gap-4">
            <PasswordField label="Contraseña" value={password} onChange={setPassword} visible={visible} onToggle={() => setVisible((v) => !v)} />
            <PasswordField label="Repite la contraseña" value={repeat} onChange={setRepeat} visible={visible} />
          </div>
          <ul className="flex flex-wrap gap-x-5 gap-y-1.5 mt-2.5 text-[13px]">
            <Rule met={password.length >= MIN_PASSWORD}>{`Al menos ${MIN_PASSWORD} caracteres`}</Rule>
            <Rule met={password.length > 0 && password === repeat}>Las dos coinciden</Rule>
          </ul>
        </div>
      ) : (
        <div>
          <PasswordField label="Contraseña" value={password} onChange={setPassword} visible={visible} onToggle={() => setVisible((v) => !v)} />
          <button
            type="button"
            aria-expanded={forgotten}
            onClick={() => {
              setForgotten((v) => !v);
              setField(null);
            }}
            className="mt-2 text-[13px] font-bold text-cian hover:underline"
          >
            He olvidado la contraseña
          </button>
          {forgotten && (
            <p className="mt-1.5 text-[13px] text-suave leading-relaxed animate-aparece">
              Escribe en <DiscordLink>Discord</DiscordLink> con tu nombre de jugador y un administrador te ayudará.
            </p>
          )}
        </div>
      )}

      {error && (
        <Notice kind="error" onClose={() => setError(null)}>
          {error}
        </Notice>
      )}

      <div className="mt-auto flex flex-col gap-3">
        {register && !error && <p className="text-[13px] text-suave">Elige una contraseña que no uses en otros sitios.</p>}
        <button type="submit" disabled={busy} className="boton oro w-full !min-h-12 !text-base">
          {busy && <Loader2 className="w-4.5 h-4.5 animate-spin" />} {register ? 'Crear cuenta' : 'Iniciar sesión'}
        </button>
      </div>
    </form>
  );
}
