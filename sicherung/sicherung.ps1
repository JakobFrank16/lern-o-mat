<#
Holt jeden Tag eine verschlüsselte Sicherung vom Lern-O-Mat auf diesen Windows-PC.

  sicherung.ps1 -Code …   einrichten: PC verbinden, gleich einmal holen, danach jeden Tag um 18 Uhr
  sicherung.ps1 -Jetzt    jetzt holen (macht auch die tägliche Aufgabe)
  sicherung.ps1 -Status   zeigen, was da ist
  sicherung.ps1 -Weg      nicht mehr holen; die Dateien bleiben

War der PC um 18 Uhr aus, holt er es nach, sobald er wieder an ist.
Lesen lässt sich eine Datei nur mit dem Code auf dem Papier: deploy/README.md
#>
param(
    [string]$App = 'https://lern-o-mat.apps.diefranks.eu',
    [string]$Ordner = (Join-Path $env:LOCALAPPDATA 'lern-o-mat-sicherung'),
    [string]$Code,
    [switch]$Jetzt,
    [switch]$Status,
    [switch]$Weg,
    [switch]$OhneZeitplan
)
$ErrorActionPreference = 'Stop'
# Nur der Satz, der hilft, ohne die Stelle im Skript.
trap { Write-Host "  --  $($_.Exception.Message)" -ForegroundColor Yellow; exit 1 }
$ProgressPreference = 'SilentlyContinue'   # sonst lädt Windows PowerShell sehr langsam
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Aufgabe = 'Lern-O-Mat Sicherung'
$Behalten = 30
$Zugang = Join-Path $Ordner 'zugang.json'
$Protokoll = Join-Path $Ordner 'protokoll.txt'

function Gut($text) { Write-Host "  ok  $text" -ForegroundColor Green }
function Schlecht($text) { Write-Host "  --  $text" -ForegroundColor Yellow }
function Statuscode($fehler) { if ($fehler.Exception.Response) { [int]$fehler.Exception.Response.StatusCode } else { 0 } }
function Notiere($text) { Add-Content -Path $Protokoll -Encoding UTF8 -Value ('{0:dd.MM.yyyy HH:mm} {1}' -f (Get-Date), $text) }

# Nur die eigenen Dateien, die neueste zuerst. Anderes im Ordner bleibt unberührt.
function Sicherungen {
    @(Get-ChildItem -Path $Ordner -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^lern-o-mat-\d{4}-\d\d-\d\d\.lomsich$' } | Sort-Object Name -Descending)
}

function Verbinde {
    $eingabe = if ($Code) { $Code } else { Read-Host 'Code aus der App (Verwaltung, Sicherung, PC verbinden)' }
    if (-not $eingabe) { throw 'Ohne Code geht es nicht. Gib ihn gleich mit: make sicherung-einrichten CODE=ABCD-EFGH' }
    $daten = ConvertTo-Json @{ code = $eingabe; name = $env:COMPUTERNAME } -Compress
    try {
        $a = Invoke-RestMethod -UseBasicParsing -Method Post -TimeoutSec 60 -Uri "$App/api/sicherung/verbinden" -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($daten))
    } catch {
        if ((Statuscode $_) -eq 401) { throw 'Der Code stimmt nicht oder ist abgelaufen. Hol dir in der App einen neuen.' }
        throw
    }
    New-Item -ItemType Directory -Force -Path $Ordner | Out-Null
    # Windows verschlüsselt den Zugang so, dass ihn nur dieses Benutzerkonto auf diesem PC lesen kann.
    $geheim = ConvertFrom-SecureString (ConvertTo-SecureString $a.token -AsPlainText -Force)
    [IO.File]::WriteAllText($Zugang, (ConvertTo-Json @{ app = $App; zugang = $geheim }))
    Gut 'Dieser PC ist verbunden.'
}

function LiesZugang {
    $z = if (Test-Path $Zugang) { Get-Content $Zugang -Raw | ConvertFrom-Json }
    if (-not $z.zugang) { throw 'Dieser PC ist noch nicht verbunden: make sicherung-einrichten' }
    $token = (New-Object Net.NetworkCredential('', (ConvertTo-SecureString $z.zugang))).Password
    @{ App = $z.app; Kopf = @{ Authorization = "Bearer $token" } }
}

function Hole {
    $z = LiesZugang
    # Beim nächsten Mal wird eine abgebrochene Datei überschrieben.
    $teil = Join-Path $Ordner 'unterwegs.teil'
    try {
        $antwort = Invoke-WebRequest -UseBasicParsing -TimeoutSec 1800 -Uri "$($z.App)/api/sicherung/datei" -Headers $z.Kopf -OutFile $teil -PassThru
        $soll = [string]$antwort.Headers['x-pruefsumme']
        $ist = (Get-FileHash -Algorithm SHA256 $teil).Hash.ToLower()
        if (-not $soll -or $soll -ne $ist) { throw 'Die Datei kam nicht vollständig an.' }
        $ziel = Join-Path $Ordner ('lern-o-mat-{0:yyyy-MM-dd}.lomsich' -f (Get-Date))
        Move-Item -Force $teil $ziel
        # Erst jetzt gilt sie: Die App zeigt nur bestätigte Sicherungen.
        Invoke-RestMethod -UseBasicParsing -Method Post -TimeoutSec 60 -Uri "$($z.App)/api/sicherung/fertig" -Headers $z.Kopf -ContentType 'application/json' -Body (ConvertTo-Json $ist) | Out-Null
    } catch {
        $text = if ((Statuscode $_) -eq 401) { 'Dieser PC ist nicht mehr verbunden. Hol dir in der App einen neuen Code.' } else { $_.Exception.Message }
        Notiere "Fehler: $text"
        throw $text
    }
    # Die neuesten 30 bleiben.
    Sicherungen | Select-Object -Skip $Behalten | ForEach-Object { [IO.File]::Delete($_.FullName) }
    Notiere ('ok, {0:n1} MB' -f ((Get-Item $ziel).Length / 1MB))
    Gut "Gesichert: $ziel"
}

function Plane {
    # Eine eigene Kopie, denn der Ordner in WSL ist nicht immer erreichbar.
    $skript = Join-Path $Ordner 'sicherung.ps1'
    if ($PSCommandPath -ne $skript) { Copy-Item -Force $PSCommandPath $skript }
    # „conhost --headless“ öffnet kein Fenster.
    $tun = New-ScheduledTaskAction -Execute (Join-Path $env:SystemRoot 'System32\conhost.exe') -Argument "--headless powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$skript`" -Ordner `"$Ordner`" -Jetzt"
    $wann = New-ScheduledTaskTrigger -Daily -At '18:00'
    $wie = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -RunOnlyIfNetworkAvailable -ExecutionTimeLimit (New-TimeSpan -Hours 1) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 15)
    Register-ScheduledTask -TaskName $Aufgabe -Action $tun -Trigger $wann -Settings $wie -Description 'Holt jeden Tag eine verschlüsselte Sicherung vom Lern-O-Mat.' -Force | Out-Null
    Gut 'Ab jetzt holt dieser PC jeden Tag um 18 Uhr eine Sicherung.'
}

function ZeigeStatus {
    if (Get-ScheduledTask -TaskName $Aufgabe -ErrorAction SilentlyContinue) { Gut 'Die tägliche Aufgabe ist eingerichtet.' } else { Schlecht 'Keine tägliche Aufgabe. Einrichten: make sicherung-einrichten' }
    $l = @(Sicherungen)
    if ($l.Count) { Gut ('{0} Sicherungen in {1}, die neueste vom {2:dd.MM.yyyy HH:mm}' -f $l.Count, $Ordner, $l[0].LastWriteTime) } else { Schlecht 'Noch keine Sicherung da.' }
    if (Test-Path $Protokoll) { Get-Content $Protokoll -Tail 3 -Encoding UTF8 | ForEach-Object { Write-Host "      $_" } }
}

if ($Status) { ZeigeStatus; exit }
if ($Jetzt) { Hole; exit }
if ($Weg) {
    if (Get-ScheduledTask -TaskName $Aufgabe -ErrorAction SilentlyContinue) { Unregister-ScheduledTask -TaskName $Aufgabe -Confirm:$false }
    if (Test-Path $Zugang) { [IO.File]::WriteAllText($Zugang, '{}') }
    Gut "Dieser PC holt nichts mehr. Die Sicherungen liegen noch in $Ordner."
    exit
}
$App = $App.TrimEnd('/')
Verbinde
Hole
if (-not $OhneZeitplan) { Plane }
