import { useEffect, useRef, useState } from 'react';
import { Eye, EyeOff, Loader2 } from 'lucide-react';

interface Props {
  username: string;
  onSave: (password: string) => Promise<void>;
  onCancel: () => void;
}

/** Aparece al pulsar «Jugar» si falta la contraseña o si el servidor no ha aceptado la que había. */
export function AskPassword({ username, onSave, onCancel }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const [password, setPassword] = useState('');
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);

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
      className="panel m-auto w-[min(29rem,90vw)] p-7 text-texto backdrop:bg-noche/75 animate-aparece"
    >
      <h2 id="pide-clave" className="font-display text-xl font-extrabold">
        Contraseña del servidor
      </h2>
      <p className="text-sm text-suave mt-2 leading-relaxed">
        Introduce la contraseña de {username}. Quedará guardada en este ordenador.
      </p>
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
          <button type="button" onClick={onCancel} className="boton">
            Cancelar
          </button>
          <button type="submit" disabled={busy} className="boton oro">
            {busy && <Loader2 className="w-4.5 h-4.5 animate-spin" />} Guardar y jugar
          </button>
        </div>
      </form>
    </dialog>
  );
}
