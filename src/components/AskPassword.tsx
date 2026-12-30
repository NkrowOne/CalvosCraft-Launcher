import { useEffect, useRef, useState } from 'react';
import { Eye, EyeOff, Loader2, X } from 'lucide-react';
import type { AccountAction, PublicAccount } from '../lib/types';

interface Props {
  account: PublicAccount;
  onSave: (password: string) => Promise<void>;
  /** Abre el formulario de la cuenta para iniciar sesión o registrarse con otros datos */
  onCorrect: (action: AccountAction) => void;
  onCancel: () => void;
}

/** Aparece al pulsar «Jugar» si falta la contraseña o si el servidor no ha aceptado la cuenta la última vez. */
export function AskPassword({ account, onSave, onCorrect, onCancel }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [password, setPassword] = useState('');
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);

  const { username, issue } = account;
  const [title, text] = {
    none: ['Contraseña de la cuenta', `Introduce la contraseña de ${username}. Quedará guardada en este ordenador.`],
    wrong_password: ['La contraseña no es correcta', `El servidor no ha aceptado la contraseña de ${username}. Introdúcela de nuevo.`],
    name_taken: [`${username} ya tiene una cuenta`, 'Si es tuya, introduce su contraseña. Si no, regístrate con otro nombre.'],
    no_account: [
      `No existe la cuenta ${username}`,
      'Comprueba que el nombre esté escrito igual que al registrarte, con sus mayúsculas. Si aún no tienes cuenta, regístrate.',
    ],
  }[issue ?? 'none'];

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onSave(password);
    } catch (err) {
      setError(String(err));
      setBusy(false);
    }
  };

  return (
    <dialog
      ref={ref}
      onCancel={onCancel}
      aria-labelledby="pide-clave"
      className="panel m-auto w-[min(30rem,90vw)] p-7 text-texto backdrop:bg-noche/75 animate-aparece"
    >
      <div className="flex items-start justify-between gap-4">
        <h2 id="pide-clave" className="font-display text-xl font-extrabold min-w-0 break-words">
          {title}
        </h2>
        <button type="button" onClick={onCancel} title="Cerrar" aria-label="Cerrar" className="icono shrink-0 -mt-1 -mr-1.5">
          <X className="w-5 h-5" />
        </button>
      </div>
      <p className="text-sm text-suave mt-2 leading-relaxed">{text}</p>

      {issue === 'no_account' ? (
        <div className="flex justify-end gap-2.5 mt-6">
          <button type="button" onClick={() => onCorrect('register')} className="boton">
            Registrarse
          </button>
          <button type="button" autoFocus onClick={() => onCorrect('login')} className="boton oro">
            Corregir el nombre
          </button>
        </div>
      ) : (
        <form onSubmit={handleSubmit} className="mt-5">
          <div className="relative">
            <input
              autoFocus
              type={visible ? 'text' : 'password'}
              aria-label="Contraseña"
              required
              minLength={4}
              maxLength={64}
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className="campo !pr-13"
            />
            <button
              type="button"
              onClick={() => setVisible((v) => !v)}
              title={visible ? 'Ocultar contraseña' : 'Mostrar contraseña'}
              aria-label={visible ? 'Ocultar contraseña' : 'Mostrar contraseña'}
              className="absolute right-1.5 inset-y-0 w-10 flex items-center justify-center text-suave hover:text-white"
            >
              {visible ? <EyeOff className="w-5 h-5" /> : <Eye className="w-5 h-5" />}
            </button>
          </div>
          {error && (
            <p role="alert" className="text-sm text-rojo mt-2">
              {error}
            </p>
          )}
          <div className="flex justify-end gap-2.5 mt-6">
            {issue === 'name_taken' ? (
              <button type="button" onClick={() => onCorrect('register')} className="boton">
                Elegir otro nombre
              </button>
            ) : (
              <button type="button" onClick={onCancel} className="boton">
                Cancelar
              </button>
            )}
            <button type="submit" disabled={busy} className="boton oro">
              {busy && <Loader2 className="w-4.5 h-4.5 animate-spin" />} {issue ? 'Iniciar sesión y jugar' : 'Guardar y jugar'}
            </button>
          </div>
        </form>
      )}
    </dialog>
  );
}
