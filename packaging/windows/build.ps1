param(
    [Parameter(Mandatory = $true)]
    [string] $Version,

    [Parameter(Mandatory = $true)]
    [string] $BinaryPath,

    [Parameter(Mandatory = $true)]
    [string] $OutputDir,

    [ValidateSet('x64', 'arm64')]
    [string] $Architecture = 'x64',

    [string] $IsccPath = ''
)

$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$') {
    throw "Invalid release version: $Version"
}

$binary = (Resolve-Path -LiteralPath $BinaryPath).Path

# Reject accidental ELF binaries or a Windows binary intended for another CPU.
$stream = [System.IO.File]::OpenRead($binary)
try {
    $reader = [System.IO.BinaryReader]::new($stream)
    if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5A4D) {
        throw 'BinaryPath does not point to a Windows PE executable'
    }
    $stream.Position = 0x3c
    $peOffset = $reader.ReadUInt32()
    if ([long]$peOffset + 6 -gt $stream.Length) {
        throw 'Invalid PE header offset'
    }
    $stream.Position = $peOffset
    if ($reader.ReadUInt32() -ne 0x00004550) {
        throw 'Invalid PE signature'
    }
    $machine = $reader.ReadUInt16()
    $expectedMachine = if ($Architecture -eq 'arm64') { 0xAA64 } else { 0x8664 }
    if ($machine -ne $expectedMachine) {
        throw ('PE machine 0x{0:X4} does not match target architecture {1}' -f $machine, $Architecture)
    }
} finally {
    $stream.Dispose()
}

$out = (New-Item -ItemType Directory -Force -Path $OutputDir).FullName
$script = Join-Path $PSScriptRoot 'iu7fmt.iss'
if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot '..\setup-checker.py'))) {
    throw 'Missing packaging/setup-checker.py'
}

if (-not $IsccPath) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) {
        $IsccPath = $cmd.Source
    } else {
        $candidates = @(
            [Environment]::GetEnvironmentVariable('ProgramFiles(x86)'),
            $env:ProgramFiles,
            (Join-Path $env:LOCALAPPDATA 'Programs')
        ) | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'Inno Setup 6\ISCC.exe' }
        $IsccPath = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    }
}
if (-not $IsccPath -or -not (Test-Path -LiteralPath $IsccPath)) {
    throw 'Inno Setup 6 compiler not found. Install Inno Setup 6 or pass -IsccPath.'
}

& $IsccPath "/DAppVersion=$Version" "/DBinaryPath=$binary" "/DOutputDirectory=$out" "/DTargetArch=$Architecture" $script
if ($LASTEXITCODE -ne 0) {
    throw "Inno Setup compiler failed with exit code $LASTEXITCODE"
}

$result = Join-Path $out "iu7fmt-$Version-windows-$Architecture-setup.exe"
if (-not (Test-Path -LiteralPath $result -PathType Leaf)) {
    throw "The expected installer was not produced: $result"
}
Get-Item -LiteralPath $result
