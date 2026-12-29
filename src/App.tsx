import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { openPath } from '@tauri-apps/plugin-opener';
import { DownloadCloud, RefreshCw } from 'lucide-react';
import { Sidebar } from './components/Sidebar';
import { Titlebar } from './components/Titlebar';
import { PlayPage } from './pages/PlayPage';
import { AccountsPage } from './pages/AccountsPage';
import { SkinPage } from './pages/SkinPage';
import { AddonsPage } from './pages/AddonsPage';
import { SettingsPage } from './pages/SettingsPage';
import { api, isTauri } from './lib/api';
import { launcherMusic } from './lib/audio';
import type {
  AccountsSnapshot,
  LaunchProgress,
  LauncherSettings,
  LauncherUpdateInfo,
  ModpackStatus,
  NavTab,
  ServerStatus,
  SystemInfo,
  UpdaterProgress,
} from './lib/types';

export default function App() {
  const [tab, setTab] = useState<NavTab>('play');
  const [sysInfo, setSysInfo] = useState<SystemInfo | null>(null);
  const [server, setServer] = useState<ServerStatus | null>(null);
  const [accounts, setAccounts] = useState<AccountsSnapshot>({
    accounts: [],
    active_account_id: null,
  });
  const [settings, setSettings] = useState<LauncherSettings | null>(null);
  const [modpack, setModpack] = useState<ModpackStatus | null>(null);
  const [activeShader, setActiveShader] = useState<string | null>(null);

  const [launcherUpdate, setLauncherUpdate] = useState<LauncherUpdateInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdaterProgress | null>(null);

  const [launching, setLaunching] = useState(false);
  const [gameRunning, setGameRunning] = useState(false);
  const [progress, setProgress] = useState<LaunchProgress | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [logs, setLogs] = useState<string[]>([]);

  const activeAccount =
    accounts.accounts.find((a) => a.id === accounts.active_account_id) || null;

  useEffect(() => {
    launcherMusic.init();

    api.getSystemInfo().then(setSysInfo).catch(() => {});
    api.getAccounts().then(setAccounts).catch(() => {});
    api
      .getSettings()
      .then((s) => {
        setSettings(s);
        launcherMusic.configure(s.music_enabled, s.music_volume);
      })
      .catch(() => {});
    api.checkModpack().then(setModpack).catch(() => {});
    api
      .listAddons('shader')
      .then((list) => setActiveShader(list.find((s) => s.active)?.filename || null))
      .catch(() => {});

    // Auto-check and automatically download newer launcher versions in the background
    if (isTauri) {
      api
        .checkLauncherUpdate()
        .then((info) => {
          if (info.update_available && info.download_url) {
            setLauncherUpdate(info);
            api.downloadLauncherUpdate(info).catch(() => {});
          }
        })
        .catch(() => {});
    }

    const refreshPing = () => api.getServerStatus().then(setServer).catch(() => {});
    refreshPing();
    const timer = window.setInterval(refreshPing, 30_000);

    if (!isTauri) {
      return () => window.clearInterval(timer);
    }

    const unlistenProgress = listen<LaunchProgress>('launch-progress', (ev) => {
      setProgress(ev.payload);
    });
    const unlistenUpdate = listen<UpdaterProgress>('launcher-update-progress', (ev) => {
      setUpdateProgress(ev.payload);
    });
    const unlistenLog = listen<string>('game-log', (ev) => {
      setLogs((prev) => [...prev.slice(-400), ev.payload]);
    });
    const unlistenExit = listen<number>('game-exit', (ev) => {
      setGameRunning(false);
      setLaunching(false);
      setLogs((prev) => [...prev, `[CalvosCraft] El juego se cerró (código ${ev.payload}).`]);
    });

    return () => {
      window.clearInterval(timer);
      unlistenProgress.then((fn) => fn());
      unlistenUpdate.then((fn) => fn());
      unlistenLog.then((fn) => fn());
      unlistenExit.then((fn) => fn());
    };
  }, []);

  // Sync music pause/resume when Minecraft starts or closes
  useEffect(() => {
    if (!settings) return;
    launcherMusic.configure(settings.music_enabled, settings.music_volume);
    launcherMusic.setGameRunning(gameRunning, settings.music_pause_on_game);
  }, [settings, gameRunning]);

  const handleLaunch = async (forceRepair = false) => {
    setLaunchError(null);
    setLaunching(true);
    setProgress({ stage: 'init', message: 'Preparando CalvosCraft...', percent: 0.02 });
    setLogs([]);
    try {
      await api.launchGame(forceRepair);
      setLaunching(false);
      setGameRunning(true);
      api.checkModpack().then(setModpack).catch(() => {});
    } catch (err) {
      setLaunching(false);
      setGameRunning(false);
      setLaunchError(String(err));
    }
  };

  const handleSaveSettings = async (next: LauncherSettings) => {
    await api.saveSettings(next);
    setSettings(next);
    launcherMusic.configure(next.music_enabled, next.music_volume);
  };

  const handleToggleAutoConnect = async () => {
    if (!settings) return;
    await handleSaveSettings({ ...settings, auto_connect: !settings.auto_connect });
  };

  const handleToggleMusic = async () => {
    if (!settings) return;
    await handleSaveSettings({ ...settings, music_enabled: !settings.music_enabled });
  };

  const handleOpenGameFolder = () => {
    if (sysInfo?.game_dir) {
      openPath(sysInfo.game_dir).catch(() => {});
    }
  };

  const handleApplyLauncherUpdate = () => {
    launcherMusic.stop();
    api.applyLauncherUpdate().catch((err) => setLaunchError(String(err)));
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-[#060d1f] text-[#e9ecf5] overflow-hidden">
      <Titlebar
        version={sysInfo?.launcher_version || '1.0.0'}
        musicEnabled={settings?.music_enabled ?? true}
        onToggleMusic={handleToggleMusic}
      />

      {launcherUpdate && updateProgress && (
        <div className="bg-[#0d2247] border-b border-[#325b9e] px-4 py-1.5 flex items-center justify-between gap-4 text-xs shrink-0 z-40">
          <div className="flex items-center gap-2 min-w-0">
            {updateProgress.status === 'ready' ? (
              <RefreshCw className="w-3.5 h-3.5 text-[#f5c542] shrink-0" />
            ) : (
              <DownloadCloud className="w-3.5 h-3.5 text-[#6ceaff] animate-pulse shrink-0" />
            )}
            <span className="font-bold text-white truncate">{updateProgress.message}</span>
          </div>
          {updateProgress.status === 'ready' ? (
            <button
              onClick={handleApplyLauncherUpdate}
              className="btn-oro px-3 py-1 rounded-[2px] text-[11px] font-extrabold uppercase tracking-wide cursor-pointer shrink-0"
            >
              Reiniciar y actualizar a v{launcherUpdate.latest_version}
            </button>
          ) : (
            <div className="w-36 h-1.5 bg-[#050b1a] border border-[#24406f] overflow-hidden shrink-0">
              <div
                className="h-full bg-[#f5c542] transition-all duration-200"
                style={{ width: `${Math.round(updateProgress.percent * 100)}%` }}
              />
            </div>
          )}
        </div>
      )}

      <div className="flex-1 flex min-h-0">
        <Sidebar
          tab={tab}
          onSelect={setTab}
          account={activeAccount}
          updateAvailable={Boolean(modpack?.update_available)}
          onOpenGameFolder={handleOpenGameFolder}
        />

        <main className="flex-1 min-w-0 bg-[#060d1f] relative overflow-hidden">
          {tab === 'play' && (
            <PlayPage
              account={activeAccount}
              server={server}
              modpack={modpack}
              settings={settings}
              activeShader={activeShader}
              launching={launching}
              gameRunning={gameRunning}
              progress={progress}
              error={launchError}
              onLaunch={handleLaunch}
              onNavigate={setTab}
              onToggleAutoConnect={handleToggleAutoConnect}
              onOpenGameFolder={handleOpenGameFolder}
            />
          )}

          {tab === 'accounts' && (
            <AccountsPage snapshot={accounts} onUpdate={setAccounts} />
          )}

          {tab === 'skin' && (
            <SkinPage account={activeAccount} onUpdate={setAccounts} />
          )}

          {tab === 'addons' && (
            <AddonsPage onShaderChanged={setActiveShader} />
          )}

          {tab === 'settings' && settings && (
            <SettingsPage
              settings={settings}
              sysInfo={sysInfo}
              logs={logs}
              onSave={handleSaveSettings}
              onRepairModpack={() => {
                setTab('play');
                handleLaunch(true);
              }}
            />
          )}
        </main>
      </div>
    </div>
  );
}
