import { Play, Shirt, Sparkles, Settings, FolderOpen } from 'lucide-react';
import type { NavTab, PublicAccount } from '../lib/types';
import { DiscordButton } from './DiscordButton';
import { Marker } from './Marker';
import { Head } from './ui';

interface Props {
  tab: NavTab;
  onSelect: (t: NavTab) => void;
  account: PublicAccount | null;
  onOpenGameFolder: () => void;
  /** Se aparta para dejar toda la ventana a la apertura del juego */
  hidden: boolean;
}

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof Play }[] = [
  { id: 'play', label: 'Jugar', icon: Play },
  { id: 'skin', label: 'Skins', icon: Shirt },
  { id: 'addons', label: 'Extras', icon: Sparkles },
  { id: 'settings', label: 'Ajustes', icon: Settings },
];

const base =
  'w-full flex flex-col items-center gap-1.5 py-2.5 baja:py-1.5 rounded-xl text-[13px] font-bold transition focus-visible:outline-offset-0';

export function Sidebar({ tab, onSelect, account, onOpenGameFolder, hidden }: Props) {
  return (
    <aside
      inert={hidden}
      className={`relative w-[108px] px-2.5 py-4 bg-[#071127] border-r border-[#1b3460] flex flex-col gap-1.5 shrink-0 z-30 transition-transform duration-700 ease-in-out ${
        hidden ? '-translate-x-full' : ''
      }`}
    >
      <Marker className="rounded-xl bg-panel-2" />
      <img src="/img/calvos.webp" width={251} height={256} alt="Calvos" draggable={false} className="w-16 baja:w-12 h-auto mx-auto mb-1.5 baja:mb-0.5 shrink-0" />
      <nav className="flex flex-col gap-1.5" aria-label="Secciones">
        {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
          const active = tab === id;
          return (
            <button
              key={id}
              onClick={() => onSelect(id)}
              aria-current={active ? 'page' : undefined}
              className={`${base} ${active ? 'text-white' : 'text-suave hover:bg-panel hover:text-white'}`}
            >
              <Icon className={`w-6 h-6 transition-colors ${active ? 'text-oro' : ''}`} />
              {label}
            </button>
          );
        })}
      </nav>

      <DiscordButton className={`${base} mt-auto`} />
      <button
        onClick={onOpenGameFolder}
        title="Abrir la carpeta del juego"
        className={`${base} text-suave hover:bg-panel hover:text-white`}
      >
        <FolderOpen className="w-6 h-6" />
        Carpeta
      </button>
      <button
        onClick={() => onSelect('accounts')}
        aria-current={tab === 'accounts' ? 'page' : undefined}
        title={account ? `Cuenta: ${account.username}` : 'Iniciar sesión'}
        className={`${base} ${tab === 'accounts' ? 'text-white' : 'text-suave hover:bg-panel hover:text-white'}`}
      >
        <Head nick={account && (account.skin.mojang_nick || account.username)} className="w-9 h-9" />
        <span className="max-w-full px-0.5 truncate">{account ? account.username : 'Cuenta'}</span>
      </button>
    </aside>
  );
}
