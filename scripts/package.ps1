param([ValidateNotNullOrEmpty()][string] $OutputDirectory = 'artifacts/windows')
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$release = Join-Path $repo 'target\release'
$destination = Join-Path $repo $OutputDirectory
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$binary = Get-Item -LiteralPath (Join-Path $release 'PocketMic.exe')
$installers = @(Get-ChildItem -LiteralPath (Join-Path $release 'bundle\nsis') -Filter '*-setup.exe' -File -ErrorAction SilentlyContinue)
if ($installers.Count -eq 0) { throw 'The Windows NSIS installer was not built.' }
$msi = @(Get-ChildItem -LiteralPath (Join-Path $release 'bundle\msi') -Filter '*.msi' -File -ErrorAction SilentlyContinue)
if ($msi.Count -eq 0) { throw 'The Windows MSI installer was not built.' }
$installers += $msi
$files = @($binary) + $installers
foreach ($file in $files) {
    Copy-Item -LiteralPath $file.FullName -Destination (Join-Path $destination $file.Name) -Force
}
$noticeName='PHOMIC-LICENSE.txt'
Copy-Item -LiteralPath (Join-Path $repo 'third_party/phomic/LICENSE') -Destination (Join-Path $destination $noticeName) -Force
$checksums = foreach ($name in (@($files.Name) + $noticeName) | Sort-Object) {
    $hash = (Get-FileHash -LiteralPath (Join-Path $destination $name) -Algorithm SHA256).Hash
    "$($hash.ToLowerInvariant())  $name"
}
[IO.File]::WriteAllLines((Join-Path $destination 'SHA256SUMS.txt'), [string[]]$checksums, [Text.UTF8Encoding]::new($false))
Get-ChildItem -LiteralPath $destination | Select-Object Name, Length
