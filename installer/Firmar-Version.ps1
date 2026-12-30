# Firma una versión del launcher, estable o beta, con el certificado de Certum y la publica. Se ejecuta en Windows, con
# SimplySign Desktop conectado. La clave no sale de Certum y aquí no se guarda ninguna contraseña ni ningún código.
#   irm https://raw.githubusercontent.com/NkrowOne/CalvosCraft-Launcher/main/installer/Firmar-Version.ps1 | iex
param(
    [string]$Etiqueta, # Por ejemplo, v1.4.0. Si no se indica, la última versión que esté en borrador
    [string]$Carpeta,  # Solo para pruebas: archivos ya descargados. Firma sin subir ni publicar nada
    [string]$Huella    # Solo para pruebas: otro certificado
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$Repo = 'NkrowOne/CalvosCraft-Launcher'
$Trabajo = Join-Path $env:LOCALAPPDATA 'CalvosCraftFirma'

function Paso([string]$Texto) { Write-Host "  $Texto" -ForegroundColor Cyan }
function Comprobar([string]$Error_) { if ($LASTEXITCODE -ne 0) { throw $Error_ } }

# 1. El certificado, antes de descargar nada
if (-not $Huella) {
    $Certificados = @(Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object {
        $_.HasPrivateKey -and $_.Issuer -match 'Certum' -and $_.NotAfter -gt (Get-Date)
    } | Sort-Object NotAfter -Descending)
    if (-not $Certificados) {
        throw 'No se encuentra el certificado. Abre SimplySign Desktop, conéctate con el código del móvil y vuelve a intentarlo.'
    }
    $Huella = $Certificados[0].Thumbprint
    Paso "Certificado: $($Certificados[0].GetNameInfo('SimpleName', $false)), válido hasta el $($Certificados[0].NotAfter.ToString('dd/MM/yyyy'))"
}

# 2. Los archivos sin firmar, tal como los ha compilado GitHub
$Publicar = -not $Carpeta
if ($Publicar) {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
        throw 'Falta GitHub CLI. Instálalo con «winget install GitHub.cli», abre otra ventana de PowerShell y vuelve a intentarlo.'
    }
    gh auth status --hostname github.com | Out-Null
    Comprobar 'Inicia sesión en GitHub con «gh auth login» y vuelve a intentarlo.'
    if (-not $Etiqueta) {
        $Versiones = gh release list --repo $Repo --limit 100 --json 'tagName,isDraft' | ConvertFrom-Json
        Comprobar 'No se han podido consultar las versiones en GitHub.'
        $Etiqueta = $Versiones | Where-Object { $_.isDraft -and $_.tagName -match '^v\d+\.\d+\.\d+(-beta\.\d+)?$' } | Select-Object -First 1 -ExpandProperty tagName
        if (-not $Etiqueta) { throw 'No hay ninguna versión en borrador pendiente de firmar.' }
    }
    if ($Etiqueta -notmatch '^v\d+\.\d+\.\d+(-beta\.\d+)?$') { throw "$Etiqueta no es una versión del launcher." }
    # Una versión publicada no se vuelve a firmar: cambiarían los archivos que ya se están descargando
    $Borrador = gh release view $Etiqueta --repo $Repo --json isDraft --jq .isDraft
    Comprobar "No existe la versión $Etiqueta."
    if ($Borrador -ne 'true') { throw "La versión $Etiqueta ya está publicada." }
    $Ejecucion = (gh run list --repo $Repo --workflow release.yml --branch $Etiqueta --event push --status success --limit 1 --json databaseId | ConvertFrom-Json).databaseId
    Comprobar 'No se han podido consultar las compilaciones en GitHub.'
    if (-not $Ejecucion) { throw "GitHub todavía no ha terminado de compilar $Etiqueta." }

    Paso "Descargando $Etiqueta..."
    $Carpeta = Join-Path $Trabajo $Etiqueta
    if (Test-Path -LiteralPath $Carpeta) { Remove-Item -LiteralPath $Carpeta -Recurse -Force }
    gh run download $Ejecucion --repo $Repo --name windows-para-firmar --dir $Carpeta
    Comprobar 'No se han podido descargar los archivos. GitHub los conserva 90 días.'
}
$Carpeta = (Resolve-Path -LiteralPath $Carpeta).ProviderPath
$Programa = Join-Path $Carpeta 'calvoscraft-launcher.exe'
$Instalador = (Get-ChildItem -LiteralPath $Carpeta -Filter '*-setup.exe' | Select-Object -First 1).FullName
if (-not $Instalador -or -not (Test-Path -LiteralPath $Programa)) { throw 'La descarga está incompleta.' }
if ($Publicar -and (Split-Path $Instalador -Leaf) -notlike "*_$($Etiqueta.Substring(1))_*") {
    throw "El instalador descargado no corresponde a $Etiqueta."
}

# 3. SignTool, la herramienta de Microsoft, de su paquete oficial
$VersionHerramientas = '10.0.28000.3231'
$Herramientas = Join-Path $Trabajo "signtool-$VersionHerramientas"
$SignTool = Join-Path $Herramientas 'bin\10.0.28000.0\x64\signtool.exe'
if (-not (Test-Path -LiteralPath $SignTool)) {
    Paso 'Descargando SignTool...'
    New-Item -ItemType Directory -Force $Trabajo | Out-Null
    $Zip = Join-Path $Trabajo 'signtool.zip'
    Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.buildtools/$VersionHerramientas/microsoft.windows.sdk.buildtools.$VersionHerramientas.nupkg" -OutFile $Zip -UseBasicParsing
    if ((Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash -ne '8a4264ae5b6294fbe74718f954fe276a5ee88c0df2b2483a6e5f53ce2be963d0') {
        throw 'SignTool no ha llegado bien. Vuelve a intentarlo.'
    }
    Expand-Archive -LiteralPath $Zip -DestinationPath $Herramientas -Force
    Remove-Item -LiteralPath $Zip
}
$Opciones = @('sign', '/sha1', $Huella, '/fd', 'sha256', '/tr', 'http://time.certum.pl', '/td', 'sha256', '/d', 'CalvosCraft Launcher')

function Firmar([string[]]$Archivos) {
    & $SignTool $Opciones $Archivos
    Comprobar 'No se ha podido firmar. Comprueba que SimplySign Desktop sigue conectado.'
}

# 4. Primero el programa y los complementos del instalador; después se crea el instalador con ellos dentro
Paso 'Firmando el programa...'
# También el compilador del instalador, que se ejecuta aquí: el Control inteligente de aplicaciones bloquea lo que no
# conoce ni está firmado
$Compilador = Get-ChildItem (Join-Path $Carpeta 'nsis') -Recurse -Include makensis.exe, zlib1.dll
$Complementos = Get-ChildItem (Join-Path $Carpeta 'piezas'), (Join-Path $Carpeta 'nsis\Plugins\x86-unicode') -Recurse -Include nsis_tauri_utils.dll, System.dll, nsDialogs.dll, StartMenu.dll, LangDLL.dll
Firmar (@($Programa) + @(@($Compilador) + @($Complementos) | ForEach-Object { $_.FullName }))

Paso 'Creando el instalador...'
$Guion = Join-Path $Carpeta 'instalador\installer.nsi'
$Texto = [IO.File]::ReadAllText($Guion).Replace('@RAIZ@', $Carpeta)
$Texto = $Texto -replace '(?m)^!define OUTFILE .*$', '!define OUTFILE "instalador-nuevo.exe"'
# El desinstalador solo existe mientras se crea el instalador: NSIS llama a esta orden para firmarlo
$Orden = Join-Path $Carpeta 'firmar.cmd'
$Argumentos = ($Opciones | ForEach-Object { if ($_ -match ' ') { "`"$_`"" } else { $_ } }) -join ' '
[IO.File]::WriteAllText($Orden, "@chcp 65001 >nul`r`n@`"$SignTool`" $Argumentos %1`r`n", [Text.UTF8Encoding]::new($false))
$Texto = $Texto.TrimEnd() + "`r`n!uninstfinalize '`"$Orden`" `"%1`"' = 0`r`n"
$GuionFinal = Join-Path $Carpeta 'instalador\firmado.nsi'
[IO.File]::WriteAllText($GuionFinal, $Texto, [Text.UTF8Encoding]::new($true))
& (Join-Path $Carpeta 'nsis\makensis.exe') -INPUTCHARSET UTF8 -OUTPUTCHARSET UTF8 -V1 $GuionFinal
Comprobar 'No se ha podido crear el instalador.'
Move-Item -LiteralPath (Join-Path $Carpeta 'instalador\instalador-nuevo.exe') $Instalador -Force
Firmar @($Instalador)

& $SignTool verify /pa /all /tw $Programa $Instalador
Comprobar 'La firma no es válida. No se ha publicado nada.'

$Portable = Join-Path $Carpeta 'CalvosCraft-Launcher-Windows-Portable.zip'
Compress-Archive -LiteralPath $Programa -DestinationPath $Portable -Force
if (-not $Publicar) {
    Write-Host '  Firma de prueba terminada.' -ForegroundColor Green
    return
}

# 5. Se sustituyen los archivos del borrador. GitHub calcula entonces la huella que comprueba el actualizador
Paso 'Subiendo los archivos firmados...'
# GitHub cambia los espacios del nombre por puntos
$ParaSubir = Join-Path $Carpeta (Split-Path $Instalador -Leaf).Replace(' ', '.')
if ($ParaSubir -ne $Instalador) { Move-Item -LiteralPath $Instalador $ParaSubir -Force }
gh release upload $Etiqueta $ParaSubir $Portable --repo $Repo --clobber
Comprobar 'No se han podido subir los archivos. La versión sigue en borrador.'
$Subidos = @((gh release view $Etiqueta --repo $Repo --json assets | ConvertFrom-Json).assets | ForEach-Object { "$($_.name) $($_.digest)" })
Comprobar 'No se han podido comprobar los archivos subidos. La versión sigue en borrador.'
foreach ($Archivo in $ParaSubir, $Portable) {
    $Esperado = "$(Split-Path $Archivo -Leaf) sha256:$((Get-FileHash -LiteralPath $Archivo -Algorithm SHA256).Hash.ToLower())"
    if ($Subidos -notcontains $Esperado) { throw "$(Split-Path $Archivo -Leaf) no coincide con el archivo firmado. La versión sigue en borrador." }
}
if (@($Subidos -like '*setup.exe *').Count -ne 1) { throw 'Hay más de un instalador en la versión. Sigue en borrador.' }

# Una beta nunca debe constar como la última: es la que reciben los jugadores del canal estable
$Canal = if ($Etiqueta -like '*-beta.*') { '--prerelease', '--latest=false' } else { '--prerelease=false', '--latest' }
gh release edit $Etiqueta --repo $Repo --draft=false $Canal
Comprobar 'Los archivos están firmados, pero no se ha podido publicar la versión.'
Write-Host "  $Etiqueta está firmada y publicada." -ForegroundColor Green
