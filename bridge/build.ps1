# Builds the bridge plugin, runs its checks and puts the DLL where Kastrel embeds it from.
# Run this after changing anything in bridge/, then commit crates/core/assets/KastrelArchipelagoBridge.dll.
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

dotnet build "$here\KastrelArchipelagoBridge.csproj" -c Release -nologo -v q
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

dotnet run --project "$here\tests\BridgeTests.csproj" -c Release -v q
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$target = Join-Path $here '..\crates\core\assets'
New-Item -ItemType Directory -Force $target | Out-Null
Copy-Item "$here\bin\Release\net35\KastrelArchipelagoBridge.dll" $target -Force
Write-Host "Copied KastrelArchipelagoBridge.dll to crates/core/assets"
