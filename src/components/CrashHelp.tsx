import { useState } from 'react';
import { Check, Copy, RotateCw, Settings, Sparkles, Wrench } from 'lucide-react';
import { api } from '../lib/api';
import type { Crash, CrashCause, NavTab } from '../lib/types';
import { Notice } from './ui';

type Action = 'settings' | 'addons' | 'repair' | 'shader';

const HELP: Record<CrashCause, { title: string; text: string; action?: Action }> = {
  memory: {
    title: 'El juego se ha quedado sin memoria',
    text: 'Aumenta la memoria asignada en Ajustes. Si ya está al máximo, elige la calidad «Rendimiento».',
    action: 'settings',
  },
  'too-much-memory': {
    title: 'El ordenador no tiene tanta memoria libre',
    text: 'Cierra otros programas o reduce la memoria asignada en Ajustes.',
    action: 'settings',
  },
  disk: { title: 'No queda espacio en el disco', text: 'Libera espacio en el disco y vuelve a abrir el juego.' },
  mods: {
    title: 'Uno de los mods que has añadido no es compatible',
    text: 'Desactiva en Extras los últimos mods que añadiste y vuelve a abrir el juego.',
    action: 'addons',
  },
  shader: {
    title: 'El shader ha provocado un error',
    text: 'Desactívalo y vuelve a abrir el juego. Después puedes probar otro en Extras.',
    action: 'shader',
  },
  graphics: {
    title: 'La tarjeta gráfica ha provocado un error',
    text: 'Actualiza los controladores desde la página del fabricante: NVIDIA, AMD o Intel. Después, reinicia el ordenador.',
  },
  files: {
    title: 'Hay archivos del juego dañados o incompletos',
    text: 'La reparación los descarga de nuevo. Tus partidas y tus extras se conservan.',
    action: 'repair',
  },
  unknown: {
    title: 'El juego se ha cerrado de forma inesperada',
    text: 'Vuelve a abrirlo. Si ocurre otra vez, copia el informe y pégalo en el Discord de CalvosCraft para que podamos ayudarte.',
  },
};

interface Props {
  crash: Crash;
  onLaunch: (forceRepair?: boolean) => void;
  onNavigate: (tab: NavTab) => void;
  onClose: () => void;
}

/** Por qué se ha cerrado el juego y el botón que lo resuelve. */
export function CrashHelp({ crash, onLaunch, onNavigate, onClose }: Props) {
  const [copied, setCopied] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const { title, text, action } = HELP[crash.cause] ?? HELP.unknown;

  const copy = () =>
    navigator.clipboard.writeText(crash.report).then(
      () => setCopied(true),
      () => setFailed('No se ha podido copiar el informe.'),
    );
  const withoutShader = () =>
    api.activateShader(null).then(
      () => onLaunch(false),
      (err) => setFailed(String(err)),
    );

  return (
    <Notice kind="error" onClose={onClose}>
      <p className="font-bold">{title}</p>
      <p className="text-[13px] mt-0.5">
        {failed ?? (copied ? 'Informe copiado. Pégalo en el Discord de CalvosCraft para que podamos ayudarte.' : text)}
      </p>
      <div className="flex flex-wrap gap-2.5 mt-2.5">
        {action === 'settings' && (
          <button onClick={() => onNavigate('settings')} className="boton menor">
            <Settings className="w-4 h-4" /> Abrir Ajustes
          </button>
        )}
        {action === 'addons' && (
          <button onClick={() => onNavigate('addons')} className="boton menor">
            <Sparkles className="w-4 h-4" /> Abrir Extras
          </button>
        )}
        {action === 'repair' && (
          <button onClick={() => onLaunch(true)} className="boton menor">
            <Wrench className="w-4 h-4" /> Reparar y jugar
          </button>
        )}
        {action === 'shader' && (
          <button onClick={withoutShader} className="boton menor">
            <Sparkles className="w-4 h-4" /> Desactivar y jugar
          </button>
        )}
        {(!action || action === 'settings' || action === 'addons') && (
          <button onClick={() => onLaunch(false)} className="boton menor">
            <RotateCw className="w-4 h-4" /> Reintentar
          </button>
        )}
        <button onClick={copy} className="boton menor">
          {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />} {copied ? 'Copiado' : 'Copiar informe'}
        </button>
      </div>
    </Notice>
  );
}
