import { Play, User, Shirt, Layers, Settings } from 'lucide-react';
import type { NavTab, PublicAccount } from '../lib/types';

interface Props {
  tab: NavTab;
  onSelect: (t: NavTab) => void;
  account: PublicAccount | null;
  updateAvailable: boolean;
}

const NAV_ITEMS: { id: NavTab; label: string; icon: typeof Play }[] = [
  { id: 'play', label: 'CalvosCraft', icon: Play },
  { id: 'accounts', label: 'Cuentas', icon: User },
  { id: 'skin', label: 'Aspecto 3D', icon: Shirt },
  { id: 'addons', label: 'Shaders y Mods', icon: Layers },
  { id: 'settings', label: 'Ajustes', icon: Settings },
];

export function Sidebar({ tab, onSelect, account, updateAvailable }: Props) {
  const avatarUrl = account
    ? `https://mc-heads.net/avatar/${encodeURIComponent(
        account.skin.mojang_nick || account.username,
      )}/64`
    : '/img/app-icon-64.png';

  return (
    <aside className="w-56 bg-[#071226] border-r border-[#1c3561] flex flex-col justify-between shrink-0">
      <div>
        {/* Top Account Selector (Mojang layout + CalvosCraft navy/gold) */}
        <button
          onClick={() => onSelect('accounts')}
          className="w-full px-4 py-3.5 border-b border-[#1c3561] bg-[#0b1b36] hover:bg-[#10254a] flex items-center gap-3 text-left transition cursor-pointer group"
        >
          <img
            src={avatarUrl}
            alt={account?.username || 'Cuenta'}
            onError={(e) => {
              (e.currentTarget as HTMLImageElement).src = '/img/app-icon-64.png';
            }}
            className="w-9 h-9 rounded-[3px] border border-[#30538f] bg-[#050b1a] shrink-0 shadow"
            style={{ imageRendering: 'pixelated' }}
          />
          <div className="min-w-0 flex-1">
            <div className="text-sm font-bold text-white truncate group-hover:text-[#f5c542] transition">
              {account ? account.username : 'Iniciar sesión'}
            </div>
            <div className="text-[11px] font-medium text-[#8ea5cc] truncate">
              {account
                ? account.kind === 'microsoft'
                  ? 'Cuenta Microsoft'
                  : account.has_password
                  ? 'CalvosCraft · Auto-login'
                  : 'Cuenta CalvosCraft'
                : 'Pulsa para entrar'}
            </div>
          </div>
        </button>

        {/* Navigation Links */}
        <nav className="py-3 px-2.5 space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelect(item.id)}
                className={`w-full flex items-center gap-3 px-3 py-2.5 rounded-[3px] text-[13px] font-bold transition relative cursor-pointer ${
                  active
                    ? 'bg-[#13294f] text-white shadow-[inset_0_0_0_1px_#2d5291]'
                    : 'text-[#9bb0d4] hover:bg-[#0e2040] hover:text-white'
                }`}
              >
                {active && (
                  <span className="absolute left-0 top-1.5 bottom-1.5 w-[3px] bg-[#f5c542]" />
                )}
                <Icon
                  className={`w-4 h-4 shrink-0 ${
                    active ? 'text-[#f5c542]' : 'text-[#6c86b5]'
                  }`}
                />
                <span>{item.label}</span>
                {item.id === 'play' && updateAvailable && (
                  <span className="ml-auto text-[10px] font-extrabold uppercase px-1.5 py-0.5 rounded-[2px] bg-[#f5c542] text-[#211502]">
                    Nuevo
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom CalvosCraft Emblem Footer */}
      <div className="p-3.5 border-t border-[#1c3561] bg-[#060f20]">
        <div className="flex items-center gap-2.5">
          <img
            src="/img/app-icon-64.png"
            alt="CalvosCraft"
            className="w-8 h-8 rounded-[3px] border border-[#2d5291] shrink-0"
          />
          <div className="min-w-0">
            <div className="text-xs font-extrabold text-[#f5c542] tracking-tight truncate">
              CalvosCraft
            </div>
            <div className="text-[10px] text-[#7c94bf] truncate">
              Alojado por Nubimio.com
            </div>
          </div>
        </div>
      </div>
    </aside>
  );
}
