import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { DownloadCloud, RefreshCw } from 'lucide-react';
import { Sidebar } from './components/Sidebar';
import { Titlebar } from './components/Titlebar';
import { AskPassword } from './components/AskPassword';
import { Installing } from './components/Installing';
import { Opening } from './components/Opening';
import { CopyAddress } from './components/ui';
import { PlayPage } from './pages/PlayPage';
import { AccountsPage, formFor } from './pages/AccountsPage';
import { SkinPage } from './pages/SkinPage';
import { AddonsPage } from './pages/AddonsPage';
import { SettingsPage } from './pages/SettingsPage';
import { api, isTauri } from './lib/api';
import { markPlayed } from './lib/news';
import { launcherMusic } from './lib/audio';
import { useMoment } from './lib/daytime';
import { connected } from './lib/friends';
import { useSocial } from './lib/social';
import { drawn, loaded } from './lib/drawn';
import { renewJavaOptions } from './lib/java';
import type {
  Crash,
  AccountForm,
  AccountsSnapshot,
  HostsIssue,
  LaunchProgress,
  LauncherSettings,
  LauncherUpdateInfo,
  ModpackStatus,
  NavTab,
  ServerStatus,
  SystemInfo,
  UpdateCheck,
  UpdaterProgress,
} from './lib/types';

/** Lo que se considera «recién abierto»: con una conexión lenta, las novedades esperan a que se pidan. */
const JUST_OPENED_MS = 20_000;

export default function App() {
  const [tab, setTab] = useState<NavTab>('play');
  const moment = useMoment();
  const [sysInfo, setSysInfo] = useState<SystemInfo | null>(null);
  const [server, setServer] = useState<ServerStatus | null>(null);
  const [players, setPlayers] = useState<string[]>([]);
  const seenPlayers = useRef(new Map<string, number>());
  const [friends, setFriends] = useState<string[]>([]);
  const [accounts, setAccounts] = useState<AccountsSnapshot>({
    accounts: [],
    active_account_id: null,
  });
  const [settings, setSettings] = useState<LauncherSettings | null>(null);
  const [modpack, setModpack] = useState<ModpackStatus | null>(null);
  const [modsProgress, setModsProgress] = useState<number | null>(null); // De 0 a 1, mientras se instalan solos
  const [modsUpdated, setModsUpdated] = useState(false);
  const checkingMods = useRef(false);

  /** Al abrir el launcher, al salir del juego y cada cierto tiempo. La primera instalación espera a «Jugar». */
  const checkMods = async () => {
    if (checkingMods.current) return;
    checkingMods.current = true;
    try {
      const status = await api.checkModpack();
      setModpack(status);
      if (!status.update_available || !status.installed_version) return;
      setModpack(await api.updateModpack());
      setModsUpdated(true);
    } catch {
      // Se instalarán al pulsar «Jugar», que sí explica los fallos
    } finally {
      setModsProgress(null);
      checkingMods.current = false;
    }
  };

  const [launcherUpdate, setLauncherUpdate] = useState<LauncherUpdateInfo | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdaterProgress | null>(null);
  const [updateCheck, setUpdateCheck] = useState<UpdateCheck>('idle');
  const updateVersion = useRef<string | null>(null); // La que se ofrece: los avisos de otra se ignoran
  const checkNumber = useRef(0);
  const touched = useRef(false); // Si ya se ha empezado a usar, no se cambia nada sin avisar

  const checkForUpdates = async () => {
    const mine = ++checkNumber.current;
    setUpdateCheck('checking');
    try {
      const info = await api.checkLauncherUpdate();
      if (mine !== checkNumber.current) return;
      updateVersion.current = info.update_available ? info.latest_version : null;
      setLauncherUpdate(info.update_available ? info : null);
      setUpdateProgress(null);
      setUpdateCheck(info.update_available ? 'idle' : 'latest');
      if (!info.update_available) return;
      await api.downloadLauncherUpdate();
      // Recién abierto, las novedades se aplican solas: quien acaba de instalarlo no tiene que actualizar nada
      const justOpened = mine === 1 && !touched.current && performance.now() < JUST_OPENED_MS;
      if (info.inside && justOpened) await applyAlone();
    } catch {
      if (mine !== checkNumber.current) return;
      setUpdateProgress(null);
      setUpdateCheck('failed');
    }
  };

  const applyAlone = async () => {
    setInstalling(true);
    launcherMusic.stop();
    await api.applyLauncherUpdate().catch(() => setInstalling(false)); // Siguen ofreciéndose arriba
  };

  const [launching, setLaunching] = useState(false);
  const [gameRunning, setGameRunning] = useState(false);
  const [opening, setOpening] = useState(false); // Desde que se inicia hasta que se ve y el launcher se cierra
  const [progress, setProgress] = useState<LaunchProgress | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [crash, setCrash] = useState<Crash | null>(null);
  const [hostsIssue, setHostsIssue] = useState<HostsIssue | null>(null);
  const [hostsNotice, setHostsNotice] = useState<string | null>(null);
  const [hostsError, setHostsError] = useState<string | null>(null);
  const [fixingHosts, setFixingHosts] = useState(false);
  const [folderFailed, setFolderFailed] = useState(false);
  const [logs, setLogs] = useState<string[]>([]);

  const activeAccount =
    accounts.accounts.find((a) => a.id === accounts.active_account_id) || null;
  const social = useSocial(activeAccount?.id ?? null);

  useEffect(() => {
    const touch = () => (touched.current = true);
    const signs = ['pointerdown', 'keydown', 'wheel'] as const;
    signs.forEach((sign) => window.addEventListener(sign, touch, { once: true, capture: true }));
    return () => signs.forEach((sign) => window.removeEventListener(sign, touch, { capture: true }));
  }, []);

  useEffect(() => {
    launcherMusic.init();

    api.checkHosts().then(setHostsIssue).catch(() => {});
    api.getSystemInfo().then(setSysInfo).catch(() => {});
    const gotAccounts = api.getAccounts().then(setAccounts).catch(() => {});
    const gotSettings = api
      .getSettings()
      .then((s) => {
        setSettings(renewJavaOptions(s));
        launcherMusic.configure(s.music_enabled, s.music_volume);
      })
      .catch(() => {});
    if (!isTauri) checkMods(); // En el programa, al saber si hay una partida abierta
    loaded([gotAccounts, gotSettings])
      .then(api.pageReady)
      .then(drawn)
      .then(api.pageDrawn)
      .catch(() => {});

    // Auto-check and automatically download newer launcher versions in the background
    if (isTauri) {
      checkForUpdates();
    }

    api.getFriends().then(setFriends).catch(() => {});

    const refreshPing = () =>
      api
        .getServerStatus()
        .then((status) => {
          setPlayers(connected(status, seenPlayers.current, Date.now()));
          setServer(status);
        })
        .catch(() => {});
    refreshPing();
    const timer = window.setInterval(refreshPing, 30_000);
    // Por si se publica una versión del modpack con el launcher abierto
    const modpackTimer = window.setInterval(checkMods, 10 * 60_000);
    const stopTimers = () => {
      window.clearInterval(timer);
      window.clearInterval(modpackTimer);
    };

    if (!isTauri) return stopTimers;

    const unlistenProgress = listen<LaunchProgress>('launch-progress', (ev) => {
      // Si una descarga se repite, su avance vuelve a empezar: la barra espera en vez de retroceder
      setProgress((prev) => ({ ...ev.payload, percent: Math.max(prev?.percent ?? 0, ev.payload.percent) }));
      // Aquí y no al terminar launchGame: si el juego se cierra al instante, esa respuesta llega después del cierre
      if (ev.payload.stage === 'running') {
        setGameRunning(true);
        setOpening(true);
      }
      if (ev.payload.stage === 'ready') markPlayed();
    });
    const unlistenMods = listen<LaunchProgress>('modpack-progress', ({ payload }) => {
      setModsProgress(payload.percent);
      // Si ya se ha pulsado «Jugar», la apertura espera a que terminen y enseña su avance
      if (preparing.current) setProgress((prev) => ({ ...payload, percent: Math.max(prev?.percent ?? 0, payload.percent * 0.3) }));
    });
    const unlistenUpdate = listen<UpdaterProgress>('launcher-update-progress', (ev) => {
      if (ev.payload.version === updateVersion.current) setUpdateProgress(ev.payload);
    });
    const unlistenAccounts = listen<AccountsSnapshot>('accounts-changed', (ev) => setAccounts(ev.payload));
    const unlistenHosts = listen<HostsIssue>('hosts-issue', (ev) => {
      setHostsIssue(ev.payload);
      setHostsNotice(null);
    });
    const showEnd = (crashed: boolean) => {
      if (!crashed) return;
      setLaunchError('El juego se ha cerrado de forma inesperada.');
      api.getCrash().then(setCrash).catch(() => {});
    };
    const unlistenExit = listen<boolean>('game-exit', (ev) => {
      setGameRunning(false);
      setOpening(false);
      setLaunching(false);
      showEnd(ev.payload);
      afterGame(ev.payload);
    });
    // Después de escuchar el cierre: si ocurre entre medias, no se pierde
    unlistenExit
      .then(() => api.getGameState())
      .then((game) => {
        setGameRunning(game.running);
        showEnd(game.crashed);
        if (game.running) checkMods();
        else afterGame(game.crashed);
        if (game.running || game.crashed) touched.current = true; // Si la página se cargara de nuevo, el aviso se perdería
      })
      .catch(() => checkMods());

    return () => {
      stopTimers();
      unlistenProgress.then((fn) => fn());
      unlistenMods.then((fn) => fn());
      unlistenUpdate.then((fn) => fn());
      unlistenAccounts.then((fn) => fn());
      unlistenHosts.then((fn) => fn());
      unlistenExit.then((fn) => fn());
    };
  }, []);

  // La música acompaña a la apertura y calla cuando va a aparecer el juego
  const quiet = gameRunning && !(opening && progress?.stage !== 'ready');
  useEffect(() => {
    if (!settings) return;
    launcherMusic.configure(settings.music_enabled, settings.music_volume);
    launcherMusic.setGameRunning(quiet);
  }, [settings, quiet]);

  // Mientras se preparan los archivos se puede usar el resto del launcher; al abrirse el juego, ya no
  const covered = opening || (launching && tab === 'play');
  const [openingShown, setOpeningShown] = useState(false);
  useEffect(() => {
    if (covered) {
      setOpeningShown(true);
      return;
    }
    const timer = window.setTimeout(() => setOpeningShown(false), 500); // Lo que tarda en irse
    return () => window.clearTimeout(timer);
  }, [covered]);

  // Al verse el juego, el launcher se cierra solo a los 5 segundos, o a los 30 si la ventana del juego no aparece. Si siguiera abierto, se vuelve a la portada
  const ready = opening && progress?.stage === 'ready';
  useEffect(() => {
    if (!ready) return;
    const timer = window.setTimeout(() => setOpening(false), 34_000);
    return () => window.clearTimeout(timer);
  }, [ready]);

  // El juego escribe su registro en un archivo: se lee al mirarlo
  useEffect(() => {
    if (tab !== 'settings') return;
    const read = () => api.getGameLog().then(setLogs).catch(() => {});
    read();
    if (!gameRunning) return;
    const timer = window.setInterval(read, 2000);
    return () => window.clearInterval(timer);
  }, [tab, gameRunning]);

  // La reparación pendiente de lanzar mientras se pide la contraseña
  const [askingPassword, setAskingPassword] = useState<{ repair: boolean } | null>(null);
  // El formulario con el que se abre la página de cuentas. Al salir de ella se olvida
  const [accountForm, setAccountForm] = useState<AccountForm | null>(null);
  const [reconnecting, setReconnecting] = useState(false); // Microsoft pide iniciar sesión otra vez
  useEffect(() => {
    if (tab !== 'accounts') {
      setAccountForm(null);
      setReconnecting(false);
    }
  }, [tab]);
  const preparing = useRef(false); // El estado llega tarde para un segundo clic inmediato

  // Si se ha cerrado para recibir el modpack nuevo, se abre otra vez en cuanto está instalado.
  const afterGame = async (crashed: boolean) => {
    const reopen = await api.takeReopen().catch(() => false);
    if (reopen) touched.current = true; // Las novedades del launcher esperan
    await checkMods();
    if (reopen && !crashed) setReopening(true);
  };
  const [reopening, setReopening] = useState(false);
  useEffect(() => {
    if (!reopening || !activeAccount || !settings) return;
    setReopening(false);
    setTab('play');
    handleLaunch();
  }, [reopening, activeAccount, settings]);

  const handleLaunch = (forceRepair = false) => {
    if (activeAccount?.kind === 'calvoscraft' && (!activeAccount.has_password || activeAccount.issue)) setAskingPassword({ repair: forceRepair });
    else launch(forceRepair);
  };

  const launch = async (forceRepair: boolean) => {
    if (preparing.current) return;
    preparing.current = true;
    setAskingPassword(null);
    setLaunchError(null);
    setCrash(null);
    setLaunching(true);
    setProgress({ stage: 'init', message: 'Preparando CalvosCraft…', percent: 0.02 });
    try {
      if (settings) await api.saveSettings(settings);
      const pid = await api.launchGame(forceRepair);
      setLaunching(false);
      if (!isTauri && pid !== null) setGameRunning(true);
      api.checkModpack().then(setModpack).catch(() => {});
    } catch (err) {
      setLaunching(false);
      setGameRunning(false);
      setLaunchError(String(err));
    } finally {
      preparing.current = false;
    }
  };

  // Se ve al momento y se escribe en el disco cuando se deja de tocar
  const saveTimer = useRef<number | undefined>(undefined);
  const handleSaveSettings = (next: LauncherSettings) => {
    setSettings(next);
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      api.saveSettings(next).catch((err) => setLaunchError(String(err)));
    }, 250);
  };

  const handleToggleMusic = () => {
    if (settings) handleSaveSettings({ ...settings, music_enabled: !settings.music_enabled });
  };

  const handleOpenGameFolder = () => {
    api.openGameFolder().catch(() => setFolderFailed(true));
  };

  const [installing, setInstalling] = useState(false);
  const handleApplyLauncherUpdate = async () => {
    if (installing) return;
    setInstalling(true);
    launcherMusic.stop();
    window.clearTimeout(saveTimer.current);
    try {
      if (settings) await api.saveSettings(settings); // La versión nueva los lee al abrirse
      await api.applyLauncherUpdate();
      if (launcherUpdate?.inside) return; // La página se está cargando de nuevo
    } catch (err) {
      setTab('play'); // Donde se lee el aviso
      setLaunchError(String(err));
      if (settings) launcherMusic.configure(settings.music_enabled, settings.music_volume);
    }
    setInstalling(false); // Si se ha instalado, el programa ya se ha cerrado
  };

  const handleRepairHosts = async () => {
    if (fixingHosts) return;
    setFixingHosts(true);
    setHostsError(null);
    setHostsNotice(null);
    try {
      const remaining = await api.repairHosts();
      setHostsIssue(remaining);
      if (!remaining) {
        setLaunchError(null);
        setHostsNotice('Archivo hosts corregido. Ya puedes entrar en CalvosCraft.');
      }
    } catch (err) {
      setHostsError(String(err));
      api.checkHosts().then(setHostsIssue).catch(() => {});
    } finally {
      setFixingHosts(false);
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-noche text-texto overflow-hidden">
      <Titlebar
        musicEnabled={settings?.music_enabled ?? true}
        onToggleMusic={handleToggleMusic}
      />

      {launcherUpdate && updateProgress && (
        <div className="bg-panel-2 border-b border-linea px-5 py-2 flex items-center justify-between gap-6 text-sm font-bold shrink-0 z-40" role="status">
          {updateProgress.status === 'ready' ? (
            <>
              <span className="flex items-center gap-2.5">
                <RefreshCw className="w-4.5 h-4.5 text-oro" />{' '}
                {launcherUpdate.inside
                  ? 'Hay novedades listas. Se aplicarán la próxima vez que abras el launcher.'
                  : 'Actualización del launcher disponible.'}
              </span>
              <button onClick={handleApplyLauncherUpdate} disabled={launching || gameRunning || modsProgress !== null} className="boton oro menor">
                {launcherUpdate.inside ? 'Aplicar ahora' : 'Instalar y reiniciar'}
              </button>
            </>
          ) : (
            <>
              <span className="flex items-center gap-2.5">
                <DownloadCloud className="w-4.5 h-4.5 text-cian" />{' '}
                {launcherUpdate.inside ? 'Descargando novedades del launcher…' : 'Descargando la actualización del launcher…'}
              </span>
              <span className="w-40 h-2.5 rounded-full bg-noche border border-linea overflow-hidden shrink-0">
                <span className="block h-full bg-oro transition-[width]" style={{ width: `${Math.round(updateProgress.percent * 100)}%` }} />
              </span>
            </>
          )}
        </div>
      )}

      <div className="flex-1 flex min-h-0">
        <Sidebar
          tab={tab}
          onSelect={setTab}
          account={activeAccount}
          onOpenGameFolder={handleOpenGameFolder}
          hidden={opening}
        />

        <main data-momento={moment} className="flex-1 min-w-0 relative overflow-hidden">
          {tab === 'play' && (
            <PlayPage
              account={activeAccount}
              server={server}
              players={players}
              social={social}
              friends={friends}
              onAddFriend={async (name) => setFriends(await api.addFriend(name))}
              onRemoveFriend={async (name) => setFriends(await api.removeFriend(name))}
              modpack={modpack}
              modsProgress={modsProgress}
              modsUpdated={modsUpdated}
              covered={covered}
              gameRunning={gameRunning}
              animated={settings?.animated_background ?? true}
              moment={moment}
              error={launchError}
              crash={crash}
              hostsIssue={hostsIssue}
              hostsNotice={hostsNotice}
              hostsError={hostsError}
              fixingHosts={fixingHosts}
              onRepairHosts={handleRepairHosts}
              onDismissHostsNotice={() => setHostsNotice(null)}
              onLaunch={handleLaunch}
              onNavigate={setTab}
              onReconnect={() => {
                setReconnecting(true);
                setTab('accounts');
              }}
              onDismissError={() => {
                setLaunchError(null);
                setCrash(null);
              }}
            />
          )}

          {tab === 'accounts' && (
            <AccountsPage
              snapshot={accounts}
              moment={moment}
              initialForm={accountForm}
              reconnecting={reconnecting}
              onReconnected={() => {
                setTab('play');
                launch(false);
              }}
              onUpdate={setAccounts}
              onNavigate={setTab}
            />
          )}

          {tab === 'skin' && (
            <SkinPage account={activeAccount} onUpdate={setAccounts} onNavigate={setTab} />
          )}

          {tab === 'addons' && <AddonsPage gameRunning={gameRunning} />}

          {tab === 'settings' && settings && (
            <SettingsPage
              settings={settings}
              sysInfo={sysInfo}
              modpack={modpack}
              logs={logs}
              busy={launching || gameRunning}
              showLogs={launchError !== null}
              hostsIssue={hostsIssue}
              hostsError={hostsError}
              fixingHosts={fixingHosts}
              updateCheck={updateCheck}
              updateVersion={launcherUpdate?.latest_version ?? null}
              updateReady={updateProgress?.status === 'ready'}
              onSave={handleSaveSettings}
              onCheckUpdates={checkForUpdates}
              onOpenGameFolder={handleOpenGameFolder}
              onRepairHosts={handleRepairHosts}
              onRepairModpack={() => {
                setTab('play');
                handleLaunch(true);
              }}
            />
          )}
        </main>
      </div>

      {openingShown && progress && (
        <Opening
          progress={progress}
          opening={opening}
          animated={settings?.animated_background ?? true}
          moment={moment}
          leaving={!covered}
          onCancel={() => api.cancelLaunch().catch(() => {})}
        />
      )}

      {installing && <Installing moment={moment} inside={launcherUpdate?.inside ?? false} />}

      {folderFailed && sysInfo && (
        <CopyAddress
          title="No se ha podido abrir la carpeta"
          text="Copia la ruta y pégala en el explorador de archivos."
          address={sysInfo.game_dir}
          action="Copiar ruta"
          onClose={() => setFolderFailed(false)}
        />
      )}

      {askingPassword && activeAccount && (
        <AskPassword
          account={activeAccount}
          onSave={async (password) => {
            setAccounts(await api.addCalvosAccount(activeAccount.username, password, 'login', activeAccount.id));
            launch(askingPassword.repair);
          }}
          onCorrect={(action) => {
            setAskingPassword(null);
            setAccountForm(formFor(activeAccount, action));
            setTab('accounts');
          }}
          onCancel={() => setAskingPassword(null)}
        />
      )}
    </div>
  );
}
