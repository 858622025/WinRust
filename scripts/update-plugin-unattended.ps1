# Custom developer wrapper (new file; upstream update-plugin.ps1 stays untouched): same build + payload refresh as upstream,
# plus the optional -Unattended switch that hands the update to the locally registered WinRust-UpdateWatch task.
#   scripts\update-plugin-unattended.ps1 rust-explorer [-Unattended]
param([Parameter(Mandatory)][ValidateSet('rust-search', 'rtaskmgr-win32', 'topbar', 'rust-explorer', 'wiztree', 'photoview', 'rust-settings', 'rust-shortcuts', 'wintools', 'debloat')][string]$name,
      [switch]$Unattended) # no UAC: hand the update to the WinRust-UpdateWatch task (registered once via register.ps1)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
& "$PSScriptRoot\build-plugins.ps1" # rebuilds what changed (and what ships with the plugin), refreshes payload\
$exe = "$root\target\release\plugin-launcher.exe"
if (-not (Test-Path $exe)) { throw "build the launcher once first: cargo build --release in $root" }
# Started through explorer.exe, never as our child: from a packaged app (the Claude desktop app is MSIX) every child process,
# the elevated launcher included, writes HKCU into the package's private copy of the registry, which the real session
# never sees (Run keys, ReplaceExplorer, folder verbs were silently lost that way). Explorer asks for admin (UAC) itself.
$log = "$env:ProgramData\plugin-launcher\install.log"
$before = if (Test-Path $log) { @(Get-Content $log -Encoding UTF8).Count } else { 0 }
if ($Unattended) {
    # the watcher applies the update elevated (see C:\ProgramData\WinRust-dev\update-watch.ps1); no UAC, no prompt
    $flag = 'C:\ProgramData\WinRust-dev\pending.txt'
    if (-not (Test-Path 'C:\ProgramData\WinRust-dev')) { throw "unattended watcher not installed: C:\ProgramData\WinRust-dev missing (register it once with register.ps1)" }
    Set-Content $flag $name
    $deadline = (Get-Date).AddMinutes(5)
    do {
        Start-Sleep 2
        $new = if (Test-Path $log) { @(Get-Content $log -Encoding UTF8 | Select-Object -Skip $before) } else { @() }
    } until (($new -match "^\[\d+\] ${name}: ") -or (Get-Date) -gt $deadline)
    if (-not ($new -match "^\[\d+\] ${name}: ")) { Write-Warning "no result after 5 minutes (watcher running? Get-ScheduledTask WinRust-UpdateWatch)" }
    $new | Select-Object -Last 3
    return
}
$lnk = "$root\target\update-$name.lnk"
$s = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk); $s.TargetPath = $exe; $s.Arguments = "update $name"; $s.Save()
Start-Process explorer.exe -ArgumentList "`"$lnk`""
# explorer returns at once: wait for the launcher's verdict in the log (the user may take a while to answer UAC)
$deadline = (Get-Date).AddMinutes(5)
do {
    Start-Sleep 2
    $new = if (Test-Path $log) { @(Get-Content $log -Encoding UTF8 | Select-Object -Skip $before) } else { @() }
} until (($new -match "^\[\d+\] ${name}: ") -or (Get-Date) -gt $deadline)
Remove-Item $lnk -ErrorAction SilentlyContinue
if (-not ($new -match "^\[\d+\] ${name}: ")) { Write-Warning "no result in $log after 5 minutes (UAC declined?)" }
$new | Select-Object -Last 4
