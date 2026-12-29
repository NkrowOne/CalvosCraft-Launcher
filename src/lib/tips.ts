import { Coins, Gift, Hammer, House, MessageCircleQuestion, Package, Skull, type LucideIcon } from 'lucide-react';

export interface Tip {
  /** La tecla que se pulsa o, si no hay ninguna, el dibujo que la sustituye */
  mark: string | LucideIcon;
  text: string;
}

/** Lo que se lee mientras se abre el juego. Las teclas son las de serie del modpack (modpack/LEEME.md, en Calvoscraft). */
export const TIPS: Tip[] = [
  { mark: 'M', text: 'Abre el mapa. Con la tecla H marcas un punto para volver a él.' },
  { mark: Gift, text: 'Ivy te entrega un regalo cada día en la plaza de la ciudad.' },
  { mark: 'X', text: 'Mantenla pulsada para hablar por el chat de voz.' },
  { mark: Hammer, text: 'Abre el baúl morado de tu parcela para construir en modo creativo.' },
  { mark: 'B', text: 'Abre el menú de gestos de tu personaje.' },
  { mark: House, text: 'Tu primera parcela es gratuita. Elígela paseando por la ciudad.' },
  { mark: 'R', text: 'Púlsala sobre un objeto del inventario para ver cómo se fabrica.' },
  { mark: Coins, text: 'Candela compra cosechas y minerales en el mercado de la plaza.' },
  { mark: 'Z', text: 'Amplía el minimapa.' },
  { mark: MessageCircleQuestion, text: 'Los vecinos con un signo «!» tienen una misión para ti.' },
  { mark: 'N', text: 'Silencia tu micrófono o vuelve a activarlo.' },
  { mark: Package, text: 'Escribe /baul en la ciudad para abrir tu baúl personal.' },
  { mark: Skull, text: 'Si mueres, tu tumba conserva tus objetos durante 8 minutos.' },
];
