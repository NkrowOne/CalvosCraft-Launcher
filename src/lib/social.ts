import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from './api';
import type { Social, SocialAction } from './types';

const EVERY_MS = 30_000;
const RECENT_MS = 5_000;
/** Un programa anterior, sin esta función: queda la lista de este ordenador */
const OLD: Social = { account_id: null, standing: 'old', people: [], found: [], message: null };

/** La lista de amigos de la cuenta activa. Se pregunta al servidor cada 30 segundos, solo con la ventana a la vista. */
export function useSocial(accountId: string | null) {
  const [social, setSocial] = useState<Social | null>(null);
  const turn = useRef(0);
  const asked = useRef(0);

  const keep = useCallback((next: Social) => {
    // Si el servidor deja de responder, sigue a la vista la última lista de esa cuenta
    setSocial((prev) => (next.standing === 'away' && prev?.people.length && prev.account_id === next.account_id ? { ...prev, standing: 'away', message: next.message } : next));
  }, []);

  const refresh = useCallback(async () => {
    const mine = ++turn.current;
    asked.current = Date.now();
    const next = await api.getSocial().catch(() => null);
    if (mine === turn.current) keep(next ?? OLD);
  }, [keep]);

  useEffect(() => {
    setSocial(null);
    refresh();
    const again = () => {
      if (!document.hidden && Date.now() - asked.current >= EVERY_MS - 1000) refresh();
    };
    const timer = window.setInterval(again, EVERY_MS);
    document.addEventListener('visibilitychange', again);
    return () => {
      turn.current++; // Lo que se ha preguntado por la otra cuenta ya no vale
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', again);
    };
  }, [accountId, refresh]);

  /** Devuelve lo que ha contestado el servidor, o falla con el motivo. */
  const change = useCallback(
    async (action: SocialAction, who: string) => {
      const mine = ++turn.current;
      const next = await api.changeSocial(action, who);
      if (mine === turn.current) keep(next);
      return next;
    },
    [keep],
  );

  /** Al abrir el panel, salvo que se acabe de preguntar */
  const open = useCallback(() => {
    if (Date.now() - asked.current >= RECENT_MS) refresh();
  }, [refresh]);

  return { social, open, change };
}
