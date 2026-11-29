<#
.SYNOPSIS
Hace que esta copia del proyecto compile en el disco local.

.DESCRIPTION
Para cuando el proyecto está en una unidad de red: compilar ahí es lento y se bloquean
ficheros. Escribe .cargo\config.toml (no se publica) apuntando a
%LOCALAPPDATA%\console-build. En Linux manda CARGO_TARGET_DIR, que tiene preferencia.
#>
$project = Split-Path -Parent $PSScriptRoot
$target = (Join-Path $env:LOCALAPPDATA 'console-build') -replace '\\', '/'
$folder = Join-Path $project '.cargo'
New-Item -ItemType Directory -Force $folder | Out-Null
$config = "[build]`ntarget-dir = '$target'`n"
[System.IO.File]::WriteAllText((Join-Path $folder 'config.toml'), $config, (New-Object System.Text.UTF8Encoding $false))
Write-Host "Se compilará en $target"
