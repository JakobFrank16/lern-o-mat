<#
Verbindet diesen Windows-PC mit dem ai-connector auf dem vServer.
Danach rechnet Ollama auf diesem PC für den Lern-O-Mat, auch nach einem Neustart.

  verbinden.ps1            verbinden oder reparieren (mehrmals ausführen schadet nicht)
  verbinden.ps1 -Status    zeigen, was läuft
  verbinden.ps1 -Neu       Programm neu laden und neues Token holen
  verbinden.ps1 -Trennen   Autostart, Token und Zugang entfernen

Ausführlich: docs/ki-verbindung.md
#>
param(
    [string]$Server = 'https://ki.apps.diefranks.eu',
    [string]$Name = $env:COMPUTERNAME,
    [switch]$Status,
    [switch]$Neu,
    [switch]$Trennen
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # sonst lädt Windows PowerShell sehr langsam
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Server = $Server.TrimEnd('/')
$Ollama = 'http://127.0.0.1:11434'
$Modell = 'lern-o-mat-vl:8b'
$Grundmodell = 'qwen3-vl:8b-instruct'
# Eigener Ordner: ki/lokal.sh benutzt den darüber und beendet nur sein eigenes Programm.
$Ordner = Join-Path $env:LOCALAPPDATA 'lern-o-mat-ki\vserver'
$Programm = Join-Path $Ordner 'ai-connector.exe'
# Der Dateiname gibt dem Autostart seinen Namen: „ai-connector worker lern-o-mat“.
$Zugang = Join-Path $Ordner 'worker-lern-o-mat.json'

function Gut($text) { Write-Host "  ok  $text" -ForegroundColor Green }
function Schlecht($text) { Write-Host "  --  $text" -ForegroundColor Yellow }

function Rufe($methode, $pfad, $token, $daten) {
    $a = @{ Method = $methode; Uri = "$Server$pfad"; TimeoutSec = 30; Headers = @{}; UseBasicParsing = $true }
    if ($token) { $a.Headers.Authorization = "Bearer $token" }
    if ($daten) {
        $a.ContentType = 'application/json; charset=utf-8'
        $a.Body = [Text.Encoding]::UTF8.GetBytes((ConvertTo-Json $daten -Compress))
    }
    Invoke-RestMethod @a
}

function Statuscode($fehler) {
    if ($fehler.Exception.Response) { [int]$fehler.Exception.Response.StatusCode } else { 0 }
}

# Liefert ein Token für diese Sitzung. Es wird am Ende wieder abgemeldet.
function Anmelden {
    $geheim = Read-Host "Passwort für $Server" -AsSecureString
    $klar = (New-Object Net.NetworkCredential('', $geheim)).Password
    try {
        (Rufe POST '/api/login' $null @{ password = $klar; user = 'admin'; device = "verbinden.ps1 ($Name)" }).token
    } catch {
        switch (Statuscode $_) {
            401 { throw 'Das Passwort stimmt nicht.' }
            429 { throw 'Zu viele Versuche. Warte eine Minute.' }
            default { throw }
        }
    }
}

function Abmelden($sitzung) {
    if ($sitzung) { try { Rufe POST '/api/logout' $sitzung | Out-Null } catch { Schlecht 'Abmelden hat nicht geklappt.' } }
}

function LiesZugang {
    if (Test-Path $Zugang) { Get-Content $Zugang -Raw | ConvertFrom-Json }
}

# Wahr, wenn der Server das gespeicherte Token noch annimmt.
function TokenGilt($z) {
    if (-not $z -or $z.hub -ne $Server) { return $false }
    try {
        Invoke-WebRequest -UseBasicParsing -Method Head -TimeoutSec 30 -Uri "$Server/tools/mlxlab/windows-amd64" -Headers @{ Authorization = "Bearer $($z.token)" } | Out-Null
        $true
    } catch {
        if ((Statuscode $_) -eq 401) { $false } else { throw }
    }
}

# Nur das Programm aus genau diesem Ordner.
function Laufende { Get-Process ai-connector -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Programm } }

function Verbunden {
    foreach ($p in @(Laufende)) {
        if (Get-NetTCPConnection -OwningProcess $p.Id -RemotePort 443 -State Established -ErrorAction SilentlyContinue) { return $true }
    }
    $false
}

function Modelle {
    try { @((Invoke-RestMethod -UseBasicParsing -TimeoutSec 10 -Uri "$Ollama/api/tags").models | ForEach-Object { $_.name }) } catch { $null }
}

function Dienst($schalter) {
    $env:MLXLAB_HOME = $Ordner
    $env:MLXLAB_RUNTIMES = 'ollama'        # nur Ollama anbieten
    & $Programm worker --config $Zugang $schalter | Out-Host
    if ($LASTEXITCODE) { throw "ai-connector worker $schalter ist fehlgeschlagen." }
}

# Claude Code schreibt hier nur Text. Es bekommt Texte aus dem Internet, deshalb darf es weder Dateien lesen noch selbst ins Netz.
# Eine leere Liste hieße „Standard“, darum steht hier ein Werkzeug, das nichts anfasst.
function BeschraenkeClaude {
    [IO.File]::WriteAllText((Join-Path $Ordner 'agents.json'), '{"allowedTools": ["TodoWrite"], "maxSessions": 2}')
}

function ZeigeClaude {
    if (-not (Get-Command claude -ErrorAction SilentlyContinue)) { Schlecht 'Claude Code fehlt. Nur nötig, wenn Claude Lernzettel schreiben soll.'; return }
    $da = $false
    try { $da = (& claude auth status --json | Out-String | ConvertFrom-Json).loggedIn } catch { }
    if ($da) { Gut 'Claude Code ist angemeldet.' } else { Schlecht 'Claude Code ist nicht angemeldet. Führe „claude auth login“ aus.' }
}

function Anhalten {
    if (Test-Path $Programm) { Dienst '--uninstall' }
    @(Laufende) | Stop-Process -Force
    for ($i = 0; $i -lt 20 -and @(Laufende).Count; $i++) { Start-Sleep -Milliseconds 250 }
}

function ZeigeStatus {
    $z = LiesZugang
    if (TokenGilt $z) { Gut 'Der Server kennt diesen PC.' } else { Schlecht 'Der Server kennt diesen PC nicht. verbinden.ps1 ausführen.' }
    if (@(Laufende).Count) { Gut 'Der Worker läuft.' } else { Schlecht 'Der Worker läuft nicht.' }
    if (Verbunden) { Gut "Verbunden mit $Server." } else { Schlecht 'Keine Verbindung zum Server.' }
    $m = Modelle
    if ($null -eq $m) { Schlecht 'Ollama läuft nicht.' }
    elseif ($m -contains $Modell) { Gut "Ollama hat das Modell $Modell." }
    else { Schlecht "Ollama fehlt das Modell $Modell." }
    ZeigeClaude
}

function PruefeModell {
    $m = Modelle
    if ($null -eq $m) { throw 'Ollama läuft nicht. Starte Ollama und führe das Skript noch einmal aus.' }
    if ($m -contains $Modell) { Gut "Ollama hat das Modell $Modell."; return }
    if ($m -notcontains $Grundmodell) {
        if ((Read-Host "Das Modell $Grundmodell fehlt (mehrere GB). Jetzt laden? (j/n)") -ne 'j') { throw 'Ohne Modell geht es nicht weiter.' }
        & ollama pull $Grundmodell | Out-Host
        if ($LASTEXITCODE) { throw 'Das Modell ließ sich nicht laden.' }
    }
    $daten = @{ model = $Modell; from = $Grundmodell; parameters = @{ num_ctx = 16384 }; stream = $false }
    Invoke-RestMethod -UseBasicParsing -Method Post -Uri "$Ollama/api/create" -ContentType 'application/json' -Body (ConvertTo-Json $daten) | Out-Null
    Gut "Modell $Modell angelegt."
}

if ($Status) { ZeigeStatus; exit }

if ($Trennen) {
    $z = LiesZugang
    Anhalten
    if ($z) {
        $sitzung = Anmelden
        try {
            try { Rufe DELETE "/api/workers/$($z.id)" $sitzung | Out-Null } catch { if ((Statuscode $_) -ne 404) { throw } }
        } finally { Abmelden $sitzung }
        Remove-Item $Zugang
    }
    Gut 'Getrennt. Aufträge warten, bis wieder ein PC verbunden ist.'
    exit
}

Write-Host "Verbinde $Name mit $Server"
PruefeModell
New-Item -ItemType Directory -Force -Path $Ordner | Out-Null

$z = LiesZugang
if ($Neu -or -not (TokenGilt $z)) {
    $sitzung = Anmelden
    try {
        if ($z -and $z.id) { try { Rufe DELETE "/api/workers/$($z.id)" $sitzung | Out-Null } catch { if ((Statuscode $_) -ne 404) { throw } } }
        $antwort = Rufe POST '/api/workers' $sitzung @{ name = $Name }
        $z = [pscustomobject]@{ hub = $Server; token = $antwort.token; id = $antwort.worker.id }
        # Ohne BOM, sonst kann der Worker die Datei nicht lesen.
        [IO.File]::WriteAllText($Zugang, (ConvertTo-Json $z))
    } finally { Abmelden $sitzung }
    Gut 'Der Server kennt diesen PC.'
}

if ($Neu -or -not (Test-Path $Programm)) {
    Anhalten
    Invoke-WebRequest -UseBasicParsing -Uri "$Server/tools/mlxlab/windows-amd64" -Headers @{ Authorization = "Bearer $($z.token)" } -OutFile "$Programm.neu"
    Move-Item -Force "$Programm.neu" $Programm
    Gut 'Programm geladen.'
}

BeschraenkeClaude
Dienst '--install'
for ($i = 0; $i -lt 60 -and -not (Verbunden); $i++) { Start-Sleep -Milliseconds 500 }
ZeigeStatus
if (-not (Verbunden)) { exit 1 }
Write-Host 'Fertig. Der Worker startet ab jetzt bei jeder Anmeldung an Windows.'
