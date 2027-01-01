export type AccountKind = 'microsoft' | 'calvoscraft';

/** Lo que se pide al servidor con una cuenta de CalvosCraft */
export type AccountAction = 'login' | 'register';

/** Por qué el servidor no ha dejado entrar la última vez */
export type AccountIssue = 'wrong_password' | 'no_account' | 'name_taken';

/** Con qué se abre el formulario de la cuenta de CalvosCraft */
export interface AccountForm {
  action: AccountAction;
  username: string;
  /** La cuenta guardada que se corrige, si es una de las que ya hay */
  replaces: string | null;
}

export interface SkinInfo {
  source: 'custom' | 'mojang' | 'none' | 'default' | string;
  url: string | null;
  mojang_nick: string | null;
  local_file: string | null;
  variant: 'classic' | 'slim' | string;
}

export interface SavedSkin {
  id: string;
  name: string;
  skin: SkinInfo;
  created_at: number;
}

export interface AddedSkins {
  library: SavedSkin[];
  /** La skin guardada de cada archivo, nueva o no */
  ids: string[];
  repeated: number;
  errors: string[];
}

export interface PublicAccount {
  id: string;
  username: string;
  uuid: string;
  kind: AccountKind;
  has_password: boolean;
  issue: AccountIssue | null;
  skin: SkinInfo;
}

export interface AccountsSnapshot {
  accounts: PublicAccount[];
  active_account_id: string | null;
}

export interface ServerStatus {
  online: boolean;
  players_online: number;
  players_max: number;
  ping_ms: number;
  version: string;
  motd: string;
  sample_players: string[];
}


export interface LauncherSettings {
  ram_mb: number;
  width: number;
  height: number;
  fullscreen: boolean;
  auto_connect: boolean;
  reopen_after_game: boolean;
  java_path_override: string | null;
  jvm_args: string;
  music_enabled: boolean;
  music_volume: number;
  animated_background: boolean;
}

export interface GameState {
  running: boolean;
  crashed: boolean;
}

export interface SystemInfo {
  total_ram_mb: number;
  recommended_ram_mb: number;
  os: string;
  arch: string;
  game_dir: string;
  launcher_version: string;
}

export interface ModpackStatus {
  installed_version: string | null;
  latest_version: string;
  minecraft: string;
  fabric_loader: string;
  update_available: boolean;
  mods_count: number;
  size_mb: number;
}

export interface DeviceCodeInfo {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
}

export interface MicrosoftPoll {
  accounts: AccountsSnapshot | null;
  slow_down: boolean;
}

export interface InstalledAddon {
  filename: string;
  path: string;
  size_bytes: number;
  active: boolean;
  managed_by_modpack: boolean;
}

export interface ModrinthSearchItem {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  downloads: number;
  icon_url: string | null;
  project_type: string;
}

export interface LaunchProgress {
  stage: string;
  message: string;
  percent: number;
}

export interface LauncherUpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  /** Solo cambia la interfaz: el programa no se cierra */
  inside: boolean;
  release_notes: string;
  html_url: string;
}

export interface UpdaterProgress {
  status: 'downloading' | 'ready' | string;
  version: string;
  percent: number;
}

/** «latest»: no hay ninguna más nueva */
export type UpdateCheck = 'idle' | 'checking' | 'latest' | 'failed';

export type NavTab = 'play' | 'accounts' | 'skin' | 'addons' | 'settings';

/** La página de un extra en Modrinth */
export interface AddonPage {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  /** Markdown con HTML escrito por el autor: hay que limpiarlo antes de mostrarlo */
  body: string;
  downloads: number;
  followers: number;
  icon_url: string | null;
  updated: string | null;
  images: { small: string; large: string; title: string | null }[];
  url: string;
}

export type CrashCause = 'memory' | 'too-much-memory' | 'disk' | 'mods' | 'shader' | 'graphics' | 'files' | 'unknown';

export interface Crash {
  cause: CrashCause;
  /** Sin contraseñas ni rutas personales, para pedir ayuda */
  report: string;
}

export interface HostsIssue {
  path: string;
  domains: string[];
}

export type QualityLevel = 'fast' | 'balanced' | 'high';

export interface Quality {
  /** El juego crea sus opciones la primera vez que se abre. Antes, lo elegido se guarda y se aplica entonces */
  available: boolean;
  /** null si nunca se ha elegido ninguna y las opciones no son las de ninguna */
  level: QualityLevel | null;
  /** El jugador ha cambiado después alguna de sus opciones */
  changed: boolean;
  /** Por qué a este ordenador le conviene «Rendimiento» */
  modest?: 'memory' | 'integrated' | 'card' | null;
  /** La que le conviene a este ordenador, si no es «Equilibrado» */
  recommended?: QualityLevel | null;
  /** start: empezará con la recomendada; set: se le puso al empezar; try: ya jugaba, y solo se le recomienda «Rendimiento» */
  advice?: 'start' | 'set' | 'try' | null;
}

export interface NewsItem {
  /** AAAA-MM-DD */
  date: string;
  title: string;
  text: string;
  link: string | null;
  id?: string;
  /** Nombre del archivo, en public/img/novedades */
  image?: string;
  sections?: NewsSection[];
}

export interface NewsSection {
  /** Un objeto del juego: el launcher elige el dibujo que le corresponde */
  icon: string;
  title: string;
  image?: string;
  items: string[];
  link?: string;
}

/** «received»: espera la respuesta de este jugador. «sent»: espera la del otro */
export type Bond = 'friend' | 'received' | 'sent' | 'none';

export interface Person {
  id: string;
  name: string;
  bond: Bond;
  online: boolean;
}

export type SocialAction = 'search' | 'request' | 'accept' | 'reject' | 'cancel' | 'remove';

/** La lista de amigos de una cuenta, que está en el servidor */
export interface Social {
  account_id: string | null;
  /** «old»: el servidor aún no la tiene. «no_key»: la cuenta no ha entrado desde que existe. «away»: el servidor no responde */
  standing: 'old' | 'no_key' | 'ready' | 'away';
  people: Person[];
  found: Person[];
  message: string | null;
}

/** Alguien con quien se ha coincidido de cerca en el juego */
export interface RecentPlayer {
  name: string;
  /** Segundos desde 1970 */
  seen: number;
}
