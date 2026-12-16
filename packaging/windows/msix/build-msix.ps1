<#
  Empaqueta Hive Agents (Rune) para Windows como MSIX: Hive.Agents_x64.msix.

  Qué lleva: hive-desktop-rune.exe y, junto a él, hive-gateway-rust.exe (la app lo busca ahí).

  Firma: por defecto el MSIX sale SIN firmar, que es lo que pide la Microsoft Store (ella lo firma al publicar). Un MSIX
  sin firmar NO se instala con doble clic. Para instalarlo a mano hay que firmarlo: con MSIX_SIGN_PFX_BASE64 (un .pfx en
  base64) y MSIX_SIGN_PFX_PASSWORD se firma aquí mismo, y el Publisher debe ser el del certificado (MSIX_PUBLISHER).

  Variables de entorno (todas opcionales; los valores de la Store salen de Partner Center → Identidad del producto):
    MSIX_IDENTITY_NAME            Package/Identity/Name            (por defecto Hive.Agents)
    MSIX_PUBLISHER                Package/Identity/Publisher       (por defecto CN=Hive)
    MSIX_PUBLISHER_DISPLAY_NAME   PublisherDisplayName             (por defecto Hive)
    MSIX_DISPLAY_NAME             DisplayName                      (por defecto Hive Agents)
    MSIX_SIGN_PFX_BASE64, MSIX_SIGN_PFX_PASSWORD   firma opcional
#>
param(
  [Parameter(Mandatory = $true)][string]$Version,     # x.y.z
  [Parameter(Mandatory = $true)][string]$StageDir,    # carpeta con hive-desktop-rune.exe y hive-gateway-rust.exe
  [Parameter(Mandatory = $true)][string]$OutDir
)
$ErrorActionPreference = 'Stop'

function Env-Or($name, $default) {
  $v = (Get-Item "env:$name" -ErrorAction SilentlyContinue).Value
  if ($v) { $v } else { $default }
}
$identity = Env-Or 'MSIX_IDENTITY_NAME' 'Hive.Agents'
$publisher = Env-Or 'MSIX_PUBLISHER' 'CN=Hive'
$publisherName = Env-Or 'MSIX_PUBLISHER_DISPLAY_NAME' 'Hive'
$displayName = Env-Or 'MSIX_DISPLAY_NAME' 'Hive Agents'

# MSIX exige 4 componentes y la Store reserva el último (debe ser 0).
$parts = @((($Version -split '[-+]')[0]) -split '\.')
while ($parts.Count -lt 3) { $parts += '0' }
$msixVersion = "$($parts[0]).$($parts[1]).$($parts[2]).0"

$stage = Join-Path ([IO.Path]::GetTempPath()) "hive-msix-stage"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path "$stage\Assets" | Out-Null
foreach ($exe in 'hive-desktop-rune.exe', 'hive-gateway-rust.exe') {
  if (-not (Test-Path "$StageDir\$exe")) { throw "Falta $exe en $StageDir" }
  Copy-Item "$StageDir\$exe" $stage
}
Copy-Item "$PSScriptRoot\Assets\*.png" "$stage\Assets"

$manifest = Get-Content "$PSScriptRoot\AppxManifest.xml.template" -Raw -Encoding UTF8
$manifest = $manifest.
  Replace('{{IDENTITY_NAME}}', $identity).
  Replace('{{PUBLISHER}}', [Security.SecurityElement]::Escape($publisher)).
  Replace('{{PUBLISHER_DISPLAY_NAME}}', [Security.SecurityElement]::Escape($publisherName)).
  Replace('{{DISPLAY_NAME}}', [Security.SecurityElement]::Escape($displayName)).
  Replace('{{VERSION}}', $msixVersion)
[xml]$null = $manifest   # falla aquí si el XML quedó mal formado
[IO.File]::WriteAllText("$stage\AppxManifest.xml", $manifest, (New-Object Text.UTF8Encoding $false))

$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$tool = { param($n) Get-ChildItem "$kits\*\x64\$n" -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1 }
$makeappx = & $tool 'makeappx.exe'
if (-not $makeappx) { throw "makeappx.exe no está instalado (Windows SDK)." }

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$output = Join-Path (Resolve-Path $OutDir) 'Hive.Agents_x64.msix'
if (Test-Path $output) { Remove-Item $output -Force }
& $makeappx.FullName pack /d $stage /p $output /o
if ($LASTEXITCODE -ne 0) { throw "makeappx falló con código $LASTEXITCODE" }

if ($env:MSIX_SIGN_PFX_BASE64) {
  $signtool = & $tool 'signtool.exe'
  if (-not $signtool) { throw "signtool.exe no está instalado (Windows SDK)." }
  $pfx = Join-Path ([IO.Path]::GetTempPath()) 'hive-msix-sign.pfx'
  [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:MSIX_SIGN_PFX_BASE64))
  try {
    & $signtool.FullName sign /fd SHA256 /f $pfx /p $env:MSIX_SIGN_PFX_PASSWORD /tr http://timestamp.digicert.com /td SHA256 $output
    if ($LASTEXITCODE -ne 0) { throw "signtool falló con código $LASTEXITCODE" }
  } finally { Remove-Item $pfx -Force -ErrorAction SilentlyContinue }
  Write-Host "MSIX firmado."
} else {
  Write-Host "MSIX sin firmar (lo firma la Store al publicar; para instalarlo a mano hay que firmarlo)."
}
Remove-Item $stage -Recurse -Force
Write-Host "MSIX generado: $output (versión $msixVersion)"
