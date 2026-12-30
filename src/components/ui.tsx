import { useEffect, useRef, type ReactNode } from 'react';
import { AlertCircle, CheckCircle2, X } from 'lucide-react';
import { Marker } from './Marker';

export function PageHeader({ title, text, children }: { title: ReactNode; text?: string; children?: ReactNode }) {
  return (
    <header className="flex items-end justify-between gap-6 shrink-0">
      <div className="min-w-0">
        <h1 className="font-display text-[2rem] font-extrabold leading-tight tracking-tight">{title}</h1>
        {text && <p className="text-sm text-claro mt-1">{text}</p>}
      </div>
      {children && <div className="flex items-center gap-2.5 shrink-0">{children}</div>}
    </header>
  );
}

export function Notice({ kind, children, onClose }: { kind: 'ok' | 'error'; children: ReactNode; onClose?: () => void }) {
  const Icon = kind === 'ok' ? CheckCircle2 : AlertCircle;
  return (
    <div
      role={kind === 'ok' ? 'status' : 'alert'}
      className={`animate-aparece flex items-start gap-3 px-4 py-3 rounded-xl border text-sm shrink-0 ${
        kind === 'ok' ? 'bg-[#143420] border-[#3f8f4c] text-[#dcf7dc]' : 'bg-[#3b1420] border-[#c8495c] text-[#ffe1e4]'
      }`}
    >
      <Icon className="w-5 h-5 shrink-0" />
      <div className="flex-1 min-w-0 select-text break-words">{children}</div>
      {onClose && (
        <button onClick={onClose} aria-label="Cerrar aviso" className="shrink-0 opacity-80 hover:opacity-100">
          <X className="w-5 h-5" />
        </button>
      )}
    </div>
  );
}

export function Switch({ checked, onChange, label, text }: { checked: boolean; onChange: (v: boolean) => void; label: string; text?: string }) {
  return (
    <label className="flex items-center justify-between gap-6 py-2.5 cursor-pointer">
      <span className="min-w-0">
        <span className="block text-sm font-bold">{label}</span>
        {text && <span className="block text-[13px] text-suave mt-0.5">{text}</span>}
      </span>
      <input type="checkbox" role="switch" className="peer sr-only" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span
        aria-hidden
        className="relative w-12 h-7 rounded-full shrink-0 border-2 border-linea bg-noche transition peer-checked:bg-[#3b8a25] peer-checked:border-verde peer-focus-visible:outline-3 peer-focus-visible:outline-cian after:absolute after:top-0.5 after:left-0.5 after:w-5 after:h-5 after:rounded-full after:bg-white after:transition-transform peer-checked:after:translate-x-5"
      />
    </label>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
  wide = false,
}: {
  value: T;
  options: { id: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
  /** Ocupa todo el ancho, para elegir entre dos recorridos */
  wide?: boolean;
}) {
  return (
    <div role="group" aria-label={label} className={`${wide ? 'flex' : 'inline-flex'} relative isolate p-1 gap-1 rounded-xl bg-[#071127] border border-linea`}>
      <Marker className="rounded-lg bg-panel-2" />
      {options.map((o) => (
        <button
          key={o.id}
          aria-pressed={value === o.id}
          onClick={() => onChange(o.id)}
          type="button"
          className={`${wide ? 'flex-1 py-2.5 text-[15px]' : 'px-3.5 py-1.5 text-[13px]'} rounded-lg font-bold transition ${
            value === o.id ? 'text-white' : 'text-suave hover:text-white'
          }`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** Ventana de confirmación: una sola pregunta y dos botones. */
export function Confirm({
  title,
  text,
  action,
  color = 'rojo',
  onConfirm,
  onCancel,
  children,
}: {
  title: string;
  text: string;
  action: string;
  color?: 'rojo' | 'oro';
  onConfirm: () => void;
  onCancel: () => void;
  children?: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={onCancel}
      className="panel m-auto w-[min(27rem,90vw)] p-6 bg-[#0d1d40]! text-texto backdrop:bg-noche/75 animate-aparece"
    >
      <h2 className="font-display text-xl font-extrabold">{title}</h2>
      <p className="text-sm text-suave mt-2 leading-relaxed">{text}</p>
      {children}
      <div className="flex justify-end gap-2.5 mt-6">
        <button autoFocus onClick={onCancel} className="boton">
          Cancelar
        </button>
        <button onClick={onConfirm} className={`boton ${color}`}>
          {action}
        </button>
      </div>
    </dialog>
  );
}

/** Cuando no se puede abrir algo: la dirección a la vista y un botón para copiarla. */
export function CopyAddress({
  title,
  text,
  address,
  action = 'Copiar dirección',
  onClose,
}: {
  title: string;
  text: string;
  address: string;
  action?: string;
  onClose: () => void;
}) {
  return (
    <Confirm
      title={title}
      text={text}
      action={action}
      color="oro"
      onConfirm={() => navigator.clipboard.writeText(address).then(onClose, () => {})}
      onCancel={onClose}
    >
      <p className="mt-3 px-3.5 py-2.5 rounded-xl bg-[#071127] border border-linea text-[13px] font-mono break-all select-text">{address}</p>
    </Confirm>
  );
}

/** Solo para la cara: el icono ya trae sus esquinas y su marco, y redondeado otra vez se corta. */
const FACE = ['rounded-lg', '[image-rendering:pixelated]'];

/** Cara del jugador, con el icono de CalvosCraft si no se puede cargar. */
export function Head({ nick, className = 'w-10 h-10' }: { nick?: string | null; className?: string }) {
  return (
    <img
      key={nick || 'sin-cuenta'}
      src={nick ? `https://mc-heads.net/avatar/${encodeURIComponent(nick)}/64` : '/img/app-icon-64.png'}
      alt=""
      onError={(e) => {
        e.currentTarget.onerror = null;
        e.currentTarget.src = '/img/app-icon-64.png';
        e.currentTarget.classList.remove(...FACE);
      }}
      className={`${className} shrink-0 ${nick ? FACE.join(' ') : ''}`}
    />
  );
}
