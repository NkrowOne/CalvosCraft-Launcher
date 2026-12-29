/**
 * Motor de música del launcher de CalvosCraft.
 * Carga `/audio/theme.mp3` en bucle con volumen máximo al 80% por defecto (0.8 * volumen)
 * para que suene agradable y nunca moleste. Se pausa automáticamente al abrir Minecraft.
 */
class LauncherMusicPlayer {
  private audio: HTMLAudioElement | null = null;
  private enabled = true;
  private volume = 80; // 0..100 (por defecto 80%)
  private pausedByGame = false;
  private hasTrack = false;
  private unlocked = false;

  init() {
    if (this.audio) return;
    const el = new Audio('/audio/theme.mp3');
    el.loop = true;
    el.preload = 'auto';
    el.volume = this.effectiveVolume();

    el.addEventListener('canplaythrough', () => {
      this.hasTrack = true;
      this.syncPlayback();
    });
    el.addEventListener('error', () => {
      this.hasTrack = false;
    });

    this.audio = el;

    // Desbloqueo automático al primer clic/tecla si el navegador bloqueó autoplay
    const unlock = () => {
      this.unlocked = true;
      this.syncPlayback();
      window.removeEventListener('pointerdown', unlock);
      window.removeEventListener('keydown', unlock);
    };
    window.addEventListener('pointerdown', unlock);
    window.addEventListener('keydown', unlock);
  }

  private effectiveVolume(): number {
    // Escala suave para que el 80% configurado sea un nivel ambiental cómodo
    return Math.max(0, Math.min(1, (this.volume / 100) * 0.8));
  }

  configure(enabled: boolean, volume: number) {
    this.enabled = enabled;
    this.volume = Math.max(0, Math.min(100, volume));
    if (this.audio) {
      this.audio.volume = this.effectiveVolume();
    }
    this.syncPlayback();
  }

  setGameRunning(running: boolean, pauseOnGame: boolean) {
    this.pausedByGame = running && pauseOnGame;
    this.syncPlayback();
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
      this.audio.volume = this.effectiveVolume();
      this.audio.play().catch(() => {
        // Esperará al primer clic si el webview bloquea autoplay
      });
    } else {
      this.audio.pause();
    }
  }
}

export const launcherMusic = new LauncherMusicPlayer();
