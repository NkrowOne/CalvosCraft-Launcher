/**
 * Motor de música del launcher de CalvosCraft.
 * Carga `/audio/theme.m4a` (AAC-LC 112 kbps normalizado a -16 LUFS) en bucle,
 * volumen inicial al 30% y fade-in / fade-out cortos de exactamente 0,6 s (600 ms)
 * al iniciar, pausar, silenciar o detener.
 */
const FADE_MS = 600;

class LauncherMusicPlayer {
  private audio: HTMLAudioElement | null = null;
  private enabled = true;
  private volume = 30; // 0..100 (por defecto 30%)
  private pausedByGame = false;
  private hasTrack = false;
  private fadeTimer: number | null = null;

  init() {
    if (this.audio) return;
    const el = new Audio('/audio/theme.m4a');
    el.loop = true;
    el.preload = 'auto';
    el.volume = 0;

    el.addEventListener('canplaythrough', () => {
      this.hasTrack = true;
      this.syncPlayback();
    });
    el.addEventListener('error', () => {
      this.hasTrack = false;
    });

    this.audio = el;

    // Desbloqueo automático al primer clic/tecla si el webview bloquea autoplay
    const unlock = () => {
      this.syncPlayback();
      window.removeEventListener('pointerdown', unlock);
      window.removeEventListener('keydown', unlock);
    };
    window.addEventListener('pointerdown', unlock);
    window.addEventListener('keydown', unlock);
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

  setGameRunning(running: boolean, pauseOnGame: boolean) {
    this.pausedByGame = running && pauseOnGame;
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
