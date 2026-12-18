# Exercise the same file operations without launching Windows Forms or touching startup.
$ErrorActionPreference='Stop'
$source = Get-Content -Raw (Join-Path $PSScriptRoot '../src/desktop/remove.ps1')
$null = [scriptblock]::Create($source)
. ([scriptblock]::Create($source.Split([string[]]@('# No script, log'),[StringSplitOptions]::None)[0]))
function Report([string]$text) { Write-Output $text }
$root = [IO.Directory]::CreateDirectory([IO.Path]::Combine([IO.Path]::GetTempPath(),[guid]::NewGuid().ToString())).FullName
try {
    $empty = [IO.Directory]::CreateDirectory([IO.Path]::Combine($root,'empty')).FullName
    $names = @('Subtle.exe','settings.json','data [1] & café.log','notes.txt')
    $files = foreach ($name in $names) {
        $path = [IO.Path]::Combine($root,$name)
        [IO.File]::WriteAllText($path,'test')
        if ($name -ne 'notes.txt') {
            @{path=$path;hash=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()}
        }
    }
    [IO.File]::WriteAllText($files[1].path,'edited')
    $plan = @{files=$files;dirs=@($empty,$root)} | ConvertTo-Json -Depth 5 | ConvertFrom-Json
    Invoke-Cleanup $plan
    if ([IO.File]::Exists($files[0].path) -or [IO.File]::Exists($files[2].path) -or [IO.Directory]::Exists($empty)) {throw 'Expected removal'}
    if (![IO.File]::Exists($files[1].path) -or ![IO.File]::Exists((Join-Path $root 'notes.txt'))) {throw 'Expected preservation'}
} finally {
    [IO.Directory]::Delete($root,$true)
}
