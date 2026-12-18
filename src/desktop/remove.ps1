# The reviewed paths arrive as JSON data. Never evaluate a path as shell input.
$ErrorActionPreference = 'Stop'
function Check-PathChain([string]$Path) {
    if (![IO.Path]::IsPathRooted($Path)) { throw 'Expected an absolute path' }
    $cursor = [IO.Path]::GetFullPath($Path)
    while ($cursor) {
        if ([IO.File]::GetAttributes($cursor) -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Linked path'
        }
        $cursor = [IO.Path]::GetDirectoryName($cursor)
    }
}
function Remove-ReviewedFile($entry) {
    $path = $entry.path
    for ($attempt=0; $attempt -lt 25; $attempt++) {
        try {
            Check-PathChain $path
            $stream = [IO.File]::OpenRead($path)
            try {
                $sha = [Security.Cryptography.SHA256]::Create()
                try { $hash = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','') }
                finally { $sha.Dispose() }
            } finally { $stream.Dispose() }
            if ($hash -ne $entry.hash) { throw 'Changed after review' }
            [IO.File]::Delete($path)
            return
        } catch [IO.IOException], [UnauthorizedAccessException] {
            if ($attempt -ge 24) { throw }
            Start-Sleep -Milliseconds 200
        }
    }
}
function Invoke-Cleanup($plan) {
    foreach ($entry in $plan.files) {
        try {
            Remove-ReviewedFile $entry
            Report ('Removed   ' + $entry.path)
        } catch { Report ('Kept   ' + $entry.path + '   ' + $_.Exception.Message) }
    }
    foreach ($dir in $plan.dirs) {
        try {
            Check-PathChain $dir
            [IO.Directory]::Delete($dir,$false)
            Report ('Removed empty folder   ' + $dir)
        } catch { Report ('Kept folder   ' + $dir + '   ' + $_.Exception.Message) }
    }
}

# No script, log or helper executable is written to disk.
Add-Type -AssemblyName System.Windows.Forms
$reader = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.UTF8Encoding]::new($false))
[Windows.Forms.Application]::EnableVisualStyles()
$form = [Windows.Forms.Form]::new()
$form.Text = 'Removing Subtle'
$form.Width = 760
$form.Height = 500
$form.StartPosition = 'CenterScreen'
$form.ControlBox = $false
$log = [Windows.Forms.TextBox]::new()
$log.Multiline = $true
$log.ReadOnly = $true
$log.ScrollBars = 'Vertical'
$log.Dock = 'Fill'
$form.Controls.Add($log)
function Report([string]$text) {
    $log.AppendText($text + [Environment]::NewLine)
    [Windows.Forms.Application]::DoEvents()
}
[Console]::WriteLine('READY')
$line = $reader.ReadLine()
if (!$line) { exit 1 }
$plan = ConvertFrom-Json -InputObject $line
[Console]::WriteLine('REVIEWED')
if ($reader.ReadLine() -ne 'REMOVE') { exit 1 }
$form.Show()
try {
    foreach ($msg in $plan.notes) { Report $msg }
    Report 'Waiting for Subtle to exit...'
    foreach ($id in $plan.processes) {
        try { $proc = [Diagnostics.Process]::GetProcessById($id) }
        catch [ArgumentException] { continue }
        if (!$proc.WaitForExit(15000)) { throw 'Subtle is still running. File cleanup cancelled.' }
    }
    Invoke-Cleanup $plan
    Report 'Review any kept items above. Close this window when finished.'
} catch { Report ('Stopped   ' + $_.Exception.Message) }
$form.Text = 'Subtle removal report'
$form.ControlBox = $true
$form.Activate()
[Windows.Forms.Application]::Run($form)
