# Genera la página de descarga. Los textos están en web/textos, uno por idioma, y
# el número, el peso y la huella salen de la versión publicada en GitHub: la última
# o la que se pida.
# Para verla antes de subirla: ./web/construir.ps1 y abre _web/index.html.
param([string]$Salida = "$PSScriptRoot/../_web", [string]$Version)
$ErrorActionPreference = 'Stop'

$repo = 'Adolfius77/AdolfCleanner'
$sitio = 'https://adolfius77.github.io/AdolfCleanner/'
$raiz = Split-Path $PSScriptRoot

$cabeceras = if ($env:GH_TOKEN) { @{ Authorization = "Bearer $env:GH_TOKEN" } } else { @{} }
$cual = if ($Version) { "tags/v$Version" } else { 'latest' }
$publicada = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/$cual" -Headers $cabeceras
$exe = $publicada.assets | Where-Object name -EQ 'AdolfCleanner.exe'
$comunes = @{
    sitio    = $sitio
    codigo   = "https://github.com/$repo"
    descarga = "https://github.com/$repo/releases/latest/download/AdolfCleanner.exe"
    version  = $publicada.tag_name.TrimStart('v')
    peso     = '{0:N0} MB' -f ($exe.size / 1MB)
    huella   = $exe.digest -replace '^sha256:'
}
# Lo que llega de fuera entra en la página: solo se acepta con su forma exacta.
if ($comunes.version -notmatch '^\d+\.\d+\.\d+$') { throw "Versión inesperada: $($comunes.version)" }
if ($comunes.huella -notmatch '^[0-9a-f]{64}$') { throw "Huella inesperada: $($comunes.huella)" }

$textos = Get-ChildItem "$PSScriptRoot/textos/*.json" | ForEach-Object { Get-Content $_ -Raw | ConvertFrom-Json -AsHashtable } |
    Sort-Object { $_.carpeta }
$espanol = $textos | Where-Object idioma -EQ 'es'
foreach ($t in $textos) {
    $sobran = Compare-Object @($espanol.Keys) @($t.Keys) | ForEach-Object InputObject
    if ($sobran) { throw "Los textos de «$($t.idioma)» no coinciden con los de español: $($sobran -join ', ')" }
}

function Expand-Plantilla([string]$Texto, [hashtable]$Valores) {
    [regex]::Replace($Texto, '\{\{(\w+)\}\}', {
            param($hueco)
            $clave = $hueco.Groups[1].Value
            if (-not $Valores.ContainsKey($clave)) { throw "Falta el valor de {{$clave}}" }
            $Valores[$clave]
        })
}

Remove-Item $Salida -Recurse -Force -ErrorAction SilentlyContinue
New-Item $Salida -ItemType Directory | Out-Null
Copy-Item "$PSScriptRoot/estilo.css", "$PSScriptRoot/*.jpg" $Salida
Copy-Item "$raiz/assets/adolfcleanner.svg" "$Salida/logo.svg"
Copy-Item "$raiz/docs/img" "$Salida/img" -Recurse

$plantilla = Get-Content "$PSScriptRoot/pagina.html" -Raw
$alternativas = @($textos | ForEach-Object { "<link rel=`"alternate`" hreflang=`"$($_.idioma)`" href=`"$sitio$($_.carpeta)`">" })
$alternativas += "<link rel=`"alternate`" hreflang=`"x-default`" href=`"$sitio`">"
foreach ($t in $textos) {
    $valores = $t + $comunes
    $valores.raiz = if ($t.carpeta) { '../' } else { '' }
    $valores.direccion = $sitio + $t.carpeta
    $valores.alternativas = $alternativas -join "`n"
    $valores.idiomas = @($textos | ForEach-Object {
            $actual = if ($_.idioma -eq $t.idioma) { ' aria-current="page"' }
            $destino = if ($_.carpeta) { $valores.raiz + $_.carpeta } elseif ($valores.raiz) { $valores.raiz } else { './' }
            "<a href=`"$destino`" lang=`"$($_.idioma)`" hreflang=`"$($_.idioma)`"$actual>$($_.nombre)</a>"
        }) -join ''
    # Dos pasadas: algunos textos llevan dentro la versión o el peso.
    $html = Expand-Plantilla (Expand-Plantilla $plantilla $valores) $valores
    New-Item "$Salida/$($t.carpeta)" -ItemType Directory -Force | Out-Null
    Set-Content "$Salida/$($t.carpeta)index.html" $html -NoNewline
}

"Página de la versión $($comunes.version) en $($textos.Count) idiomas: $((Resolve-Path $Salida).Path)"
