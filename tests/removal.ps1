# Exercise the same file operations without launching Windows Forms or touching startup.
$ErrorActionPreference='Stop'
$source = Get-Content -Raw (Join-Path $PSScriptRoot '../src/desktop/remove.ps1')
$null = [scriptblock]::Create($source)
. ([scriptblock]::Create($source.Split([string[]]@('# No script, log'),[StringSplitOptions]::None)[0]))
function Update-ProgressView($path) { }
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
    $stopped = $false
    if ((Get-Summary).title -ne 'Removal complete') { throw 'Wrong clean summary' }
    Add-Result Kept 'Shared file' 'shared.dll' 'Shared cache cleanup was left off.'
    if ((Get-Summary).title -ne 'Finished with items kept') { throw 'Wrong preservation summary' }
    Invoke-Cleanup $plan
    $summary = Get-Summary
    if ($summary.counts.All -ne 6 -or $summary.counts.Removed -ne 3 -or $summary.counts.Review -lt 1) { throw 'Incorrect totals' }
    if ($summary.title -ne 'Some items need review') { throw 'Changed file must trigger review' }
    $text = Get-ReportText
    if (!$text.Contains($files[2].path) -or !$text.Contains('Changed after review') -or !$text.Contains('shared.dll')) { throw 'Incomplete clipboard text' }
    if ($text.IndexOf('[Review]') -gt $text.IndexOf('[Removed]')) { throw 'Errors should come first' }
    $stopped = $true
    if ((Get-Summary).title -ne 'Removal stopped') { throw 'Stopped cleanup reported success' }
    Write-Output $text
    if ([IO.File]::Exists($files[0].path) -or [IO.File]::Exists($files[2].path) -or [IO.Directory]::Exists($empty)) {throw 'Expected removal'}
    if (![IO.File]::Exists($files[1].path) -or ![IO.File]::Exists((Join-Path $root 'notes.txt'))) {throw 'Expected preservation'}
} finally {
    [IO.Directory]::Delete($root,$true)
}

# Exercise the actual filter against a text-only view on non-Windows hosts.
$start = $source.IndexOf('function Show-Results')
$end = $source.IndexOf('function Update-ProgressView')
. ([scriptblock]::Create($source.Substring($start,$end-$start)))
$filters = @{}
$colors = @{}
$labels = @{}
foreach ($key in 'All','Removed','Kept','Review') {
    $filters[$key] = @{BackColor='';ForeColor=''}
    $labels[$key] = $key
}
$view = [pscustomobject]@{TextLength=0;Lines=[Collections.Generic.List[string]]::new()}
$view | Add-Member ScriptMethod Clear { $this.Lines.Clear(); $this.TextLength=0 }
$view | Add-Member ScriptMethod Select {}
$view | Add-Member ScriptMethod ScrollToCaret {}
function Write-Line($text,$font,$color) { $view.Lines.Add($text); $view.TextLength += $text.Length }
foreach ($key in 'Review','Kept','Removed','All') {
    Show-Results $key
    foreach ($row in $results) {
        $expected = $key -eq 'All' -or $row.status -eq $key
        if (($view.Lines -join '|').Contains($row.path) -ne $expected -and $row.path -ne $root) {
            throw ('Incorrect filter ' + $key + ' for ' + $row.path)
        }
    }
    if (!(Get-ReportText).Contains('shared.dll')) { throw 'Copy should include all groups' }
}
