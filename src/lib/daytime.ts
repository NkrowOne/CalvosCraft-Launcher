import { useEffect, useState } from 'react';

export type Moment = 'dia' | 'noche';

/** Si el reloj de este ordenador va adelantado por el horario de verano. Donde no se cambia la hora, nunca. */
function isSummerTime(date: Date): boolean {
  const year = date.getFullYear();
  const winter = Math.max(new Date(year, 0, 1).getTimezoneOffset(), new Date(year, 6, 1).getTimezoneOffset());
  return date.getTimezoneOffset() < winter;
}

/**
 * De día, de 7:00 a 19:30 en horario de invierno y de 7:00 a 21:00 en el de verano. El juego sigue la misma regla en su
 * pantalla de carga (PantallaCarga.java, en Calvoscraft).
 */
export function momentAt(date: Date): Moment {
  const minutes = date.getHours() * 60 + date.getMinutes();
  return minutes >= 7 * 60 && minutes < (isSummerTime(date) ? 21 * 60 : 19 * 60 + 30) ? 'dia' : 'noche';
}

/** El momento según el reloj del ordenador. Cambia solo si el launcher sigue abierto al llegar la hora. */
export function useMoment(): Moment {
  const [moment, setMoment] = useState(() => momentAt(new Date()));
  useEffect(() => {
    const timer = window.setInterval(() => setMoment(momentAt(new Date())), 30_000);
    return () => window.clearInterval(timer);
  }, []);
  return moment;
}

/** Las imágenes de noche llevan el momento en el nombre; las de día, no. */
export function landscape(place: string, moment: Moment, layer: string): string {
  return `/img/fondos/${place}${moment === 'noche' ? '-noche' : ''}-${layer}.webp`;
}
