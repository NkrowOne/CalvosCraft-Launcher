# Lo ejecuta GitHub Actions después de compilar en Windows. Reúne en una carpeta el programa sin firmar y todas las
# piezas con las que Tauri ha creado el instalador, para que Firmar-Version.ps1 pueda firmar el programa y volver a
# crear el instalador en otro ordenador, sin compilar nada.
param([string]$Destino = 'para-firmar')

$ErrorActionPreference = 'Stop'
$Compilado = Resolve-Path 'src-tauri/target/release'
$Guion = Get-ChildItem "$Compilado/nsis" -Recurse -Filter installer.nsi | Select-Object -First 1
$Instalador = Get-ChildItem "$Compilado/bundle/nsis/*-setup.exe" | Select-Object -First 1
$Compilador = Get-ChildItem "$env:LOCALAPPDATA/tauri" -Recurse -Filter makensis.exe | Sort-Object { $_.FullName.Length } | Select-Object -First 1
if (-not ($Guion -and $Instalador -and $Compilador)) { throw 'Falta el guion del instalador, el instalador o makensis.exe.' }

New-Item -ItemType Directory -Force "$Destino/instalador", "$Destino/piezas" | Out-Null
Copy-Item "$Compilado/calvoscraft-launcher.exe", $Instalador.FullName $Destino
Copy-Item $Compilador.Directory.FullName "$Destino/nsis" -Recurse
Copy-Item "$($Guion.Directory.FullName)/*" "$Destino/instalador" -Recurse

# El guion usa las rutas de este ordenador: cada pieza se copia y su ruta pasa a depender de @RAIZ@
$Texto = [IO.File]::ReadAllText($Guion.FullName)
$Rutas = [regex]::Matches($Texto, '"([A-Za-z]:\\[^"\r\n]+)"') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique
$n = 0
foreach ($Ruta in $Rutas) {
    if ((Split-Path $Ruta -Leaf) -eq 'calvoscraft-launcher.exe') {
        $Nueva = '@RAIZ@\calvoscraft-launcher.exe'
    } elseif (Test-Path -LiteralPath $Ruta -PathType Leaf) {
        $n++
        New-Item -ItemType Directory "$Destino/piezas/$n" | Out-Null
        Copy-Item -LiteralPath $Ruta "$Destino/piezas/$n"
        $Nueva = "@RAIZ@\piezas\$n\$(Split-Path $Ruta -Leaf)"
    } elseif ((Test-Path -LiteralPath $Ruta -PathType Container) -and $Ruta -match '\\Plugins(\\|$)') {
        $n++
        Copy-Item -LiteralPath $Ruta "$Destino/piezas/$n" -Recurse
        $Nueva = "@RAIZ@\piezas\$n"
    } elseif ($Texto.Contains("!define TAURIDIR `"$Ruta`"")) {
        $Nueva = '@RAIZ@' # Solo la usan los guiones que la piden, y el nuestro no lo hace
    } else {
        throw "El instalador usa una ruta que no se sabe trasladar: $Ruta"
    }
    $Texto = $Texto.Replace("`"$Ruta`"", "`"$Nueva`"")
}
if ($Texto -match '"[A-Za-z]:\\') { throw 'El instalador conserva alguna ruta de este ordenador.' }
[IO.File]::WriteAllText("$(Resolve-Path $Destino)/instalador/installer.nsi", $Texto, [Text.UTF8Encoding]::new($true))
Write-Host "Preparadas $n piezas para firmar $($Instalador.Name)."
