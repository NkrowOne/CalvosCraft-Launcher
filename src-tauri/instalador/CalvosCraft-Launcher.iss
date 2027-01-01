; Instalador de Windows con Inno Setup 6.7. Lo compila release.yml.
; Los dibujos de «imagenes» salen de «arte», copiada en /tmp/isla: f.js, piezas.js, escenas.py y monta2.py, en ese orden.
; Uso: iscc /DVersion=1.7.0 /DPrograma=C:\ruta\calvoscraft-launcher.exe CalvosCraft-Launcher.iss

#define Nombre "CalvosCraft Launcher"
#define Archivo "calvoscraft-launcher.exe"
#define Comunidad "https://calvos.gg"
; Invitación al Discord de Calvos que da el rol «Minecrafter»
#define Discord "https://calvos.gg/invite/p2eg-x"
#define Servidor "https://minecraft.calvos.gg"
#ifndef Salida
  #define Salida "."
#endif

[Setup]
AppId=gg.calvos.launcher
AppName={#Nombre}
AppVersion={#Version}
AppVerName={#Nombre}
AppPublisher=Calvos Inc.
AppPublisherURL={#Comunidad}
AppSupportURL={#Discord}
AppUpdatesURL={#Servidor}
AppCopyright=© Calvos Inc.
VersionInfoVersion={#Version}
VersionInfoCompany=Calvos Inc.
VersionInfoDescription={#Nombre}
VersionInfoProductName={#Nombre}
VersionInfoProductVersion={#Version}
VersionInfoProductTextVersion={#Version}
VersionInfoCopyright=© Calvos Inc.
; Sin compresión sólida, para que los antivirus puedan leer el contenido
Compression=zip
SolidCompression=no
; Sin permisos de administrador y en la misma carpeta que el instalador anterior
PrivilegesRequired=lowest
DefaultDirName={code:Carpeta}
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableWelcomePage=no
DisableReadyPage=yes
DirExistsWarning=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
RestartApplications=no
UninstallDisplayName={#Nombre}
UninstallDisplayIcon={app}\{#Archivo}
OutputDir={#Salida}
OutputBaseFilename=CalvosCraft.Launcher_{#Version}_x64-setup
SetupIconFile=..\icons\icon.ico
WizardStyle=modern dark
WizardBackColor=#0D1628
WizardSmallImageFile=icono.png
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
SetupAppTitle=Instalar {#Nombre}
SetupWindowTitle=Instalar %1
ConfirmUninstall=¿Quieres desinstalar CalvosCraft Launcher? Tu progreso en el servidor se conserva.
UninstalledAll=CalvosCraft Launcher se ha desinstalado de este ordenador.

[CustomMessages]
Carpeta=Elige la carpeta donde se instalará el launcher.
WebView=No se ha podido instalar WebView2, un componente de Windows. Comprueba la conexión y vuelve a abrir el instalador.

[Files]
Source: "{#Programa}"; DestDir: "{app}"; DestName: "{#Archivo}"; Flags: ignoreversion
; Las imágenes de la ventana, que no se instalan
Source: "imagenes\*"; Flags: dontcopy

[Icons]
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\{#Archivo}"; AppUserModelID: "gg.calvos.launcher"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\{#Archivo}"; AppUserModelID: "gg.calvos.launcher"; Check: QuiereAcceso

[Run]
Filename: "{app}\{#Archivo}"; Description: "Abrir {#Nombre}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Los que deja el launcher al actualizarse solo
Type: files; Name: "{app}\{#Archivo}.old"
Type: files; Name: "{app}\{#Archivo}.new"
Type: dirifempty; Name: "{app}"

[Code]
const
  Anterior = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Nombre}';
  Edge = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

{ Quien ya tiene el launcher lo conserva en su carpeta, aunque eligiera otra }
function CarpetaAnterior: String;
begin
  Result := '';
  if RegQueryStringValue(HKCU, Anterior, 'InstallLocation', Result) then
    Result := RemoveBackslashUnlessRoot(RemoveQuotes(Result));
end;

function Carpeta(Param: String): String;
begin
  Result := CarpetaAnterior;
  if Result = '' then
    Result := ExpandConstant('{localappdata}\{#Nombre}');
end;

function TieneWebView: Boolean;
var
  V: String;
begin
  Result := (RegQueryStringValue(HKLM32, 'SOFTWARE\' + Edge, 'pv', V) or RegQueryStringValue(HKCU, 'Software\' + Edge, 'pv', V))
    and (V <> '') and (V <> '0.0.0.0');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Codigo: Integer;
begin
  Result := '';
  if TieneWebView then
    Exit;
  try
    DownloadTemporaryFile('https://go.microsoft.com/fwlink/p/?LinkId=2124703', 'MicrosoftEdgeWebview2Setup.exe', '', nil);
    if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, Codigo) or not TieneWebView then
      Result := CustomMessage('WebView');
  except
    Result := CustomMessage('WebView');
  end;
end;

#include "ventana.iss"

{ El instalador anterior dejaba su propia entrada en «Aplicaciones instaladas»: sin esto, el launcher saldría dos veces }
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and (CarpetaAnterior <> '') and (CompareText(CarpetaAnterior, ExpandConstant('{app}')) = 0) then
  begin
    DeleteFile(ExpandConstant('{app}\uninstall.exe'));
    RegDeleteKeyIncludingSubkeys(HKCU, Anterior);
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Calvos Inc.\{#Nombre}');
    RegDeleteKeyIfEmpty(HKCU, 'Software\Calvos Inc.');
  end;
end;
