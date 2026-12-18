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
            Update-ProgressView $path
            Start-Sleep -Milliseconds 200
        }
    }
}
$results = [Collections.Generic.List[object]]::new()
function Add-Result($status,$kind,$path,$reason='') {
    $results.Add([pscustomobject]@{status=$status;kind=$kind;path=$path;reason=$reason})
}
function Invoke-Cleanup($plan) {
    foreach ($entry in $plan.files) {
        try {
            Remove-ReviewedFile $entry
            Add-Result Removed File $entry.path
        } catch {
            Add-Result Review File $entry.path $_.Exception.GetBaseException().Message
        }
        Update-ProgressView $entry.path
    }
    foreach ($dir in $plan.dirs) {
        try {
            Check-PathChain $dir
            [IO.Directory]::Delete($dir,$false)
            Add-Result Removed Folder $dir
        } catch {
            $cause = $_.Exception.GetBaseException()
            # ERROR_DIR_NOT_EMPTY is expected when a user file is preserved.
            if (($cause.HResult -band 65535) -eq 145 -or ($IsLinux -and $cause.HResult -eq 39)) {
                Add-Result Kept Folder $dir 'Contains other files.'
            } else {
                Add-Result Review Folder $dir $cause.Message
            }
        }
        Update-ProgressView $dir
    }
}
function Get-Summary {
    $counts = @{All=$results.Count; Removed=0; Kept=0; Review=0}
    foreach ($row in $results) { $counts[$row.status]++ }
    $title = 'Removal complete'
    if ($counts.Kept) { $title = 'Finished with items kept' }
    if ($counts.Review) { $title = 'Some items need review' }
    if ($stopped) { $title = 'Removal stopped' }
    [pscustomobject]@{title=$title;counts=$counts}
}
function Get-ReportText {
    $summary = Get-Summary
    $counts = $summary.counts
    $lines = @('Subtle removal report', $summary.title,
        ('Removed {0}   |   Kept {1}   |   Needs review {2}' -f $counts.Removed,$counts.Kept,$counts.Review))
    foreach ($group in 'Review','Kept','Removed') {
        foreach ($row in $results) {
            if ($row.status -eq $group) {
                $lines += ('[{0}] {1}   {2}' -f $group,$row.kind,$row.path)
                if ($row.reason) { $lines += ('    ' + $row.reason) }
            }
        }
    }
    $lines -join [Environment]::NewLine
}

# No script, log or helper executable is written to disk.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$reader = [IO.StreamReader]::new([Console]::OpenStandardInput(), [Text.UTF8Encoding]::new($false))
[Windows.Forms.Application]::EnableVisualStyles()
$dark = [Microsoft.Win32.Registry]::GetValue('HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize','SystemUsesLightTheme',1) -eq 0
function Tone($light,$night) {
    if ($dark) { return [Drawing.ColorTranslator]::FromHtml($night) }
    [Drawing.ColorTranslator]::FromHtml($light)
}
$paper = Tone '#F4F6F9' '#181A1F'
$panel = Tone '#FFFFFF' '#23262D'
$ink = Tone '#182231' '#F3F5F8'
$muted = Tone '#526073' '#B5BFCC'
$accent = Tone '#2658CF' '#94B5FF'
$colors = @{All=$accent;Removed=(Tone '#087158' '#6FDDB8');Kept=$muted;Review=(Tone '#A14B09' '#FFC078')}
$labels = @{All='All';Removed='Removed';Kept='Kept';Review='Needs review'}
$regular = [Drawing.Font]::new('Segoe UI',10)
$strong = [Drawing.Font]::new('Segoe UI Semibold',10)
$heading = [Drawing.Font]::new('Segoe UI Semibold',18)
$form = [Windows.Forms.Form]::new()
$form.Text = 'Subtle'
$form.Font = $regular
$form.BackColor = $paper
$form.ForeColor = $ink
$form.StartPosition = 'CenterScreen'
$form.ControlBox = $false
$form.ShowIcon = $false
$scale = $regular.Height / 19.0
function Px($n) { [int][Math]::Round($scale * $n) }
$area = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$form.ClientSize = [Drawing.Size]::new([Math]::Min((Px 740),$area.Width-40),[Math]::Min((Px 600),$area.Height-72))
$form.MinimumSize = [Drawing.Size]::new([Math]::Min((Px 580),$form.Width),[Math]::Min((Px 410),$form.Height))
$form.Padding = [Windows.Forms.Padding]::new((Px 24),(Px 16),(Px 24),(Px 16))
function Grid($parent,$rows) {
    $grid = [Windows.Forms.TableLayoutPanel]::new()
    $grid.Dock = 'Fill'
    $grid.Margin = [Windows.Forms.Padding]::Empty
    $grid.ColumnCount = 1
    $grid.RowCount = $rows.Count
    foreach ($height in $rows) {
        $style = [Windows.Forms.RowStyle]::new()
        if ($height) { $style.SizeType = 'Absolute'; $style.Height = Px $height }
        else { $style.SizeType = 'Percent'; $style.Height = 100 }
        [void]$grid.RowStyles.Add($style)
    }
    $parent.Controls.Add($grid)
    return $grid
}
function Caption($parent,$text,$font,$color) {
    $label = [Windows.Forms.Label]::new()
    $label.Text = $text
    $label.UseMnemonic = $false
    $label.AutoEllipsis = $true
    $label.Font = $font
    $label.ForeColor = $color
    $label.Dock = 'Fill'
    $label.TextAlign = 'MiddleLeft'
    $parent.Controls.Add($label)
    return $label
}
function ActionButton($text) {
    $button = [Windows.Forms.Button]::new()
    $button.FlatStyle = 'Flat'
    $button.FlatAppearance.BorderSize = 0
    $button.Cursor = [Windows.Forms.Cursors]::Hand
    $button.Text = $text
    $button.Font = $strong
    $button.ForeColor = $ink
    $button.BackColor = $panel
    $button.Dock = 'Fill'
    $button.Margin = [Windows.Forms.Padding]::new((Px 3),(Px 7),(Px 3),(Px 7))
    return $button
}
$layout = Grid $form @(25,43,32,57,0,58)
$brand = Caption $layout 'SUBTLE   /   REMOVAL REPORT' $strong $accent
$title = Caption $layout 'Removing Subtle' $heading $ink
$hint = Caption $layout 'Waiting for Subtle to exit...' $regular $muted
$tabs = Grid $layout @(0)
$tabs.ColumnCount = 4
$filters = @{}
foreach ($key in 'All','Removed','Kept','Review') {
    [void]$tabs.ColumnStyles.Add([Windows.Forms.ColumnStyle]::new([Windows.Forms.SizeType]::Percent,25))
    $tab = ActionButton $labels[$key]
    $tab.Tag = $key
    $tab.Enabled = $false
    $tab.Add_Click({ Show-Results $this.Tag })
    $filters[$key] = $tab
    $tabs.Controls.Add($tab)
}
$view = [Windows.Forms.RichTextBox]::new()
$view.Dock = 'Fill'
$view.BorderStyle = 'None'
$view.BackColor = $panel
$view.ReadOnly = $true
$view.DetectUrls = $false
$view.WordWrap = $true
$view.ScrollBars = 'Vertical'
$view.AccessibleName = 'Removal details'
$layout.Controls.Add($view)
$footer = Grid $layout @(0)
$footer.ColumnCount = 3
[void]$footer.ColumnStyles.Add([Windows.Forms.ColumnStyle]::new([Windows.Forms.SizeType]::Percent,100))
foreach ($width in 138,110) {
    [void]$footer.ColumnStyles.Add([Windows.Forms.ColumnStyle]::new([Windows.Forms.SizeType]::Absolute,(Px $width)))
}
$notice = Caption $footer 'No report saved to disk' $regular $muted
$copy = ActionButton 'Copy report'
$close = ActionButton 'Close'
$close.BackColor = $accent
$close.ForeColor = $paper
$copy.Enabled = $false
$close.Enabled = $false
$footer.Controls.Add($copy)
$footer.Controls.Add($close)
$copy.Add_Click({
    try {
        [Windows.Forms.Clipboard]::SetText((Get-ReportText))
        $notice.Text = 'Full report copied'
    } catch { $notice.Text = 'Clipboard busy. Try again.' }
})
$close.Add_Click({ $form.Close() })
function Write-Line($text,$font,$color) {
    $view.SelectionStart = $view.TextLength
    $view.SelectionIndent = Px 16
    $view.SelectionRightIndent = Px 16
    $view.SelectionFont = $font
    $view.SelectionColor = $color
    $view.AppendText($text + [Environment]::NewLine)
}
function Show-Results($filter) {
    $view.Clear()
    foreach ($group in 'Review','Kept','Removed','All') {
        $selected = $group -eq $filter
        $button = $filters[$group]
        $button.BackColor = $panel
        $button.ForeColor = $colors[$group]
        if ($selected) {
            $button.BackColor = $colors[$group]
            $button.ForeColor = $paper
        }
        if ($group -eq 'All' -or (!$selected -and $filter -ne 'All')) { continue }
        if (!$summary.counts[$group]) { continue }
        Write-Line '' $regular $ink
        Write-Line ($labels[$group].ToUpperInvariant() + '   ' + $summary.counts[$group]) $strong $colors[$group]
        foreach ($row in $results) {
            if ($row.status -ne $group) { continue }
            $name = ($row.path -split '[\\/]')[-1]
            Write-Line '' $regular $ink
            Write-Line ($name + '    /    ' + $row.kind) $strong $ink
            if ($name -ne $row.path) { Write-Line $row.path $regular $muted }
            if ($row.reason) { Write-Line $row.reason $regular $colors[$group] }
        }
    }
    if (!$view.TextLength) { Write-Line 'No items in this group.' $regular $muted }
    $view.Select(0,0)
    $view.ScrollToCaret()
}
function Update-ProgressView($path) {
    $hint.Text = ('Processed {0} of {1}' -f $results.Count,$total)
    $view.Clear()
    Write-Line '' $regular $ink
    Write-Line 'Processing' $strong $accent
    Write-Line $path $regular $muted
    [Windows.Forms.Application]::DoEvents()
}
[Console]::WriteLine('READY')
$line = $reader.ReadLine()
if (!$line) { exit 1 }
$plan = ConvertFrom-Json -InputObject $line
[Console]::WriteLine('REVIEWED')
if ($reader.ReadLine() -ne 'REMOVE') { exit 1 }
$stopped = $false
$form.Show()
try {
    foreach ($msg in $plan.notes) { $results.Add($msg) }
    $total = $results.Count + $plan.files.Count + $plan.dirs.Count
    foreach ($id in $plan.processes) {
        try { $proc = [Diagnostics.Process]::GetProcessById($id) }
        catch [ArgumentException] { continue }
        $watch = [Diagnostics.Stopwatch]::StartNew()
        while (!$proc.WaitForExit(100)) {
            [Windows.Forms.Application]::DoEvents()
            if ($watch.ElapsedMilliseconds -gt 15000) { throw 'Subtle is still running. File cleanup cancelled.' }
        }
    }
    Invoke-Cleanup $plan
} catch {
    $stopped = $true
    Add-Result Review Cleanup 'Cleanup interrupted' $_.Exception.Message
}
$summary = Get-Summary
$title.Text = $summary.title
$hint.Text = 'Select a group to filter the details below.'
if ($summary.counts.Review) { $hint.Text = 'Review the items below before closing this window.' }
elseif (!$summary.counts.Kept) { $hint.Text = 'All selected items were removed.' }
foreach ($key in $filters.Keys) {
    $filters[$key].Text = $labels[$key] + '   ' + $summary.counts[$key]
    $filters[$key].Enabled = $true
}
Show-Results All
$copy.Enabled = $true
$close.Enabled = $true
$form.Text = 'Subtle removal report'
$form.ControlBox = $true
$form.CancelButton = $close
$form.Activate()
[Windows.Forms.Application]::Run($form)
