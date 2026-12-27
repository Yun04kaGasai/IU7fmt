<# Run only against the disposable Windows GitHub Actions runner. #>
param(
    [Parameter(Mandatory = $true)]
    [string] $InstallerPath
)

$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'This installer test is only intended for a disposable Windows GitHub Actions runner.'
}

$installer = (Resolve-Path -LiteralPath $InstallerPath).Path
$dir = Join-Path $env:RUNNER_TEMP "IU7fmt installer smoke $([guid]::NewGuid().ToString('N'))"
$envKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
$marker = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Software\IU7fmt')
if ($marker) {
    $marker.Close()
    throw 'Unexpected existing IU7fmt registry state; refusing to modify it.'
}

$noExpand = [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames
$initialExists = $envKey.GetValueNames() -icontains 'Path'
$initial = $envKey.GetValue('Path', $null, $noExpand)
$initialKind = if ($initialExists) { $envKey.GetValueKind('Path') } else { $null }
$regExpand = [Microsoft.Win32.RegistryValueKind]::ExpandString
$baseline = '%USERPROFILE%\bin;;C:\Existing CLI;'
$logBase = Join-Path $env:RUNNER_TEMP 'iu7fmt-installer'
function CurrentPath {
    $envKey.GetValue('Path', '', $noExpand)
}
function Run-Setup {
    $installArgs = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', '/TASKS=addtopath',
        "/DIR=""$dir""", "/LOG=""$logBase-install.log""")
    $p = Start-Process -FilePath $installer -ArgumentList $installArgs -PassThru -Wait
    if ($p.ExitCode -ne 0) { throw "Setup failed: $($p.ExitCode)" }
    $exe = Join-Path $dir 'iu7fmt.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing installed binary: $exe" }
    & $exe --version
    if ($LASTEXITCODE -ne 0) { throw 'Installed binary --version failed' }
    & $exe --help
    if ($LASTEXITCODE -ne 0) { throw 'Installed binary --help failed' }
}
function Run-Uninstall {
    $uninst = Get-ChildItem -LiteralPath $dir -Filter 'unins*.exe' | Select-Object -First 1
    if (-not $uninst) { throw 'Missing standard uninstall executable' }
    $p = Start-Process -FilePath $uninst.FullName -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/LOG=""$logBase-uninstall.log""") -PassThru -Wait
    if ($p.ExitCode -ne 0) { throw "Uninstall failed: $($p.ExitCode)" }
    # The uninstaller launches its cleanup copy; wait for removal of the product executable.
    $deadline = (Get-Date).AddSeconds(30)
    while ((Test-Path -LiteralPath (Join-Path $dir 'iu7fmt.exe')) -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 250
    }
    if (Test-Path -LiteralPath (Join-Path $dir 'iu7fmt.exe')) { throw 'Product executable still present after uninstall' }
}

try {
    # Deliberately retain unusual PATH formatting to prove it is not normalized or clobbered.
    $envKey.SetValue('Path', $baseline, $regExpand)
    Run-Setup
    if ((CurrentPath) -cne "$baseline;$dir") { throw 'Installer did not preserve/append the PATH exactly' }
    if ($envKey.GetValueKind('Path') -ne $regExpand) { throw 'Installer changed PATH registry type' }
    Run-Setup
    if ((CurrentPath) -cne "$baseline;$dir") { throw 'Reinstallation duplicated PATH' }

    # Simulate the user appending another entry after installation.
    $envKey.SetValue('Path', "$baseline;$dir;C:\Added Later", $regExpand)
    Run-Uninstall
    if ((CurrentPath) -cne "$baseline;C:\Added Later") { throw 'Uninstall did not preserve subsequent user PATH entries' }

    # If the directory is already on PATH, setup must not claim or remove it.
    $envKey.SetValue('Path', "$baseline;$dir", $regExpand)
    Run-Setup
    if ((CurrentPath) -cne "$baseline;$dir") { throw 'Setup duplicated a pre-existing user PATH entry' }
    Run-Uninstall
    if ((CurrentPath) -cne "$baseline;$dir") { throw 'Uninstall removed a pre-existing user PATH entry' }
    Write-Host 'Installer install, upgrade, uninstall and PATH preservation passed.'
} finally {
    # In case any assertion fails, restore the original user PATH precisely.
    try {
        if (Test-Path -LiteralPath (Join-Path $dir 'iu7fmt.exe')) { Run-Uninstall }
    } finally {
        if ($initialExists) {
            $envKey.SetValue('Path', $initial, $initialKind)
        } else {
            $envKey.DeleteValue('Path', $false)
        }
        $envKey.Close()
    }
}
