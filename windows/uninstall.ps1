# ASCII Saver: uninstall for the current Windows user.
# Puts back the settings install.ps1 changed, unless you changed them since.

$ErrorActionPreference = 'Stop'

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\ascii-saver'
$CacheDir   = Join-Path $env:LOCALAPPDATA 'ascii-saver'
$StateFile  = Join-Path $CacheDir 'install-state.json'
$ConfigDir  = Join-Path $env:APPDATA 'ascii-saver'
$Shortcut   = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\ASCII Saver Settings.lnk'
$DesktopKey = 'HKCU:\Control Panel\Desktop'

function Get-RegValue($name) {
    $v = Get-ItemProperty -Path $DesktopKey -Name $name -ErrorAction SilentlyContinue
    if ($null -eq $v) { return '' }
    return [string]$v.$name
}

# Put a registry value back: an empty saved value means it did not exist.
function Restore-RegValue($name, $prev, $ours, $label) {
    $now = Get-RegValue $name
    if ($now -ne $ours) {
        Write-Host "  - $label`: left as you set it"
        return
    }
    if ($prev -eq '') { Remove-ItemProperty -Path $DesktopKey -Name $name -ErrorAction SilentlyContinue }
    else { Set-ItemProperty -Path $DesktopKey -Name $name -Value $prev }
    Write-Host "  - $label`: put back"
}

function Get-DisplayOffAc($scheme) {
    $out = powercfg /query $scheme SUB_VIDEO VIDEOIDLE
    $hex = @($out | ForEach-Object { if ($_ -match '0x([0-9a-fA-F]+)\s*$') { [Convert]::ToUInt32($Matches[1], 16) } })
    if ($hex.Count -lt 2) { return $null }
    return [int64]$hex[$hex.Count - 2]
}

Write-Host ''
Write-Host 'ASCII Saver uninstall'
Write-Host '====================='
Write-Host ''

Get-Process -Name 'ascii-saver' -ErrorAction SilentlyContinue | Stop-Process -Force

if (Test-Path $StateFile) {
    $state = (Get-Content -Raw $StateFile).TrimStart([char]0xFEFF) | ConvertFrom-Json
    Write-Host 'Settings:'
    Restore-RegValue 'SCRNSAVE.EXE' $state.prev.scrnsave $state.ours.scrnsave 'Screensaver'
    Restore-RegValue 'ScreenSaveTimeOut' $state.prev.timeout $state.ours.timeout 'Screensaver wait time'
    # ScreenSaveActive follows the screensaver: only when ours was put back.
    if ((Get-RegValue 'SCRNSAVE.EXE') -eq $state.prev.scrnsave -and $state.prev.active -ne '') {
        Set-ItemProperty -Path $DesktopKey -Name 'ScreenSaveActive' -Value $state.prev.active
    }
    if ($null -eq $state.ours.display_off_ac) {
        Write-Host '  - Display off: not changed by install'
    } elseif ((Get-DisplayOffAc $state.scheme) -ne [int64]$state.ours.display_off_ac) {
        Write-Host '  - Display off: left as you set it'
    } else {
        powercfg /setacvalueindex $state.scheme SUB_VIDEO VIDEOIDLE $state.prev.display_off_ac
        powercfg /setactive SCHEME_CURRENT
        Write-Host '  - Display off: put back'
    }
    Remove-Item -Force $StateFile
} else {
    Write-Host "No install record found ($StateFile), so Windows settings are left as they are."
}

Remove-Item -Force -ErrorAction SilentlyContinue $Shortcut
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $InstallDir
Write-Host '  - Start menu shortcut and program removed'
Write-Host ''
Write-Host 'Kept (delete by hand if you want):'
Write-Host "  - settings: $ConfigDir"
Write-Host "  - cache and log: $CacheDir"
Write-Host "  - your pictures and videos: $env:USERPROFILE\Pictures\Screensaver"
