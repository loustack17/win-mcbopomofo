param([string]$Part, [int]$Count, [int]$Seconds = 60)
$folder = New-Item -ItemType Directory -Force "$env:RUNNER_TEMP/repeat"
$name = $Part -replace ' ', '-'

function Save-Screen($path) {
  Add-Type -AssemblyName System.Drawing, System.Windows.Forms
  $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $bitmap = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
  [System.Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $bitmap.Save($path)
}

$failed = 0
foreach ($iteration in 1..$Count) {
  $log = "$folder/$name-$iteration.log"
  $test = Start-Process build/bin/Debug/TypingTest.exe -PassThru -NoNewWindow -RedirectStandardOutput $log `
    -ArgumentList '--delete-user-data', "`"$Part`""
  $null = $test.Handle
  $ended = $test.WaitForExit($Seconds * 1000)
  "$(Get-Date -Format HH:mm:ss) iteration $iteration ended=$ended exit=$(if ($ended) { $test.ExitCode })"
  if (-not $ended) {
    Get-Content $log
    Get-Process | Sort-Object StartTime -Descending -ErrorAction SilentlyContinue | Select-Object -First 25 Id, ProcessName, Responding, MainWindowTitle, StartTime | Format-Table -AutoSize | Out-String -Width 200
    try { Save-Screen "$folder/$name-$iteration.png" } catch { "no screenshot: $_" }
    $test.Kill($true)
    "${Part}: iteration $iteration stalled"
    exit 1
  }
  if ($test.ExitCode -ne 0) { $failed++; Get-Content $log | Select-String -Context 0, 1 'FAIL' }
}
"${Part} iterations: $Count, failed iterations: $failed"
if ($failed) { exit 1 }
