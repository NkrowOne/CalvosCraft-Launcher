import { useState } from 'react';
import { Pencil } from 'lucide-react';

interface Props {
  name: string;
  onRename: (name: string) => void;
}

/** El nombre de una skin. Al pulsarlo se edita ahí mismo; Intro o pulsar fuera lo guardan y Escape lo deja como estaba. */
export function SkinName({ name, onRename }: Props) {
  const [draft, setDraft] = useState<string | null>(null);

  if (draft === null) {
    return (
      <button
        onClick={() => setDraft(name)}
        title={`${name} · Cambiar nombre`}
        aria-label={`Cambiar el nombre de ${name}`}
        className="group -mx-2 min-w-0 h-9 px-2 flex items-center gap-1.5 rounded-lg border border-transparent hover:border-linea hover:bg-[#071127] transition"
      >
        <span className="flex-1 min-w-0 truncate text-left text-sm font-bold">{name}</span>
        <Pencil className="w-3.5 h-3.5 shrink-0 text-suave group-hover:text-white" />
      </button>
    );
  }
  return (
    <input
      autoFocus
      aria-label="Nombre de la skin"
      value={draft}
      onFocus={(e) => e.target.select()}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={(e) => {
        const next = e.target.value.trim();
        setDraft(null);
        if (next && next !== name) onRename(next);
      }}
      onKeyDown={(e) => {
        if (e.key === 'Escape') setDraft(null);
        if (e.key === 'Enter') e.currentTarget.blur();
      }}
      maxLength={32}
      spellCheck={false}
      className="campo !min-h-9 !h-9 !px-2 !py-1 !text-sm font-bold"
    />
  );
}
