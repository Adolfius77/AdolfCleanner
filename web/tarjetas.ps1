# Dibuja la imagen que sale al compartir la página, una por idioma, a partir de su
# portada. Solo hace falta repetirlo si cambian el lema o el dibujo.
$ErrorActionPreference = 'Stop'

$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$temporal = Join-Path ([IO.Path]::GetTempPath()) "tarjetas-$PID"
$ajustes = @'
<style>
  nav, .idiomas, .boton, .datos, section, footer { display: none !important; }
  * { animation: none !important; }
  .portada { height: 630px; }
  .ancho { width: 1080px; }
  header { padding-block: 44px 0; }
  .marca { font-size: 32px; gap: 18px; }
  .marca img { width: 60px; height: 60px; }
  .entrada { grid-template-columns: 590px 1fr; padding-block: 0; }
  h1 { font-size: 68px; }
  .entrada .lead { font-size: 25px; margin-bottom: 0; }
</style>
'@
try {
    & "$PSScriptRoot/construir.ps1" -Salida "$temporal/web"
    foreach ($pagina in Get-ChildItem "$temporal/web" -Filter index.html -Recurse) {
        $html = Get-Content $pagina -Raw
        $idioma = [regex]::Match($html, '<html lang="(\w+)"').Groups[1].Value
        Set-Content $pagina $html.Replace('</head>', "$ajustes</head>")
        $foto = "$PSScriptRoot\tarjeta-$idioma.jpg"
        $opciones = '--headless', '--no-first-run', '--hide-scrollbars', '--window-size=1200,630',
            "--user-data-dir=$temporal\perfil", "--screenshot=$foto", ([uri]$pagina.FullName).AbsoluteUri
        Start-Process $edge $opciones -Wait
        '{0}: {1:N0} KB' -f (Split-Path $foto -Leaf), ((Get-Item $foto).Length / 1KB)
    }
}
finally { Remove-Item $temporal -Recurse -Force -ErrorAction SilentlyContinue }
