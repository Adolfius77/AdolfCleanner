# Reúne en una carpeta lo que se publica: el programa, las licencias y las notas.
# Falla si el programa no es de la versión indicada o lleva rutas del equipo
# donde se compiló.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Salida
)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot

$suya = (Get-Item $Exe).VersionInfo.ProductVersion
if ($suya -ne $Version) { throw "El programa dice ser la versión $suya, no la $Version." }

$bytes = [IO.File]::ReadAllBytes((Resolve-Path $Exe))
foreach ($texto in [Text.Encoding]::Latin1.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes)) {
    if ($texto -match '[A-Z]:\\(Users|a)\\[^\0]{0,60}') { throw "El programa lleva dentro una ruta: $($Matches[0])" }
}

# Las novedades de esta versión, tal como están en CHANGELOG.md.
$historial = Get-Content "$raiz/CHANGELOG.md" -Raw
$parte = '(?ms)^## {0}\s*?$(.*?)(?=^## |\z)' -f [regex]::Escape($Version)
if ($historial -notmatch $parte) { throw "CHANGELOG.md no cuenta qué trae la $Version." }
# En la página de una versión no funcionan los enlaces relativos.
$codigo = "https://github.com/Adolfius77/AdolfCleanner/blob/v$Version/"
$novedades = $Matches[1].Trim() -replace '\]\((?!https?:|#)', "]($codigo"

New-Item $Salida -ItemType Directory -Force | Out-Null
Copy-Item $Exe "$Salida/AdolfCleanner.exe"
Copy-Item "$raiz/LICENSE", "$raiz/THIRD-PARTY-NOTICES.txt" $Salida
$huella = (Get-FileHash "$Salida/AdolfCleanner.exe").Hash
$notas = (Get-Content "$raiz/.github/notas.md" -Raw).Replace('{novedades}', $novedades).Replace('{huella}', $huella)
Set-Content "$Salida/notas.md" $notas -NoNewline
Get-ChildItem $Salida | Format-Table Name, Length -AutoSize
$notas
