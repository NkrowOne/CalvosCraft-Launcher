; Instalador de Windows con Inno Setup 6.7. De momento es una prueba: el que se publica es el de Tauri (NSIS).
; Uso: iscc /DVersion=1.6.0 /DPrograma=C:\ruta\calvoscraft-launcher.exe CalvosCraft-Launcher.iss

#define Nombre "CalvosCraft Launcher"
#define Archivo "calvoscraft-launcher.exe"
#ifndef Salida
  #define Salida "."
#endif

[Setup]
AppId=gg.calvos.launcher
AppName={#Nombre}
AppVersion={#Version}
AppVerName={#Nombre}
AppPublisher=Calvos Inc.
AppPublisherURL=https://calvos.gg
AppSupportURL=https://discord.gg/calvos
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
; Las imágenes de la ventana (docs en imagenes/LEEME.md): no se instalan
Source: "imagenes\medidas.txt"; Flags: dontcopy
#sub Grupo
  #define Ruta "imagenes\" + Carpeta + "\*.png"
  #define Lista FindFirst(Ruta, 0)
  #define Hay Lista
  #sub Imagen
    #define Este FindGetFileName(Lista)
Source: "imagenes\{#Carpeta}\{#Este}"; DestName: "{#Carpeta}-{#Este}"; Flags: dontcopy
  #endsub
  #for {Hay = Lista; Hay; Hay = FindNext(Lista)} Imagen
  #expr FindClose(Lista)
#endsub
#define Carpeta "100"
#expr Grupo
#define Carpeta "150"
#expr Grupo
#define Carpeta "piezas-100"
#expr Grupo
#define Carpeta "piezas-125"
#expr Grupo
#define Carpeta "piezas-150"
#expr Grupo
#define Carpeta "piezas-175"
#expr Grupo
#define Carpeta "piezas-200"
#expr Grupo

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
