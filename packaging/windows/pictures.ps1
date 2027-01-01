# Sends messages with pictures, and looks on the screen whether Windows shows them in the popups.
# For test machines only: it turns "Do not disturb" off or on.
# Usage: pictures.ps1 <ntflyd.exe> <ntfy.exe>
param([string]$Service, [string]$Ntfy)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$shots = 'target\windows\shots'
New-Item -ItemType Directory -Force $shots | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$tools = Add-Type -Name Tools -PassThru -MemberDefinition @'
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, IntPtr extra);

/// Fills four bytes for each pixel with a colour and some noise, so that files get large.
public static void Paint(byte[] pixels, int rgb) {
    var random = new Random(1);
    for (int i = 0; i < pixels.Length; i += 4) {
        for (int c = 0; c < 3; c++) pixels[i + c] = (byte)((rgb >> 8 * c & 255) * 230 / 255 + random.Next(16));
        pixels[i + 3] = 255;
    }
}

/// Width, height and number of the pixels that have about this colour.
public static int[] Find(byte[] pixels, int width, int rgb) {
    int left = width, right = -1, top = int.MaxValue, bottom = -1, count = 0;
    for (int i = 0; i < pixels.Length; i += 4) {
        bool fits = true;
        for (int c = 0; c < 3; c++) fits &= Math.Abs(pixels[i + c] - ((rgb >> 8 * c & 255) * 230 / 255 + 8)) < 24;
        if (!fits) continue;
        int x = i / 4 % width, y = i / 4 / width;
        left = Math.Min(left, x); right = Math.Max(right, x); top = Math.Min(top, y); bottom = Math.Max(bottom, y);
        count++;
    }
    return count == 0 ? new[] { 0, 0, 0 } : new[] { right - left + 1, bottom - top + 1, count };
}
'@

# The pixels of a picture as bytes, or the other way around.
function Move-Pixels($picture, [byte[]]$bytes, $way) {
    $all = [Drawing.Rectangle]::new(0, 0, $picture.Width, $picture.Height)
    $data = $picture.LockBits($all, 'ReadWrite', 'Format32bppArgb')
    if ($way -eq 'in') { [Runtime.InteropServices.Marshal]::Copy($bytes, 0, $data.Scan0, $bytes.Length) }
    else { [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length) }
    $picture.UnlockBits($data)
}
function Draw($name, $width, $height, $rgb, $format) {
    $picture = [Drawing.Bitmap]::new($width, $height)
    $bytes = [byte[]]::new($width * $height * 4)
    $tools::Paint($bytes, $rgb)
    Move-Pixels $picture $bytes 'in'
    $picture.Save("$dir\$name", $format)
}
function Look($name, $rgb) {
    $area = [Windows.Forms.SystemInformation]::VirtualScreen
    $screen = [Drawing.Bitmap]::new($area.Width, $area.Height)
    [Drawing.Graphics]::FromImage($screen).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $screen.Save((Join-Path (Resolve-Path $shots) "picture-$name.png"))
    $bytes = [byte[]]::new($area.Width * $area.Height * 4)
    Move-Pixels $screen $bytes 'out'
    $tools::Find($bytes, $area.Width, $rgb)
}
function Press($keys) {
    foreach ($key in $keys) { $tools::keybd_event($key, 0, 0, [IntPtr]::Zero) }
    [Array]::Reverse($keys)
    foreach ($key in $keys) { $tools::keybd_event($key, 0, 2, [IntPtr]::Zero) }
    Start-Sleep 2
}

$dir = Join-Path ([IO.Path]::GetTempPath()) "ntfly-pictures-$PID"
New-Item -ItemType Directory "$dir\ntfly", "$dir\files" | Out-Null
$url = 'http://127.0.0.1:2589'
$server = Start-Process $Ntfy "serve --listen-http 127.0.0.1:2589 --base-url $url --cache-file $dir\cache.db --attachment-cache-dir $dir\files" -PassThru -WindowStyle Hidden
[IO.File]::WriteAllText("$dir\ntfly\config.toml", "[[server]]`nurl = `"$url`"`n[[server.topic]]`nname = `"pictures`"`n")
$env:APPDATA = $dir
$env:LOCALAPPDATA = $dir

Draw 'a wide & large one.png' 2400 1600 0xff00ff Png
Draw 'tall.jpg' 900 1600 0x00ffff Jpeg
Draw 'small.png' 64 48 0xff8000 Png
Draw 'still.gif' 400 300 0x80ff00 Gif
[IO.File]::WriteAllBytes("$dir\one.webp", [Convert]::FromBase64String('UklGRiwBAABXRUJQVlA4ICABAAAwHQCdASqQASwBPjEYjESiIaEQFAAgAwS0t3C7sI9uA/AAAAtVqEF2lQLJdrxcnIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJyHvtk5D32ych77ZOQ99snIe+2TkPfbJiAAD+/+BZz//+tg/rYP62D/62D///SbPE2eJs+bwaMapgAAAAAAAAAAAAAAAAAAA='))
# Red and green take turns, a second each.
[IO.File]::WriteAllBytes("$dir\moving.gif", [Convert]::FromBase64String('R0lGODlhLAHIAIEAAO4IQQAAAAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQAZAAAACwAAAAALAHIAAAI/wABCBxIsKDBgwgTKlzIsKHDhxAjSpxIsaLFixgzatzIsaPHjyBDihxJsqTJkyhTqlzJsqXLlzBjypxJs6bNmzhz6tzJs6fPn0CDCh1KtKjRo0iTKl3KtKnTp1CjSp1KtarVq1izat3KtavXr2DDih1LtqzZs2jTql3Ltq3bt3Djyp1Lt67du3jz6t3Lt6/fv4ADCx5MuLDhw4gTK17MuLHjx5AjS55MubLly5gza97MubPnz6BDix5NurTp06hTq17NurXr17Bjy55Nu7bt27hz697Nu7fv38CDCx9OvLjx48iTK1/OvLnz59CjS59Ovbr169iza9/Ovbv37+DDi5QfT768+fPo06tfz769+/fw48ufT7++/fv48+vfz7+///8ABijggAQWaOCBCCao4IIMNujggxBGKOGEFFZo4YUYZqjhhhx26OGHIIYo4ogklmjiiSimqOKKLLbo4oswxijjjDTWaOONOOao44489ujjj0AGKeSQRBZp5JFIJqnkkkw26eSTUEYp5ZRUVmnllVhmuWNAACH5BAFkAAEALAAAAAAsAcgAgQjuQQAAAAAAAAAAAAj/AAEIHEiwoMGDCBMqXMiwocOHECNKnEixosWLGDNq3Mixo8ePIEOKHEmypMmTKFOqXMmypcuXMGPKnEmzps2bOHPq3Mmzp8+fQIMKHUq0qNGjSJMqXcq0qdOnUKNKnUq1qtWrWLNq3cq1q9evYMOKHUu2rNmzaNOqXcu2rdu3cOPKnUu3rt27ePPq3cu3r9+/gAMLHky4sOHDiBMrXsy4sePHkCNLnky5suXLmDNr3sy5s+fPoEOLHk26tOnTqFOrXs26tevXsGPLnk27tu3buHPr3s27t+/fwIMLH068uPHjyJMrX868ufPn0KNLn069uvXr2LNr3869u/fv4MOLlB9Pvrz58+jTq1/Pvr379/Djy59Pv779+/jz69/Pv7///wAGKOCABBZo4IEIJqjgggw26OCDEEYo4YQUVmjhhRhmqOGGHHbo4YcghijiiCSWaOKJKKao4oostujiizDGKOOMNNZo44045qjjjjz26OOPQAYp5JBEFmnkkUgmqeSSTDbp5JNQRinllFRWaeWVWGa5Y0AAOw=='))
$pictures = [ordered]@{ 'a wide & large one.png' = 0xff00ff; 'tall.jpg' = 0x00ffff; 'small.png' = 0xff8000; 'still.gif' = 0x80ff00; 'one.webp' = 0x8000ff }

$daemon = Start-Process (Resolve-Path $Service) -PassThru -RedirectStandardError "$dir\errors.txt"
try {
    Start-Sleep 5
    # Win+N opens the list of notifications, where the switch for "Do not disturb" has the focus.
    $seen = @()
    foreach ($switch in 0x20, 0x0D, 0) {
        foreach ($name in $pictures.Keys) {
            Invoke-RestMethod "$url/pictures?message=$([uri]::EscapeDataString("Here is $name"))" -Method Put -InFile "$dir\$name" -Headers @{ Filename = $name } | Out-Null
            # Windows shows one popup after the other, so it can take a while for this one to come.
            $waited = 0
            do {
                Start-Sleep 3
                $waited += 3
                $width, $height, $count = Look $name $pictures[$name]
            } while ($count -lt 1000 -and $waited -lt 9) # Icons may have the same colour.
            if ($count -ge 1000) { $seen += $name }
            '{0,-24} {1,5:N0} KB   shown {2} x {3}, {4} pixels after {5} seconds' -f $name, ((Get-Item "$dir\$name").Length / 1KB), $width, $height, $count, $waited
            Start-Sleep (9 - $waited)
        }
        if ($seen -or $switch -eq 0) { break }
        'nothing was seen, now with "Do not disturb" the other way'
        Press @(0x5B, 0x4E)
        foreach ($name in $pictures.Keys) {
            $width, $height, $count = Look "list-$name" $pictures[$name]
            '{0,-24} in the list {1} x {2}, {3} pixels' -f $name, $width, $height, $count
        }
        Press @($switch)
        Press @(0x1B)
    }
    Invoke-RestMethod "$url/pictures?message=Moving" -Method Put -InFile "$dir\moving.gif" -Headers @{ Filename = 'moving.gif' } | Out-Null
    Start-Sleep 2
    $colours = foreach ($i in 1..5) {
        foreach ($rgb in 0xff0040, 0x00ff40) { if ((Look 'moving' $rgb)[2] -gt 1000) { '{0:x6}' -f $rgb } }
        Start-Sleep -Milliseconds 400
    }
    "moving.gif showed: $colours"
    # An urgent one stays until it is closed. Others are gone after five seconds or so.
    foreach ($priority in 4, 5) {
        Start-Sleep 10
        Draw "stays$priority.png" 400 300 0x4000c0 Png
        Invoke-RestMethod "$url/pictures" -Method Put -InFile "$dir\stays$priority.png" -Headers @{ Filename = "stays$priority.png"; Priority = "$priority" } | Out-Null
        # Windows shows one popup after the other, so it can take a while for this one to come.
        $waited = 0
        do {
            Start-Sleep 3
            $waited += 3
            $first = (Look "priority-$priority" 0x4000c0)[2]
        } while ($first -lt 1000 -and $waited -lt 15)
        Start-Sleep 30
        $later = (Look "priority-$priority-later" 0x4000c0)[2]
        "priority ${priority}: $first pixels after $waited seconds, $later half a minute later"
        if ($first -lt 1000 -or ($later -gt 1000) -ne ($priority -eq 5)) { $wrong = $true }
    }
    if ($wrong) { throw 'the wrong popups stayed on screen' }
    Get-Content "$dir\errors.txt" | Select-Object -First 5
    # WebP needs a part of Windows that is not on every computer.
    $missing = $pictures.Keys | Where-Object { $_ -notin $seen -and $_ -ne 'one.webp' }
    if ($missing) { throw "not seen in a popup: $missing" }
}
finally {
    Stop-Process $daemon, $server -ErrorAction SilentlyContinue
}
