import { invoke } from '@tauri-apps/api/core';
import type {
  AccountAction,
  AccountsSnapshot,
  AddedSkins,
  AddonPage,
  Crash,
  DeviceCodeInfo,
  GameState,
  HostsIssue,
  InstalledAddon,
  LauncherSettings,
  LauncherUpdateInfo,
  MicrosoftPoll,
  ModpackStatus,
  ModrinthSearchItem,
  NewsItem,
  Quality,
  QualityLevel,
  RecentPlayer,
  SavedSkin,
  ServerStatus,
  Social,
  SocialAction,
  SystemInfo,
} from './types';

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

let mockSkinLibrary: SavedSkin[] = [
  {
    id: 'skin-1',
    name: 'ItsNkrow (Principal)',
    skin: {
      source: 'mojang',
      url: null,
      mojang_nick: 'ItsNkrow',
      local_file: null,
      variant: 'classic',
    },
    created_at: 1735400000,
  },
  {
    id: 'skin-2',
    name: 'Explorador Calvo',
    skin: {
      source: 'mojang',
      url: null,
      mojang_nick: 'MHF_Steve',
      local_file: null,
      variant: 'classic',
    },
    created_at: 1735390000,
  },
  {
    id: 'skin-3',
    name: 'Traje PvP',
    skin: {
      source: 'mojang',
      url: null,
      mojang_nick: 'Technoblade',
      local_file: null,
      variant: 'classic',
    },
    created_at: 1735380000,
  },
  {
    id: 'skin-4',
    name: 'Alex Aventura',
    skin: {
      source: 'mojang',
      url: null,
      mojang_nick: 'MHF_Alex',
      local_file: null,
      variant: 'slim',
    },
    created_at: 1735370000,
  },
];

let mockFriends = ['CalvoPro', 'Marta_99'];

const mockAccounts: AccountsSnapshot = {
  active_account_id: 'acc-1',
  accounts: [
    {
      id: 'acc-1',
      username: 'ItsNkrow',
      uuid: '00000000-0000-4000-8000-000000000001',
      kind: 'microsoft',
      has_password: false,
      issue: null,
      skin: {
        source: 'mojang',
        url: null,
        mojang_nick: 'ItsNkrow',
        local_file: null,
        variant: 'classic',
      },
    },
    {
      id: 'acc-2',
      username: 'CalvoPro',
      uuid: '00000000-0000-3000-8000-000000000002',
      kind: 'calvoscraft',
      has_password: true,
      issue: null,
      skin: {
        source: 'mojang',
        url: null,
        mojang_nick: 'MHF_Steve',
        local_file: null,
        variant: 'classic',
      },
    },
  ],
};

const mockSettings: LauncherSettings = {
  ram_mb: 6144,
  width: 1600,
  height: 900,
  fullscreen: false,
  auto_connect: true,
  reopen_after_game: true,
  java_path_override: null,
  jvm_args: '-XX:+UseG1GC -XX:+ParallelRefProcEnabled',
  music_enabled: true,
  music_volume: 30,
  animated_background: true,
};

const mockShaders: InstalledAddon[] = [
  {
    filename: 'ComplementaryUnbound_r5.4.zip',
    path: 'shaderpacks/ComplementaryUnbound_r5.4.zip',
    size_bytes: 512_000,
    active: true,
    managed_by_modpack: false,
  },
  {
    filename: 'MakeUp-UltraFast-9.0.zip',
    path: 'shaderpacks/MakeUp-UltraFast-9.0.zip',
    size_bytes: 295_000,
    active: false,
    managed_by_modpack: false,
  },
];

const mockTextures: InstalledAddon[] = [
  {
    filename: 'FreshAnimations_v1.10.zip',
    path: 'resourcepacks/FreshAnimations_v1.10.zip',
    size_bytes: 1_900_000,
    active: true,
    managed_by_modpack: false,
  },
];

const mockMods: InstalledAddon[] = [
  {
    filename: 'zoomify-2.14.jar.disabled',
    path: 'mods/zoomify-2.14.jar.disabled',
    size_bytes: 1_100_000,
    active: false,
    managed_by_modpack: false,
  },
  {
    filename: 'calvoscraft-1.0.0.jar',
    path: 'mods/calvoscraft-1.0.0.jar',
    size_bytes: 1_240_000,
    active: true,
    managed_by_modpack: true,
  },
  {
    filename: 'sodium-fabric-0.6.13+mc26.3.jar',
    path: 'mods/sodium-fabric-0.6.13+mc26.3.jar',
    size_bytes: 1_120_000,
    active: true,
    managed_by_modpack: true,
  },
  {
    filename: 'iris-fabric-1.8.8+mc26.3.jar',
    path: 'mods/iris-fabric-1.8.8+mc26.3.jar',
    size_bytes: 2_890_000,
    active: true,
    managed_by_modpack: true,
  },
  {
    filename: 'voicechat-fabric-26.3-2.5.30.jar',
    path: 'mods/voicechat-fabric-26.3-2.5.30.jar',
    size_bytes: 4_120_000,
    active: true,
    managed_by_modpack: true,
  },
];

const mockModrinthCatalog: Record<string, ModrinthSearchItem[]> = {
  shader: [
    {
      project_id: 'R6NEzAwj',
      slug: 'complementary-unbound',
      title: 'Complementary Shaders - Unbound',
      description: 'Iluminación realista, agua cristalina y gran rendimiento con Iris.',
      author: 'EminGT',
      downloads: 18_400_000,
      icon_url: null,
      project_type: 'shader',
    },
    {
      project_id: 'HVnmMxH1',
      slug: 'complementary-reimagined',
      title: 'Complementary Shaders - Reimagined',
      description: 'Mantiene la estética vanilla de Minecraft con iluminación y sombras mejoradas.',
      author: 'EminGT',
      downloads: 14_200_000,
      icon_url: null,
      project_type: 'shader',
    },
    {
      project_id: 'Q1vvjJYV',
      slug: 'bsl-shaders',
      title: 'BSL Shaders',
      description: 'Colores cálidos, niebla volumétrica y nubes suaves personalizables.',
      author: 'capttatsu',
      downloads: 12_900_000,
      icon_url: null,
      project_type: 'shader',
    },
    {
      project_id: 'izsIPI7a',
      slug: 'makeup-ultra-fast-shaders',
      title: 'MakeUp - Ultra Fast',
      description: 'Shaders súper ligeros para PCs modestos con altos FPS.',
      author: 'XavierFST',
      downloads: 6_300_000,
      icon_url: null,
      project_type: 'shader',
    },
  ],
  resourcepack: [
    {
      project_id: '1OE8wbN0',
      slug: 'fresh-animations',
      title: 'Fresh Animations',
      description: 'Animaciones dinámicas y expresivas para todos los mobs de Minecraft.',
      author: 'FreshLX',
      downloads: 9_800_000,
      icon_url: null,
      project_type: 'resourcepack',
    },
  ],
  mod: [
    {
      project_id: 'w7ThoJFB',
      slug: 'zoomify',
      title: 'Zoomify',
      description: 'Zoom suave y configurable con la tecla C (100% cliente).',
      author: 'isXander',
      downloads: 8_400_000,
      icon_url: null,
      project_type: 'mod',
    },
  ],
};

export const api = {
  getSystemInfo: () =>
    isTauri
      ? invoke<SystemInfo>('get_system_info')
      : Promise.resolve<SystemInfo>({
          total_ram_mb: 16384,
          recommended_ram_mb: 6144,
          os: 'windows',
          arch: 'x86_64',
          game_dir: 'C:\\Users\\Jugador\\AppData\\Local\\CalvosCraftLauncher\\instance',
          launcher_version: '1.3.0',
        }),
  getGameState: () =>
    isTauri ? invoke<GameState>('get_game_state') : Promise.resolve<GameState>({ running: false, crashed: false }),
  getGameLog: () => (isTauri ? invoke<string[]>('get_game_log') : Promise.resolve<string[]>([])),
  getCrash: () => (isTauri ? invoke<Crash | null>('get_crash') : Promise.resolve(null)),
  checkHosts: () => (isTauri ? invoke<HostsIssue | null>('check_hosts') : Promise.resolve(null)),
  repairHosts: () => (isTauri ? invoke<HostsIssue | null>('repair_hosts') : Promise.resolve(null)),
  getQuality: () => (isTauri ? invoke<Quality>('get_quality') : Promise.resolve<Quality>({ available: true, level: 'balanced', changed: false })),
  setQuality: (level: QualityLevel) =>
    isTauri ? invoke<Quality>('set_quality', { level }) : Promise.resolve<Quality>({ available: true, level, changed: false }),
  closeQualityAdvice: () => (isTauri ? invoke<void>('close_quality_advice') : Promise.resolve()),
  /** Sin conexión, las que trae esta versión del launcher */
  getNews: (): Promise<NewsItem[]> => {
    const bundled = () => fetch('/novedades.json').then((r) => r.json());
    return isTauri ? invoke<NewsItem[]>('get_news').catch(bundled) : bundled();
  },
  openGameFolder: () => (isTauri ? invoke<void>('open_game_folder') : Promise.reject('Sin launcher')),
  getServerStatus: () =>
    isTauri
      ? invoke<ServerStatus>('get_server_status')
      : Promise.resolve<ServerStatus>({
          online: true,
          players_online: 3,
          players_max: 10,
          ping_ms: 26,
          version: '26.3',
          motd: 'CalvosCraft · Alojado por Nubimio.com',
          sample_players: ['ItsNkrow', 'CalvoPro', 'Ivy'],
        }),
  getFriends: () => (isTauri ? invoke<string[]>('get_friends') : Promise.resolve([...mockFriends])),
  /** Lo anota el juego en este ordenador */
  getRecentPlayers: () =>
    isTauri ? invoke<RecentPlayer[]>('get_recent_players') : Promise.resolve<RecentPlayer[]>([{ name: 'MHF_Villager', seen: Date.now() / 1000 - 3600 }]),
  addFriend: (name: string) =>
    isTauri ? invoke<string[]>('add_friend', { name }) : Promise.resolve([...(mockFriends = [...mockFriends, name])]),
  removeFriend: (name: string) =>
    isTauri ? invoke<string[]>('remove_friend', { name }) : Promise.resolve([...(mockFriends = mockFriends.filter((f) => f !== name))]),
  /** Un programa anterior a esta página no la conoce */
  getSocial: () => (isTauri ? invoke<Social | null>('get_social') : Promise.resolve(null)),
  /** «who»: el identificador que ha dado el servidor o, para buscar y pedir, el nombre */
  changeSocial: (action: SocialAction, who: string) => invoke<Social>('change_social', { action, who }),
  getAccounts: () =>
    isTauri ? invoke<AccountsSnapshot>('get_accounts') : Promise.resolve(mockAccounts),
  /** «replaces»: la cuenta guardada que se corrige */
  addCalvosAccount: (username: string, password: string, action: AccountAction, replaces: string | null = null) =>
    isTauri
      ? invoke<AccountsSnapshot>('add_calvos_account', { username, password, action, replaces })
      : Promise.resolve(mockAccounts),
  renameCalvosAccount: (accountId: string, newUsername: string) =>
    isTauri
      ? invoke<AccountsSnapshot>('rename_calvos_account', { accountId, newUsername })
      : Promise.resolve(mockAccounts),
  selectAccount: (accountId: string) =>
    isTauri
      ? invoke<AccountsSnapshot>('select_account', { accountId })
      : Promise.resolve({ ...mockAccounts, active_account_id: accountId }),
  removeAccount: (accountId: string) =>
    isTauri
      ? invoke<AccountsSnapshot>('remove_account', { accountId })
      : Promise.resolve(mockAccounts),
  startMicrosoftLogin: () => invoke<DeviceCodeInfo>('start_microsoft_login'),
  pollMicrosoftLogin: (deviceCode: string) =>
    invoke<MicrosoftPoll>('poll_microsoft_login', { deviceCode }),
  getSkinLibrary: () =>
    isTauri
      ? invoke<SavedSkin[]>('get_skin_library')
      : Promise.resolve([...mockSkinLibrary]),
  addSkinsFromFiles: (filePaths: string[]) => invoke<AddedSkins>('add_skins_from_files', { filePaths }),
  setSkinFromUsername: (username: string, name?: string | null) =>
    isTauri
      ? invoke<[AccountsSnapshot, SavedSkin[]]>('set_skin_from_username', {
          username,
          name: name ?? null,
        })
      : (() => {
          const item: SavedSkin = {
            id: `skin-${Date.now()}`,
            name: (name && name.trim()) || username.trim(),
            skin: {
              source: 'mojang',
              url: null,
              mojang_nick: username.trim(),
              local_file: null,
              variant: 'classic',
            },
            created_at: Math.floor(Date.now() / 1000),
          };
          mockSkinLibrary = [item, ...mockSkinLibrary];
          mockAccounts.accounts[0].skin = item.skin;
          return Promise.resolve<[AccountsSnapshot, SavedSkin[]]>([
            { ...mockAccounts, accounts: [...mockAccounts.accounts] },
            [...mockSkinLibrary],
          ]);
        })(),
  equipSavedSkin: (skinId: string) =>
    isTauri
      ? invoke<AccountsSnapshot>('equip_saved_skin', { skinId })
      : (() => {
          const found = mockSkinLibrary.find((s) => s.id === skinId);
          if (found) {
            mockAccounts.accounts[0].skin = { ...found.skin };
          }
          return Promise.resolve({
            ...mockAccounts,
            accounts: mockAccounts.accounts.map((a) => ({ ...a })),
          });
        })(),
  clearSkin: () => (isTauri ? invoke<AccountsSnapshot>('clear_skin') : Promise.resolve(mockAccounts)),
  renameSavedSkin: (skinId: string, newName: string) =>
    isTauri
      ? invoke<SavedSkin[]>('rename_saved_skin', { skinId, newName })
      : (() => {
          mockSkinLibrary = mockSkinLibrary.map((s) =>
            s.id === skinId ? { ...s, name: newName } : s,
          );
          return Promise.resolve([...mockSkinLibrary]);
        })(),
  deleteSavedSkin: (skinId: string) =>
    isTauri
      ? invoke<SavedSkin[]>('delete_saved_skin', { skinId })
      : (() => {
          mockSkinLibrary = mockSkinLibrary.filter((s) => s.id !== skinId);
          return Promise.resolve([...mockSkinLibrary]);
        })(),
  setSkinVariant: (variant: string) =>
    isTauri
      ? invoke<AccountsSnapshot>('set_skin_variant', { variant })
      : Promise.resolve(mockAccounts),
  getLocalSkinPreview: (path: string) =>
    invoke<string>('get_local_skin_preview', { path }),
  getSettings: () =>
    isTauri ? invoke<LauncherSettings>('get_settings') : Promise.resolve(mockSettings),
  saveSettings: (settings: LauncherSettings) =>
    isTauri ? invoke<void>('save_settings', { settings }) : Promise.resolve(),
  checkModpack: () =>
    isTauri
      ? invoke<ModpackStatus>('check_modpack')
      : Promise.resolve<ModpackStatus>({
          installed_version: '1.0.0',
          latest_version: '1.0.0',
          minecraft: '26.3',
          fabric_loader: '0.20.1',
          update_available: false,
          mods_count: 19,
          size_mb: 18,
        }),
  /** Instala lo nuevo sin esperar a «Jugar». Con el juego abierto o a punto de abrirse, da error */
  updateModpack: () => invoke<ModpackStatus>('update_modpack'),
  /** Si el jugador ha cerrado el juego para actualizar y volver a entrar. Solo cuenta una vez */
  takeReopen: () => (isTauri ? invoke<boolean>('take_reopen') : Promise.resolve(false)),
  listAddons: (kind: 'shader' | 'resourcepack' | 'mod') =>
    isTauri
      ? invoke<InstalledAddon[]>('list_addons', { kind })
      : Promise.resolve(kind === 'shader' ? mockShaders : kind === 'mod' ? mockMods : mockTextures),
  /** Los identificadores en Modrinth de lo que está instalado */
  getInstalledProjects: (kind: 'shader' | 'resourcepack' | 'mod') =>
    isTauri ? invoke<string[]>('get_installed_projects', { kind }) : Promise.resolve(['HVnmMxH1', '1OE8wbN0']),
  importAddon: (kind: 'shader' | 'resourcepack' | 'mod', path: string) =>
    invoke<InstalledAddon>('import_addon', { kind, path }),
  deleteAddon: (kind: 'shader' | 'resourcepack' | 'mod', filename: string) =>
    invoke<void>('delete_addon', { kind, filename }),
  setAddonActive: (kind: 'shader' | 'resourcepack' | 'mod', filename: string, active: boolean) =>
    isTauri ? invoke<void>('set_addon_active', { kind, filename, active }) : Promise.resolve(),
  activateShader: (filename: string | null) =>
    isTauri ? invoke<void>('activate_shader', { filename }) : Promise.resolve(),
  searchModrinth: (kind: 'shader' | 'resourcepack' | 'mod', query: string) =>
    isTauri
      ? invoke<ModrinthSearchItem[]>('search_modrinth', { kind, query })
      : Promise.resolve(mockModrinthCatalog[kind] || []),
  getAddonPage: (projectId: string) => invoke<AddonPage>('get_addon_page', { projectId }),
  getInstalledAddonPage: (kind: 'shader' | 'resourcepack' | 'mod', filename: string) =>
    invoke<AddonPage>('get_installed_addon_page', { kind, filename }),
  installModrinth: (kind: 'shader' | 'resourcepack' | 'mod', projectId: string) =>
    invoke<InstalledAddon[]>('install_modrinth', { kind, projectId }),
  /** null si el jugador lo ha cancelado */
  launchGame: (forceModpackRepair = false) =>
    invoke<number | null>('launch_game', { forceModpackRepair }),
  cancelLaunch: () => (isTauri ? invoke<void>('cancel_launch') : Promise.resolve()),
  checkLauncherUpdate: () =>
    isTauri
      ? invoke<LauncherUpdateInfo>('check_launcher_update')
      : Promise.resolve<LauncherUpdateInfo>({
          current_version: '1.3.0',
          latest_version: '1.3.0',
          update_available: false,
          inside: false,
          release_notes: '',
          html_url: 'https://github.com/NkrowOne/CalvosCraft-Launcher/releases',
        }),
  downloadLauncherUpdate: () => invoke<void>('download_launcher_update'),
  applyLauncherUpdate: () => invoke<void>('apply_launcher_update'),
  /** La ventana se abre oculta: se enseña cuando ya hay algo que ver */
  pageReady: () => (isTauri ? invoke<void>('page_ready') : Promise.resolve()),
  /** false si no hay otra interfaz a la que volver */
  pageFailed: () => (isTauri ? invoke<boolean>('page_failed') : Promise.resolve(false)),
  pageDrawn: () => (isTauri ? invoke<void>('page_drawn') : Promise.resolve()),
};
