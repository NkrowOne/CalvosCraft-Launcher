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
DisableDirPage=no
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
WizardImageFile=lateral.png
WizardSmallImageFile=icono.png
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Messages]
es.SetupAppTitle=Instalar {#Nombre}
es.SetupWindowTitle=Instalar %1
es.WelcomeLabel1=Te damos la bienvenida a CalvosCraft
es.WelcomeLabel2=Vas a instalar el launcher oficial del servidor. Tardará menos de un minuto.%n%nEl juego y los mods se descargarán la primera vez que pulses «Jugar».
es.ClickNext=Pulsa «Siguiente» para continuar.
es.WizardSelectDir=Carpeta de instalación
es.SelectDirDesc=Puedes dejar la carpeta que aparece.
es.SelectDirLabel3=El launcher se instalará en esta carpeta.
es.SelectDirBrowseLabel=Para elegir otra, pulsa «Examinar». Después, pulsa «Siguiente».
es.WizardSelectTasks=Accesos directos
es.SelectTasksDesc=Elige cómo quieres abrir el launcher.
es.SelectTasksLabel2=También lo encontrarás en el menú Inicio.
es.WizardPreparing=Preparando la instalación
es.PreparingDesc=Espera un momento, por favor.
es.WizardInstalling=Instalando
es.InstallingLabel=Espera un momento, por favor.
es.FinishedHeadingLabel=Todo listo
es.FinishedLabelNoIcons=CalvosCraft Launcher ya está instalado. ¡Nos vemos en la Ciudad!
es.FinishedLabel=CalvosCraft Launcher ya está instalado. ¡Nos vemos en la Ciudad!
es.ClickFinish=Pulsa «Finalizar» para salir del instalador.
es.ConfirmUninstall=¿Quieres desinstalar CalvosCraft Launcher? Tu progreso en el servidor se conserva.
es.UninstalledAll=CalvosCraft Launcher se ha desinstalado de este ordenador.

[CustomMessages]
es.Escritorio=Crear un acceso directo en el escritorio
en.Escritorio=Create a desktop shortcut
es.Abrir=Abrir CalvosCraft Launcher
en.Abrir=Open CalvosCraft Launcher
es.WebView=No se ha podido instalar WebView2, un componente de Windows. Comprueba la conexión y vuelve a abrir el instalador.
en.WebView=WebView2, a Windows component, could not be installed. Check your connection and open the installer again.

[Tasks]
Name: "escritorio"; Description: "{cm:Escritorio}"

[Files]
Source: "{#Programa}"; DestDir: "{app}"; DestName: "{#Archivo}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\{#Archivo}"; AppUserModelID: "gg.calvos.launcher"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\{#Archivo}"; AppUserModelID: "gg.calvos.launcher"; Tasks: escritorio

[Run]
Filename: "{app}\{#Archivo}"; Description: "{cm:Abrir}"; Flags: nowait postinstall skipifsilent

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

procedure InitializeWizard;
begin
  WizardForm.DiskSpaceLabel.Visible := False;
end;

{ La de los accesos directos es la última página antes de instalar }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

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
