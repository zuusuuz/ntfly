# Installs Ntfly silently, uses it once, and removes it again. For test machines only: it replaces an
# installed Ntfly and its settings. Leaves pictures of the screen in target\windows\shots.
# Usage: try.ps1 <ntfy.exe>
param([string]$Ntfy)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$shots = 'target\windows\shots'
New-Item -ItemType Directory -Force $shots | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Shoot($name) {
    $area = [Windows.Forms.SystemInformation]::VirtualScreen
    $picture = New-Object Drawing.Bitmap $area.Width, $area.Height
    [Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $picture.Save((Join-Path (Resolve-Path $shots) "$name.png"))
}
function Is($what, $true_) { if ($true_) { "ok: $what" } else { Shoot 'failed'; throw "failed: $what" } }
# Start-Process -Wait would also wait for what the program leaves running, such as the service.
function Run($file, $arguments) {
    $p = Start-Process $file $arguments -PassThru
    $p.Handle | Out-Null # Without it the exit code is lost.
    if (-not $p.WaitForExit(120000)) { Shoot 'stuck'; throw "$file $arguments does not end" }
    $p.ExitCode
}

$url = 'http://127.0.0.1:2588'
$data = Join-Path ([IO.Path]::GetTempPath()) "ntfly-try-$PID"
New-Item -ItemType Directory "$data\files" | Out-Null
$server = Start-Process $Ntfy "serve --listen-http 127.0.0.1:2588 --base-url $url --cache-file $data\cache.db --attachment-cache-dir $data\files" -PassThru
New-Item -ItemType Directory -Force "$env:APPDATA\ntfly" | Out-Null
[IO.File]::WriteAllText("$env:APPDATA\ntfly\config.toml", "[[server]]`nurl = `"$url`"`n[[server.topic]]`nname = `"home`"`n[[server.topic]]`nname = `"school`"`n[[rule]]`nwords = `"bed`"`ndo = `"highlight`"`ncolor = `"#e5a50a`"`n")

$app = "$env:LOCALAPPDATA\Programs\Ntfly"
$setup = (Get-ChildItem target\windows\Ntfly-*-setup.exe).FullName
# Twice, as an update does it while Ntfly runs.
foreach ($i in 1..2) {
    Is "installed ($i)" ((Run $setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART') -eq 0)
    Start-Sleep 3
    Is "the service runs ($i)" (@(Get-Process ntflyd -ErrorAction SilentlyContinue).Count -eq 1)
}
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
Is 'starts at login' ((Get-ItemProperty $run).Ntfly -like '*ntflyd.exe*')
Is 'start menu' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Ntfly.lnk")

# Qt must come from the installed folder alone.
$env:PATH = "$env:SystemRoot\system32;$env:SystemRoot"
Is 'the terminal command' ((Run "$app\ntfly.exe" '--to home --title Dinner --message Ready') -eq 0)
$errors = "$data\window.txt"
# Lets Qt tell what draws the window.
$env:QSG_INFO = 1; $env:QT_FORCE_STDERR_LOGGING = 1
$window = Start-Process "$app\ntfly.exe" "$url home" -PassThru -RedirectStandardError $errors
Start-Sleep 6
Invoke-RestMethod "$url/home" -Method Post -Body 'Pizza is on the **table**, come down! See [the menu](https://example.com).' -Headers @{ Title = 'Dinner time'; Markdown = 'yes'; Tags = 'pizza,bell'; Priority = '4' } | Out-Null
Invoke-RestMethod "$url/school" -Method Post -Body 'The bus leaves in ten minutes' -Headers @{ Title = 'School bus'; Tags = 'bus'; Priority = '5' } | Out-Null
Invoke-RestMethod "$url/home" -Method Put -InFile data\windows\ntfly.png -Headers @{ Filename = 'my cat.png' } | Out-Null
Start-Sleep 3
Shoot 'window'
Get-Content $errors -ErrorAction SilentlyContinue | Select-Object -First 30
Is 'drawn by the graphics system' ([bool](Select-String -Quiet 'backend D3D' $errors))
$env:QSG_INFO = $null; $env:QT_FORCE_STDERR_LOGGING = $null
Is 'the window stays open' (-not $window.HasExited)
$messages = Invoke-RestMethod "$url/home/json?poll=1" | Out-String
Is 'sent from the terminal' ($messages -match 'Ready')
foreach ($name in 'ntfly', 'ntflyd') {
    $p = Get-Process $name
    '{0,-8} committed {1:N1} MB, whole set {2:N1} MB' -f $name, ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB)
}
Start-Process "$app\ntfly.exe" "--send $((Resolve-Path data\windows\ntfly.png).Path)"
Start-Sleep 2
Is 'one window' (@(Get-Process ntfly).Count -eq 1)
Shoot 'send'
$window.CloseMainWindow() | Out-Null
Start-Sleep 3
Is 'the window closes' $window.HasExited
Is 'the service stays' (@(Get-Process ntflyd).Count -eq 1)
Invoke-RestMethod "$url/school" -Method Post -Body 'You can stay in bed' -Headers @{ Title = 'No school today'; Tags = 'tada' } | Out-Null
Start-Sleep 2
Shoot 'popup'
Is 'the icon in the colour of the rule' (Test-Path "$env:LOCALAPPDATA\ntfly\highlights\e5a50a.png")
# Do not disturb is on here, which leaves popups to the list that Win+N opens.
$keys = Add-Type -Name Keys -PassThru -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, IntPtr extra);'
foreach ($key in @(0x5B, 0), @(0x4E, 0), @(0x4E, 2), @(0x5B, 2)) { $keys::keybd_event($key[0], 0, $key[1], [IntPtr]::Zero) }
Start-Sleep 3
Shoot 'list'

$code = Run "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES'
Start-Sleep 5
Is 'removed' ($code -eq 0 -and -not (Test-Path "$app\ntfly.exe") -and -not (Get-Process ntflyd -ErrorAction SilentlyContinue))
Is 'nothing starts at login' (-not (Get-ItemProperty $run).Ntfly)
Is 'no traces' (-not (Test-Path 'HKCU:\Software\Classes\AppUserModelId\io.github.zuusuuz.Ntfly'))
Stop-Process $server
