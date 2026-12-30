$ErrorActionPreference = 'Stop'
. ./scripts/Invoke-Msi.ps1
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$source = Get-Content .github/probe/source.txt
if ($source -match '^v') {
  gh release download $source --pattern '*.msi' --dir msi
} else {
  gh run download $source --dir msi
}
$msi = (Get-ChildItem msi -Recurse -Filter *.msi).FullName
"Installer: $msi"
$mt = (Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\mt.exe' | Select-Object -Last 1).FullName
$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -prerelease -products * -property installationPath
cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul && cl /nologo /std:c++20 /EHsc /MT /Fe:path.exe .github\probe\path.cpp >nul"
./path.exe
Copy-Item path.exe path-zh.exe
& $mt -nologo -manifest .github/probe/zh-tw.manifest '-outputresource:path-zh.exe;1'
./path-zh.exe

$folders = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
$original = $env:APPDATA
function Test-Server([string]$exe, [string]$directory, [string]$label) {
  New-Item -ItemType Directory -Force $directory | Out-Null
  Set-ItemProperty $folders AppData $directory
  $data = Join-Path $directory 'WinMcBopomofo'
  New-Item -ItemType Directory -Force $data | Out-Null
  # Logging starts only if the server finds these settings.
  Set-Content (Join-Path $data 'mcbopomofo.ini') "[Server]`r`nLoggingEnabled=1"
  $log = Join-Path $env:TEMP 'mcbopomofo_server.log'
  Remove-Item $log -ErrorAction SilentlyContinue
  $process = Start-Process $exe -PassThru
  $null = $process.Handle
  $ended = $process.WaitForExit(6000)
  $state = if ($ended) { 'ENDED with 0x{0:X8}' -f $process.ExitCode } else { 'running' }
  $files = (Get-ChildItem $data | ForEach-Object Name) -join ', '
  "== ${label}: $state; settings found: $(Test-Path $log); files: $files"
  if (Test-Path $log) { Get-Content $log -Encoding utf8 | Select-String 'user|ini|Failed|Creat' | Select-Object -First 12 }
  if (-not $ended) { $process.Kill(); $process.WaitForExit() }
}
Invoke-Msi $msi '/i'
Start-Sleep 3
Get-Process McBopomofoServer* -ErrorAction SilentlyContinue | Stop-Process -Force
$server = (Get-ItemPropertyValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'Win-McBopomofo-Server').Trim('"')
$chinese = Join-Path (Split-Path $server) 'McBopomofoServer_zh.exe'
Copy-Item $server $chinese
& $mt -nologo -manifest .github/probe/zh-tw.manifest "-outputresource:$chinese;1"
$name = -join [char[]](0x738B, 0x5C0F, 0x660E)
$emoji = "$name-" + [char]::ConvertFromUtf32(0x1F600)
try {
  Test-Server $server 'C:\probe\plain\Roaming' 'Western system, ASCII name'
  Test-Server $server "C:\probe\$name\Roaming" 'Western system, Chinese name'
  Test-Server $chinese 'C:\probe\plain2\Roaming' 'zh-TW system, ASCII name'
  Test-Server $chinese "C:\probe\$name-2\Roaming" 'zh-TW system, Chinese name'
  Test-Server $chinese "C:\probe\$emoji\Roaming" 'zh-TW system, name with an emoji'
} finally {
  Set-ItemProperty $folders AppData '%USERPROFILE%\AppData\Roaming' -Type ExpandString
}

"== How Windows reads settings files"
Add-Type -Namespace Win -Name Ini -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
public static extern uint GetPrivateProfileIntW(string section, string key, int fallback, string file);
[DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
public static extern uint GetPrivateProfileStringW(string section, string key, string fallback, System.Text.StringBuilder value, uint size, string file);
'@
$bom = [byte[]](0xEF, 0xBB, 0xBF)
$cases = [ordered]@{
  'plain' = "[General]`r`nK=0`r`n"
  'UTF-8 BOM' = "BOM[General]`r`nK=0`r`n"
  'UTF-8 BOM, second section' = "BOM[General]`r`nK=0`r`n[General]`r`nK=2`r`n"
  'no closing bracket' = "[General`r`nK=0`r`n"
  'text after the bracket' = "[General] ; see [x]`r`nK=0`r`n"
  'blanks in the brackets' = "[ General ]`r`nK=0`r`n"
  'empty value' = "[General]`r`nK=`r`n"
  'empty quotes' = "[General]`r`nK=`"`"`r`n"
  'blank in quotes' = "[General]`r`nK=`" 1`"`r`n"
  'hexadecimal' = "[General]`r`nK=0x10`r`n"
  'plus sign' = "[General]`r`nK=+3`r`n"
  'minus sign' = "[General]`r`nK=-3`r`n"
  'digits and text' = "[General]`r`nK=12abc`r`n"
  'text only' = "[General]`r`nK=abc`r`n"
  'value and comment' = "[General]`r`nK=0 ; off`r`n"
  'bare key first' = "[General]`r`nK`r`nK=0`r`n"
  'repeated key' = "[General]`r`nK=0`r`nK=2`r`n"
  'repeated section' = "[General]`r`nA=1`r`n[General]`r`nK=0`r`n"
  'commented key' = "[General]`r`n;K=0`r`n"
  'other case' = "[GENERAL]`r`nk=0`r`n"
}
foreach ($name in $cases.Keys) {
  $text = $cases[$name]
  $bytes = if ($text.StartsWith('BOM')) { $bom + [Text.Encoding]::ASCII.GetBytes($text.Substring(3)) } else { [Text.Encoding]::ASCII.GetBytes($text) }
  $file = "C:\probe\case-$([guid]::NewGuid()).ini"
  [IO.File]::WriteAllBytes($file, $bytes)
  $value = [Text.StringBuilder]::new(100)
  $null = [Win.Ini]::GetPrivateProfileStringW('General', 'K', '<default>', $value, 100, $file)
  $number = [int][BitConverter]::ToInt32([BitConverter]::GetBytes([Win.Ini]::GetPrivateProfileIntW('General', 'K', 7, $file)), 0)
  "INI ${name}: number $number (7 is the default), text [$value]"
}
