import { useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  Archive, Axe, Backpack, BedDouble, Bell, BookOpen, Coins, Compass, DoorOpen, ExternalLink, Gamepad2, Guitar, Hammer, Lightbulb, Map as MapIcon,
  MapPin, MonitorDown, Mountain, Music, Package, Palette, Paintbrush, Shield, Skull, Sparkles, Store, Swords, Tag, Telescope, Trophy,
  UserRound, X, type LucideIcon,
} from 'lucide-react';
import { newsKey } from '../lib/news';
import type { NewsItem, NewsSection } from '../lib/types';
import { CopyAddress } from './ui';

/** Los apartados llevan el nombre de un objeto del juego, como en su propia ventana de novedades. */
const ICONS: Record<string, LucideIcon> = {
  anvil: Hammer,
  brown_bundle: Backpack,
  brush: Paintbrush,
  'calvoscraft:arma/guitarra': Store,
  'calvoscraft:arma/medianoche': Swords,
  'calvoscraft:arma/trompeta': Guitar,
  chest: Package,
  compass: Compass,
  emerald: Coins,
  end_portal_frame: MapPin,
  filled_map: MapIcon,
  goat_horn: Bell,
  gold_ingot: Coins,
  grass_block: Mountain,
  iron_axe: Axe,
  iron_sword: Swords,
  lantern: Lightbulb,
  launcher: MonitorDown,
  music_disc_cat: Music,
  name_tag: Tag,
  nether_star: Trophy,
  oak_door: DoorOpen,
  oak_hanging_sign: Store,
  painting: Palette,
  player_head: UserRound,
  purple_shulker_box: Archive,
  recovery_compass: Skull,
  red_bed: BedDouble,
  shield: Shield,
  spyglass: Telescope,
  tnt: Gamepad2,
  writable_book: BookOpen,
  zombie_head: Skull,
};

export const newsDay = (date: string) =>
  new Date(`${date}T12:00`).toLocaleDateString('es-ES', { day: 'numeric', month: 'long' });

const PUBLISHED = 'https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/public/img/novedades/';

/** La que trae el launcher o, si es de una actualización posterior, la publicada. Sin conexión, ninguna. */
export function NewsImage({ name, className }: { name: string; className: string }) {
  const [source, setSource] = useState<'inside' | 'published' | 'none'>('inside');
  useEffect(() => setSource('inside'), [name]);
  if (source === 'none') return null;
  return (
    <img
      src={(source === 'inside' ? '/img/novedades/' : PUBLISHED) + encodeURIComponent(name)}
      onError={() => setSource(source === 'inside' ? 'published' : 'none')}
      alt=""
      className={className}
    />
  );
}

/** «Escribe `/perfil`»: lo que se escribe o se pulsa, destacado. */
function Marked({ text }: { text: string }) {
  return text.split('`').map((part, i) =>
    i % 2 ? (
      <kbd key={i} className="px-1.5 py-px rounded-md bg-noche/80 border border-linea font-sans font-bold text-[0.92em] text-oro whitespace-nowrap">
        {part}
      </kbd>
    ) : (
      part
    ),
  );
}

function Section({ section, onOpen }: { section: NewsSection; onOpen: (address: string) => void }) {
  const Icon = ICONS[section.icon] ?? Sparkles;
  return (
    <section className="rounded-xl bg-panel border border-linea overflow-hidden">
      {section.image && <NewsImage name={section.image} className="block w-full aspect-[640/300] object-cover" />}
      <div className="p-4">
        <h4 className="flex items-center gap-2.5 font-bold">
          <span className="grid place-items-center w-8 h-8 shrink-0 rounded-lg bg-panel-2 text-oro">
            <Icon aria-hidden className="w-4.5 h-4.5" />
          </span>
          {section.title}
        </h4>
        <ul className="mt-3 space-y-2 text-sm text-claro leading-relaxed">
          {section.items.map((item) => (
            <li key={item} className="relative pl-4 before:absolute before:left-0 before:top-[0.55em] before:w-1.5 before:h-1.5 before:rounded-xs before:bg-azul">
              <Marked text={item} />
            </li>
          ))}
        </ul>
        {section.link?.startsWith('https://') && (
          <button onClick={() => onOpen(section.link!)} className="boton menor mt-3">
            <ExternalLink className="w-4 h-4" /> Abrir en el navegador
          </button>
        )}
      </div>
    </section>
  );
}

/** Dos columnas igualadas: cada apartado va a la que lleva menos, así que los primeros quedan siempre arriba. */
function inColumns(sections: NewsSection[]): NewsSection[][] {
  const columns: { sections: NewsSection[]; lines: number }[] = [{ sections: [], lines: 0 }, { sections: [], lines: 0 }];
  for (const section of sections) {
    const column = columns[1].lines < columns[0].lines ? columns[1] : columns[0];
    column.sections.push(section);
    column.lines += (section.image ? 11 : 4) + section.items.reduce((sum, item) => sum + Math.ceil(item.length / 42) + 0.4, 0);
  }
  return columns.map((c) => c.sections);
}

/** Todas las actualizaciones a la izquierda y, a la derecha, la elegida. */
export function NewsWindow({ items, unread, onClose }: { items: NewsItem[]; unread: boolean; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const page = useRef<HTMLDivElement>(null);
  const [chosen, setChosen] = useState(items[0]);
  const [failedAddress, setFailedAddress] = useState<string | null>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  useEffect(() => {
    page.current?.scrollTo(0, 0); // Sin devolverlo: ya hay navegadores en los que da una promesa
  }, [chosen]);

  const open = (address: string) => openUrl(address).catch(() => setFailedAddress(address));

  return (
    <>
      <dialog
        ref={ref}
        aria-labelledby="novedades"
        onCancel={onClose}
        className="panel m-auto w-[min(64rem,92vw)] h-[min(44rem,88vh)] max-h-none max-w-none p-0 overflow-hidden bg-[#0b1937]! text-texto backdrop:bg-noche/80 animate-aparece open:flex"
      >
        <nav aria-label="Actualizaciones" className="w-60 shrink-0 flex flex-col bg-noche/60 border-r border-linea">
          <h2 id="novedades" className="font-display text-xl font-extrabold px-5 pt-5 pb-4">
            Novedades
          </h2>
          <div className="flex-1 min-h-0 overflow-y-auto px-3 pb-4 space-y-1">
            {items.map((item, i) => (
              <button
                key={newsKey(item)}
                autoFocus={i === 0}
                aria-pressed={item === chosen}
                onClick={() => setChosen(item)}
                className={`block w-full text-left px-3 py-2.5 rounded-xl transition ${item === chosen ? 'bg-panel-2 text-white' : 'text-claro hover:bg-panel/70'}`}
              >
                <span className="flex items-center gap-2 text-[13px] text-suave">
                  {newsDay(item.date)}
                  {unread && i === 0 && <span className="ml-auto px-2 rounded-full bg-oro font-bold text-[#241702]">Nuevo</span>}
                </span>
                <span className="block mt-0.5 text-[15px] font-bold leading-snug">{item.title}</span>
              </button>
            ))}
          </div>
        </nav>

        <div ref={page} tabIndex={-1} className="flex-1 min-w-0 overflow-y-auto">
          <header>
            {chosen.image && (
              <div className="relative">
                <NewsImage name={chosen.image} className="block w-full aspect-[1200/400] object-cover" />
                <span aria-hidden className="absolute inset-x-0 -bottom-px h-3/5 bg-linear-to-t from-[#0b1937] to-transparent" />
              </div>
            )}
            <div className={`relative px-6 ${chosen.image ? '-mt-14' : 'pt-6'}`}>
              <h3 className="font-display text-[28px] leading-tight font-extrabold text-balance [text-shadow:0_2px_10px_#060d1f]">{chosen.title}</h3>
              <p className="mt-2 text-[15px] text-claro leading-relaxed max-w-[60ch]">{chosen.text}</p>
              {chosen.link?.startsWith('https://') && (
                <button onClick={() => open(chosen.link!)} className="boton menor mt-3">
                  <ExternalLink className="w-4 h-4" /> Abrir en el navegador
                </button>
              )}
            </div>
          </header>
          <div className="flex items-start gap-4 px-6 py-5">
            {inColumns(chosen.sections ?? []).map((column, i) => (
              <div key={i} className="flex-1 min-w-0 space-y-4">
                {column.map((section) => (
                  <Section key={section.title} section={section} onOpen={open} />
                ))}
              </div>
            ))}
          </div>
        </div>

        <button
          onClick={onClose}
          aria-label="Cerrar"
          title="Cerrar"
          className="absolute top-3.5 right-5 grid place-items-center w-9 h-9 rounded-lg bg-noche/85 border border-linea hover:border-white transition"
        >
          <X aria-hidden className="w-5 h-5" />
        </button>
      </dialog>
      {failedAddress && (
        <CopyAddress
          title="No se ha podido abrir la página"
          text="Copia la dirección y pégala en tu navegador."
          address={failedAddress}
          onClose={() => setFailedAddress(null)}
        />
      )}
    </>
  );
}
