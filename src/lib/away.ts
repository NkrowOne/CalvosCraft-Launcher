import { useEffect, useState } from 'react';

/** Si la ventana está en segundo plano: no se anima, para no gastar mientras se juega o se usa otro programa. */
export function useAway(): boolean {
  const [away, setAway] = useState(false);
  useEffect(() => {
    const check = () => setAway(document.hidden || !document.hasFocus());
    window.addEventListener('focus', check);
    window.addEventListener('blur', check);
    document.addEventListener('visibilitychange', check);
    return () => {
      window.removeEventListener('focus', check);
      window.removeEventListener('blur', check);
      document.removeEventListener('visibilitychange', check);
    };
  }, []);
  return away;
}
