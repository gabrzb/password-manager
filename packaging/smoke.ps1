#Requires -Version 7.4
# Usage: packaging/smoke.ps1 <setup.exe> [<setup.exe of the previous release>]
# Installs Keepo, opens it, updates it while it is open (from the previous release, if given), checks that it refuses to uninstall while
# open, then uninstalls it. Fails if any step fails, or if the vault, the preferences or the
# "start with the computer" item change when they must not.
param([Parameter(Mandatory)][string]$Setup, [string]$Previous)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$app = "$env:LOCALAPPDATA\Programs\Keepo"
$shortcut = "$([Environment]::GetFolderPath('Programs', 'Create'))\Keepo.lnk"
$vault = "$([Environment]::GetFolderPath('MyDocuments', 'Create'))\Casa.keepo"
$config = "$env:USERPROFILE\.config\keepo"
$settings = "$config\settings.json"
$fixture = "$PSScriptRoot\..\src\core\vault\fixtures\v0.1.0.keepo"
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
# The app would look for its preferences there instead.
$env:XDG_CONFIG_HOME = $null

$runKeys = 'Run', 'Explorer\StartupApproved\Run' |
    ForEach-Object { "HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\$_" }
$loginItem = 'app.keepo.Keepo'
$otherItem = 'app.keepo.Smoke'

function Assert($condition, $message) {
    if (!$condition) { throw "FAILED: $message" }
}

function Invoke-Installer($file, $expected = 0) {
    # -Wait also waits for child processes: the uninstaller continues in a copy of itself.
    $process = Start-Process $file $silent -Wait -PassThru
    Assert ($process.ExitCode -eq $expected) "$file exited with code $($process.ExitCode), not $expected"
}

function Uninstall-Keepo {
    Invoke-Installer "$app\unins000.exe"
    for ($i = 0; $i -lt 30 -and (Test-Path $app); $i++) { Start-Sleep 1 }
    Assert (!(Test-Path $app)) "uninstalling left $app"
}

function Test-RunValue($name) {
    foreach ($key in $runKeys) { $null -ne [Microsoft.Win32.Registry]::GetValue($key, $name, $null) }
}

function Assert-UserFiles($step) {
    Assert ((Get-FileHash $vault).Hash -eq (Get-FileHash $fixture).Hash) "the vault changed after $step"
    Assert ((Get-FileHash $settings).Hash -eq $settingsHash) "the preferences changed after $step"
}

foreach ($path in $app, $shortcut, $vault, $config) {
    Assert (!(Test-Path $path)) "$path already exists, and this test would overwrite it"
}
Assert ((Test-RunValue $loginItem) -notcontains $true) "$loginItem already starts with the computer"

$keepo = $null
try {
    Copy-Item $fixture $vault
    New-Item -ItemType Directory $config | Out-Null
    @{ vaults = @(@{ path = $vault }) } | ConvertTo-Json -Depth 3 | Set-Content $settings
    $settingsHash = (Get-FileHash $settings).Hash

    Invoke-Installer $Setup
    Assert (Test-Path $shortcut) 'no Start menu shortcut'
    Assert ((Test-RunValue $loginItem) -notcontains $true) 'installing made Keepo start with the computer'

    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $dumpbin = & $vswhere -latest -products * -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' |
        Select-Object -Last 1
    Assert $dumpbin 'dumpbin not found'
    $pe = & $dumpbin /nologo /headers /dependents "$app\keepo.exe"
    Assert ($pe -match '\b2 subsystem') 'keepo.exe would open a terminal'
    Assert ($pe -match 'KERNEL32\.dll') 'dumpbin listed no imports'
    Assert (!($pe -match 'VCRUNTIME|MSVCP')) 'keepo.exe needs the Visual C++ runtime'
    $shell = Add-Type -PassThru -Name Shell -Namespace Smoke -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode)]
public static extern uint ExtractIconExW(string file, int index, IntPtr large, IntPtr small, uint count);
'@
    Assert ($shell::ExtractIconExW("$app\keepo.exe", -1, 0, 0, 0) -eq 1) 'keepo.exe has no icon'

    $newHash = (Get-FileHash "$app\keepo.exe").Hash
    if ($Previous) {
        Uninstall-Keepo
        Invoke-Installer $Previous
    }

    # What the app and Windows write for "start with the computer", plus another program's.
    foreach ($name in $loginItem, $otherItem) {
        [Microsoft.Win32.Registry]::SetValue($runKeys[0], $name, "`"$app\keepo.exe`"")
        [Microsoft.Win32.Registry]::SetValue($runKeys[1], $name, [byte[]](2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))
    }

    $keepo = Start-Process "$app\keepo.exe" -PassThru
    Start-Sleep 15
    Assert (!$keepo.HasExited) 'keepo.exe exited within 15 seconds'

    Invoke-Installer $Setup
    Assert ($keepo.WaitForExit(10000)) 'the update left the old Keepo running'
    Assert ((Get-FileHash "$app\keepo.exe").Hash -eq $newHash) 'the update did not install the new Keepo'
    Assert ((Test-RunValue $loginItem) -notcontains $false) 'the update removed the login item'
    Assert-UserFiles 'the update'

    $keepo = Start-Process "$app\keepo.exe" -PassThru
    Start-Sleep 15
    Assert (!$keepo.HasExited) 'keepo.exe exited within 15 seconds of the update'
    Invoke-Installer "$app\unins000.exe" 1
    Assert (!$keepo.HasExited) 'Keepo was not open during the refused uninstall'
    Assert ((Test-Path "$app\keepo.exe") -and (Test-Path $shortcut)) 'the refused uninstall removed files'
    Assert ((Test-RunValue $loginItem) -notcontains $false) 'the refused uninstall removed the login item'
    $keepo.Kill()
    $keepo.WaitForExit()

    # Must not be taken for an open Keepo.
    Set-ItemProperty "$app\keepo.exe" IsReadOnly $true
    Uninstall-Keepo
    Assert (!(Test-Path $shortcut)) 'uninstalling left the shortcut'
    Assert ((Test-RunValue $loginItem) -notcontains $true) 'uninstalling left the login item'
    Assert ((Test-RunValue $otherItem) -notcontains $false) "uninstalling removed another program's login item"
    Assert-UserFiles 'uninstalling'
    Write-Output 'OK: installed, opened, updated and uninstalled; vault and preferences untouched'
}
finally {
    if ($keepo -and !$keepo.HasExited) {
        $keepo.Kill()
        $keepo.WaitForExit()
    }
    # Only after a failure: nothing here may hide it.
    if (Test-Path "$app\unins000.exe") {
        Start-Process "$app\unins000.exe" $silent -Wait -ErrorAction Continue
    }
    Remove-Item $vault, $config -Recurse -Force -ErrorAction Ignore
    foreach ($key in $runKeys) {
        Remove-ItemProperty "Registry::$key" $loginItem, $otherItem -ErrorAction Ignore
    }
}
