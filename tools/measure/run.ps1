# Measures one or more copies of Sheer on this computer, one after the other, with the same made up data.
#   .\run.ps1 old.exe new.exe
# Nothing is installed, closed or replaced: each copy starts beside the taskbar, takes no keys, has a folder of its own in %TEMP%,
# and ends by itself. The pictures of its panels flash by for some minutes. The results are text files next to this one.
param([Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Programs, [int]$Runs = 20, [int]$Rest = 60)
$env:SHEER_TEST = "1"
foreach ($p in $Programs) {
    $exe = (Resolve-Path $p).Path
    $name = [IO.Path]::GetFileNameWithoutExtension($exe)
    $env:SHEER_HOME = Join-Path $env:TEMP "sheer-measure"
    Remove-Item -Recurse -Force $env:SHEER_HOME -ErrorAction SilentlyContinue
    Copy-Item -Recurse (Join-Path $PSScriptRoot "home") $env:SHEER_HOME
    $out = Join-Path $PSScriptRoot "$name.start.txt"
    Remove-Item $out -ErrorAction SilentlyContinue
    1..$Runs | ForEach-Object { Start-Process -Wait $exe -ArgumentList "--measure", "start", "`"$out`"" }
    Start-Process -Wait $exe -ArgumentList "--measure", "views", "`"$(Join-Path $PSScriptRoot "$name.views.txt")`"", $Runs
    $quiet = Join-Path $PSScriptRoot "$name.rest.txt"
    Remove-Item $quiet -ErrorAction SilentlyContinue
    Start-Process -Wait $exe -ArgumentList "--measure", "rest", "`"$quiet`"", $Rest
    Remove-Item -Recurse -Force $env:SHEER_HOME -ErrorAction SilentlyContinue
}
