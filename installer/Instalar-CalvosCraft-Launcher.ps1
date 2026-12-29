# Instalador ligero de CalvosCraft Launcher para Windows (sin permisos de administrador ni aviso de firma)
# Uso rápido en PowerShell:
#   irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Instalar-CalvosCraft-Launcher.ps1 | iex

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# Windows PowerShell 5.1 no siempre usa TLS 1.2 por su cuenta, y GitHub no admite nada anterior
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = 'NkrowOne/CalvosCraft-Launcher'
$InstallDir = Join-Path $env:LOCALAPPDATA 'CalvosCraftLauncher'
$ExePath = Join-Path $InstallDir 'calvoscraft-launcher.exe'

Write-Host ''
Write-Host '  =========================================' -ForegroundColor DarkBlue
Write-Host '         CalvosCraft Launcher' -ForegroundColor Yellow
Write-Host '  =========================================' -ForegroundColor DarkBlue
Write-Host ''

# 1. Consultar última release en GitHub
Write-Host '  Buscando la última versión...' -ForegroundColor Cyan
$Headers = @{ 'User-Agent' = 'CalvosCraft-Installer' }
$Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $Headers
$Asset = $Release.assets | Where-Object { $_.name -like '*Windows-Portable.zip' } | Select-Object -First 1

if (-not $Asset) {
    throw "No se encontró el paquete Windows-Portable.zip en la última release ($($Release.tag_name))."
}
if ("$($Asset.digest)" -notmatch '^sha256:([0-9a-fA-F]{64})$') {
    throw 'GitHub no indica la huella del archivo, así que no se puede comprobar. Inténtalo dentro de unos minutos.'
}
$Sha256 = $Matches[1]

Write-Host "  Versión encontrada: $($Release.tag_name)" -ForegroundColor Green

# 2. Descargar paquete portable en carpeta temporal (sin Mark-of-the-Web al extraer con .NET)
$TempZip = Join-Path ([IO.Path]::GetTempPath()) ("calvoscraft-launcher-" + [Guid]::NewGuid().ToString('N') + ".zip")
Write-Host "  Descargando $($Asset.name)..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TempZip -Headers $Headers -UseBasicParsing
if ((Get-FileHash -LiteralPath $TempZip -Algorithm SHA256).Hash -ne $Sha256) {
    Remove-Item -LiteralPath $TempZip -Force -ErrorAction SilentlyContinue
    throw 'La descarga no ha llegado bien. Vuelve a ejecutar el instalador.'
}

# 3. Cerrar instancia previa si estaba abierta
Get-Process -Name 'calvoscraft-launcher' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400

# 4. Instalar en %LOCALAPPDATA%\CalvosCraftLauncher
Write-Host "  Instalando en $InstallDir..." -ForegroundColor Cyan
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$Root = [IO.Path]::GetFullPath($InstallDir) + [IO.Path]::DirectorySeparatorChar
$Zip = [IO.Compression.ZipFile]::OpenRead($TempZip)
try {
    foreach ($Entry in $Zip.Entries) {
        if ($Entry.Name -eq '') { continue }
        $Dest = [IO.Path]::GetFullPath((Join-Path $InstallDir $Entry.FullName))
        if (-not $Dest.StartsWith($Root, [StringComparison]::OrdinalIgnoreCase)) {
            throw "El paquete contiene una ruta que no es válida: $($Entry.FullName)"
        }
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Dest) | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($Entry, $Dest, $true)
    }
} finally {
    $Zip.Dispose()
    Remove-Item -LiteralPath $TempZip -Force -ErrorAction SilentlyContinue
}

# Quitar cualquier marca de descarga por si Windows la añadió
Get-ChildItem -Path $InstallDir -Recurse -File | Unblock-File -ErrorAction SilentlyContinue

# 5. Crear accesos directos en Escritorio y Menú Inicio
Write-Host '  Creando accesos directos...' -ForegroundColor Cyan
$Wsh = New-Object -ComObject WScript.Shell
$DesktopLnk = Join-Path ([Environment]::GetFolderPath('Desktop')) 'CalvosCraft Launcher.lnk'
$StartMenuLnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'CalvosCraft Launcher.lnk'

foreach ($LnkPath in @($DesktopLnk, $StartMenuLnk)) {
    $Shortcut = $Wsh.CreateShortcut($LnkPath)
    $Shortcut.TargetPath = $ExePath
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = 'Launcher oficial de CalvosCraft (calvos.gg)'
    $Shortcut.Save()
}

Write-Host ''
Write-Host '  ¡CalvosCraft Launcher instalado correctamente!' -ForegroundColor Green
Write-Host '  Abriendo el launcher...' -ForegroundColor Yellow
Write-Host ''

Start-Process -FilePath $ExePath -WorkingDirectory $InstallDir
