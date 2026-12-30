# Installs ('/i') or removes ('/x') an MSI quietly, for the tests of the installed build.
function Invoke-Msi([string]$msi, [string]$action) {
  # Start-Process -Wait would also wait for the server that the installer starts.
  $log = "$env:RUNNER_TEMP\msi.log"
  $process = Start-Process msiexec.exe -ArgumentList $action, "`"$msi`"", '/qn', '/norestart', '/l*v', "`"$log`"" -PassThru
  $null = $process.Handle
  if (-not $process.WaitForExit(240000)) { throw "msiexec $action timed out" }
  if ($process.ExitCode -notin 0, 3010) {
    Get-Content $log -Tail 80
    throw "msiexec $action failed with $($process.ExitCode)"
  }
}
