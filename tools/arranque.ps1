# Abre la app, espera a su ventana, le hace una foto y la cierra. Falla si algo
# de eso no ocurre. Sirve para saber si arranca en un Windows recién instalado.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Foto,
    [int]$Espera = 30
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$user32 = Add-Type -Namespace Win32 -Name User32 -PassThru -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, [Out] int[] rect);
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
'@

function Save-Foto([IntPtr]$Ventana, [string]$Ruta) {
    $borde = [int[]]::new(4) # izquierda, arriba, derecha y abajo
    [void]$user32::GetWindowRect($Ventana, $borde)
    $imagen = [Drawing.Bitmap]::new($borde[2] - $borde[0], $borde[3] - $borde[1])
    $lienzo = [Drawing.Graphics]::FromImage($imagen)
    $dc = $lienzo.GetHdc()
    $contenidoCompleto = 2
    $hecha = $user32::PrintWindow($Ventana, $dc, $contenidoCompleto)
    $lienzo.ReleaseHdc($dc)
    if (-not $hecha) { throw 'No se pudo hacer la foto.' }
    $imagen.Save($Ruta)
}

# Solo con las bibliotecas de Windows: si la app necesita otra, no se abre.
$ruta = $env:PATH
$env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
$app = Start-Process (Resolve-Path $Exe) -PassThru
$env:PATH = $ruta
try {
    $reloj = [Diagnostics.Stopwatch]::StartNew()
    while ($app.MainWindowHandle -eq 0) {
        if ($app.HasExited) { throw "La app se cerró sola con el código $($app.ExitCode)." }
        if ($reloj.Elapsed.TotalSeconds -gt $Espera) { throw "Ninguna ventana en $Espera segundos." }
        Start-Sleep -Milliseconds 100
        $app.Refresh()
    }
    "Ventana «$($app.MainWindowTitle)» en $($reloj.ElapsedMilliseconds) ms."
    # Deja que lleguen las primeras lecturas y termine la animación de entrada.
    Start-Sleep -Seconds 4
    $app.Refresh()
    if (-not $app.Responding) { throw 'La ventana no responde.' }
    Save-Foto $app.MainWindowHandle (Join-Path $PWD $Foto)
    "Memoria: $([int]($app.WorkingSet64 / 1MB)) MB."
    [void]$app.CloseMainWindow()
    if (-not $app.WaitForExit(10000)) { throw 'La app no se cerró al pedírselo.' }
    if ($app.ExitCode -ne 0) { throw "La app terminó con el código $($app.ExitCode)." }
    'Se abre y se cierra bien.'
} finally {
    if (-not $app.HasExited) { $app.Kill() }
}
