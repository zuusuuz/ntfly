# Prints how much memory the background service takes on Windows.
# Usage: memory.ps1 <ntflyd.exe> <ntfy.exe>
# "Private set" is what the task manager shows. "Committed" also counts what was moved out of memory.
param([string]$Service, [string]$Ntfy)
$ErrorActionPreference = 'Stop'
$dir = Join-Path ([IO.Path]::GetTempPath()) "ntfly-memory-$PID"
New-Item -ItemType Directory "$dir\ntfly" | Out-Null
$url = 'http://127.0.0.1:2587'
$server = Start-Process $Ntfy "serve --listen-http 127.0.0.1:2587 --base-url $url --cache-file $dir\cache.db --visitor-request-limit-burst 10000" -PassThru
Start-Sleep 3

function Send($topic, $count) {
    foreach ($i in 1..$count) {
        $text = "Some **bold** text number $i. " + ('lorem ipsum ' * 20)
        Invoke-RestMethod "$url/$topic" -Method Post -Body $text -Headers @{ Title = "Message $i"; Markdown = 'yes' } | Out-Null
    }
}

$topics = 0..4 | ForEach-Object { "t$_" }
foreach ($topic in $topics) { Send $topic 12 }
$config = "[[server]]`nurl = `"$url`"`n" + (($topics | ForEach-Object { "[[server.topic]]`nname = `"$_`"`n" }) -join '')
[IO.File]::WriteAllText("$dir\ntfly\config.toml", $config)

function Show($what) {
    $p = Get-Process -Id $daemon.Id
    $private = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($daemon.Id)").WorkingSetPrivate
    '{0,-28} private set {1,5:N1} MB   committed {2,5:N1} MB   whole set {3,5:N1} MB   threads {4}   modules {5}' -f `
        $what, ($private / 1MB), ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB), $p.Threads.Count, $p.Modules.Count
}

$env:APPDATA = $dir
$env:LOCALAPPDATA = $dir
$daemon = Start-Process (Resolve-Path $Service) -PassThru -RedirectStandardError "$dir\errors.txt"
try {
    Start-Sleep 3
    Show 'connected'
    Start-Sleep 8
    Show 'connected and at rest'
    Send t1 30
    Show 'after 30 messages'
    Start-Sleep 9
    Show 'after that, at rest'
    Start-Sleep 50
    Show 'a minute later'
    Get-Content "$dir\errors.txt" | Select-Object -First 5
}
finally {
    Stop-Process $daemon, $server -ErrorAction SilentlyContinue
}
