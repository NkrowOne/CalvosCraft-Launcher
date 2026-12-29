/**
 * Motor de música del launcher de CalvosCraft.
 * Reproduce por turnos los temas de `TRACKS` (AAC-LC 112 kbps, a unos -15,5 LUFS) y, tras el último,
 * vuelve al primero. Todos deben tener la misma sonoridad para que el volumen no salte entre ellos;
 * volumen inicial al 30% y fade-in / fade-out cortos de exactamente 0,6 s (600 ms)
 * al iniciar, pausar, silenciar o detener.
 */
const TRACKS = ['/audio/theme.m4a', '/audio/theme2.m4a', '/audio/theme3.m4a', '/audio/theme4.m4a'];
const FADE_MS = 600;

class LauncherMusicPlayer {
  private audio: HTMLAudioElement | null = null;
  private enabled = true;
  private volume = 30; // 0..100 (por defecto 30%)
  private pausedByGame = false;
  private hasTrack = false;
  private fadeTimer: number | null = null;
  private track = 0;
  private failures = 0; // temas seguidos que no se han podido cargar
  private sources = new Map<number, Promise<string>>();

  init() {
    if (this.audio) return;
    const el = new Audio();
    el.preload = 'auto';
    el.volume = 0;

    el.addEventListener('canplaythrough', () => {
      this.hasTrack = true;
      this.failures = 0;
      this.syncPlayback();
    });
    // Si un tema falla, suena el siguiente; si fallan todos, no se insiste
    el.addEventListener('error', () => {
      this.failures++;
      if (this.failures < TRACKS.length) void this.next();
      else this.hasTrack = false;
    });
    el.addEventListener('ended', () => void this.next());

    this.audio = el;
    void this.load();

    // Desbloqueo automático al primer clic/tecla si el webview bloquea autoplay
    const unlock = () => {
      this.syncPlayback();
      window.removeEventListener('pointerdown', unlock);
      window.removeEventListener('keydown', unlock);
    };
    window.addEventListener('pointerdown', unlock);
    window.addEventListener('keydown', unlock);
  }

  /** Pasa al tema siguiente. `canplaythrough` lo pone en marcha si la música sigue activada. */
  private next() {
    this.track = (this.track + 1) % TRACKS.length;
    return this.load();
  }

  private async load() {
    const url = await this.source(this.track);
    if (this.audio) this.audio.src = url;
    // El tema siguiente se prepara ya, para que el cambio no tenga espera
    void this.source((this.track + 1) % TRACKS.length);
  }

  /**
   * Cada tema se guarda entero en memoria. Tauri no sirve trozos sueltos de un archivo, y sin eso
   * volver al principio depende de lo que conserve cada sistema.
   */
  private source(track: number): Promise<string> {
    let source = this.sources.get(track);
    if (!source) {
      source = this.fetchTrack(TRACKS[track]);
      this.sources.set(track, source);
    }
    return source;
  }

  private async fetchTrack(url: string): Promise<string> {
    try {
      const response = await fetch(url);
      if (!response.ok) throw new Error(String(response.status));
      return URL.createObjectURL(await response.blob());
    } catch {
      return url;
    }
  }

  private effectiveVolume(): number {
    return Math.max(0, Math.min(1, (this.volume / 100) * 0.8));
  }

  private fadeTo(target: number, durationMs = FADE_MS, pauseAtZero = false) {
    if (!this.audio) return;
    if (this.fadeTimer) {
      window.clearInterval(this.fadeTimer);
      this.fadeTimer = null;
    }
    const start = this.audio.volume;
    const steps = 20;
    const stepMs = Math.max(16, Math.round(durationMs / steps));
    let current = 0;

    this.fadeTimer = window.setInterval(() => {
      if (!this.audio) return;
      current++;
      const ratio = Math.min(1, current / steps);
      this.audio.volume = Math.max(0, Math.min(1, start + (target - start) * ratio));
      if (ratio >= 1) {
        if (this.fadeTimer) window.clearInterval(this.fadeTimer);
        this.fadeTimer = null;
        if (pauseAtZero && target === 0) {
          this.audio.pause();
        }
      }
    }, stepMs);
  }

  configure(enabled: boolean, volume: number) {
    this.enabled = enabled;
    this.volume = Math.max(0, Math.min(100, volume));
    this.syncPlayback();
  }

  setGameRunning(running: boolean) {
    this.pausedByGame = running;
    this.syncPlayback();
  }

  stop() {
    if (!this.audio || this.audio.paused) return;
    this.fadeTo(0, FADE_MS, true);
  }

  isPlaying(): boolean {
    return Boolean(this.audio && !this.audio.paused && this.enabled && !this.pausedByGame);
  }

  trackLoaded(): boolean {
    return this.hasTrack;
  }

  private syncPlayback() {
    if (!this.audio) return;
    if (this.enabled && !this.pausedByGame && this.volume > 0) {
      const target = this.effectiveVolume();
      if (this.audio.paused) {
        this.audio.volume = 0;
        this.audio
          .play()
          .then(() => this.fadeTo(target, FADE_MS, false))
          .catch(() => {
            // Esperará al primer clic si el webview bloquea autoplay
          });
      } else {
        this.fadeTo(target, FADE_MS, false);
      }
    } else if (!this.audio.paused) {
      this.fadeTo(0, FADE_MS, true);
    }
  }
}

export const launcherMusic = new LauncherMusicPlayer();
