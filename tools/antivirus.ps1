# Analiza un archivo con Microsoft Defender, el antivirus que trae Windows, y
# falla si lo marca. Está pensado para los equipos de GitHub, que lo traen
# desactivado: aquí se actualiza y se usa solo para este archivo.
param([Parameter(Mandatory)][string]$Archivo)
$ErrorActionPreference = 'Stop'

$carpeta = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Defender').InstallLocation
$defender = Join-Path $carpeta 'MpCmdRun.exe'

# Con -DisableRemediation no borra nada y no hace caso de las carpetas excluidas.
# Devuelve 0 si está limpio y 2 si lo marca o si no puede analizarlo.
function Test-Limpio([string]$Ruta) {
    & $defender -Scan -ScanType 3 -File $Ruta -DisableRemediation | Out-Host
    $LASTEXITCODE -eq 0
}
function Write-Resumen([string]$Texto) {
    $Texto
    if ($env:GITHUB_STEP_SUMMARY) { $Texto >> $env:GITHUB_STEP_SUMMARY }
}

# Consulta también a la nube, como en los equipos de la gente, sin enviar el archivo.
Set-MpPreference -MAPSReporting Advanced -SubmitSamplesConsent NeverSend
& $defender -SignatureUpdate | Out-Host
$estado = Get-MpComputerStatus
$firmas = "Microsoft Defender con las definiciones $($estado.AntivirusSignatureVersion)"

# Archivo inofensivo que todos los antivirus deben reconocer (eicar.org). Si este
# no lo hace, su «limpio» no vale. Va partido para que nadie marque este guion.
$prueba = Join-Path ([IO.Path]::GetTempPath()) 'eicar.com'
[IO.File]::WriteAllText($prueba, 'X5O!P%@AP[4\PZX54(P^)7CC)7}$EICAR' + '-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*')
if (Test-Limpio $prueba) { throw "$firmas no reconoce el archivo de prueba, así que no sirve de control." }
Remove-Item $prueba -ErrorAction SilentlyContinue

$exe = (Resolve-Path $Archivo).Path
$huella = (Get-FileHash $exe).Hash
if (-not (Test-Limpio $exe)) {
    Write-Resumen "**$firmas marca el archivo.** SHA-256: ``$huella``"
    throw 'Avisa a Microsoft con los pasos de docs/DESARROLLO.md y, cuando lo resuelva, repite solo este trabajo.'
}
Write-Resumen "$firmas no encuentra nada. SHA-256: ``$huella``"
