<#
.SYNOPSIS
Builds the Screen Launcher Windows installer with Inno Setup 6.

.DESCRIPTION
Compiles installer/screen-launcher.iss around a release screen-launcher.exe and
writes <OutDir>\screen-launcher-setup-windows-x64.exe, then prints its path.

ISCC.exe is looked up in this order: iscc on the PATH,
%LOCALAPPDATA%\Programs\Inno Setup 6, %ProgramFiles(x86)%\Inno Setup 6 and
%ProgramFiles%\Inno Setup 6. When it is missing and $env:CI is set, Inno Setup
is installed with Chocolatey and looked up again; otherwise the script exits
with code 1 and says how to install it.

The exit code is ISCC's own, or 1 when the inputs or Inno Setup are missing.
Runs on Windows PowerShell 5.1.

.PARAMETER Version
Version written into the installer, e.g. 0.1.0.

.PARAMETER Exe
Path of the release screen-launcher.exe to package.

.PARAMETER OutDir
Folder that receives the installer; created when missing. Must not end in a backslash.

.EXAMPLE
powershell -ExecutionPolicy Bypass -File .github/scripts/installer.ps1 -Version 0.1.0 -Exe target/release/screen-launcher.exe -OutDir target/dist
#>
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$OutDir
)

[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'

function Get-FullPath([string]$Path) {
    $full = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    if ($full.Length -gt 3) {
        $full = $full.TrimEnd('\')
    }
    $full
}

function Find-Iscc {
    $command = Get-Command iscc -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($command) {
        return $command.Source
    }
    $folders = @()
    if ($env:LOCALAPPDATA) {
        $folders += Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6'
    }
    if (${env:ProgramFiles(x86)}) {
        $folders += Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6'
    }
    if ($env:ProgramFiles) {
        $folders += Join-Path $env:ProgramFiles 'Inno Setup 6'
    }
    foreach ($folder in $folders) {
        $candidate = Join-Path $folder 'ISCC.exe'
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }
    return $null
}

$exePath = Get-FullPath $Exe
if (-not (Test-Path -LiteralPath $exePath -PathType Leaf)) {
    [Console]::Error.WriteLine("Executável não encontrado: $exePath")
    exit 1
}

$iss = Get-FullPath (Join-Path $PSScriptRoot '..\..\installer\screen-launcher.iss')

$iscc = Find-Iscc
if (-not $iscc -and $env:CI) {
    choco install innosetup --no-progress -y
    if ($LASTEXITCODE -ne 0) {
        [Console]::Error.WriteLine("A instalação do Inno Setup com o Chocolatey falhou (choco install, código $LASTEXITCODE).")
        exit 1
    }
    $iscc = Find-Iscc
}
if (-not $iscc) {
    [Console]::Error.WriteLine('Não achei o Inno Setup 6. Instale com: winget install -e --id JRSoftware.InnoSetup')
    exit 1
}

$outPath = Get-FullPath $OutDir
New-Item -ItemType Directory -Force -Path $outPath | Out-Null

& $iscc "/DAppVersion=$Version" "/DExe=$exePath" "/DOutDir=$outPath" $iss
$code = $LASTEXITCODE
if ($code -ne 0) {
    exit $code
}

Write-Output (Join-Path $outPath 'screen-launcher-setup-windows-x64.exe')
exit 0
