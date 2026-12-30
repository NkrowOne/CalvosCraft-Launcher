# Lo ejecuta GitHub Actions al compilar a mano: firma con un certificado temporal, instala el resultado y comprueba
# que el instalador, el programa y el desinstalador llevan una firma válida y con hora.
$ErrorActionPreference = 'Stop'
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Prueba de firma' -CertStoreLocation Cert:\CurrentUser\My
Export-Certificate -Cert $cert -FilePath prueba.cer | Out-Null
Import-Certificate prueba.cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
$orden = [IO.File]::ReadAllText("$PSScriptRoot/Firmar-Version.ps1") # Sin BOM, como la recibe «irm»
& ([scriptblock]::Create($orden)) -Carpeta para-firmar -Huella $cert.Thumbprint

$setup = (Get-ChildItem para-firmar/*-setup.exe).FullName
Start-Process $setup -ArgumentList '/S' -Wait
$clave = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object DisplayName -eq 'CalvosCraft Launcher'
$carpeta = $clave.InstallLocation.Trim('"')
$malas = @(Get-Item $setup; Get-ChildItem $carpeta -Filter *.exe) | ForEach-Object {
  $firma = Get-AuthenticodeSignature $_.FullName
  Write-Host "$($_.Name): $($firma.Status), $($firma.SignerCertificate.Subject), con hora: $([bool]$firma.TimeStamperCertificate)"
  if ($firma.Status -ne 'Valid' -or -not $firma.TimeStamperCertificate) { $_ }
}
if ($malas -or (Get-ChildItem $carpeta -Filter *.exe).Count -lt 2) { throw 'Falta alguna firma.' }
