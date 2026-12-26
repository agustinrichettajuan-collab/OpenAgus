# The "Open Agus" shortcut on the desktop, and the shortcuts of the program under the name it
# had (openmapper.exe) pointed at it. The program runs this itself (src/own_name.rs):
#   OA_EXE   the program
#   OA_WAS   where it was under its old name (empty: nowhere)
#   OA_MAKE  1: make the desktop's shortcut if there is none
#   OA_PLACES  folders to look in instead of the person's own (for the checks), the first the desktop
$ErrorActionPreference = 'SilentlyContinue'
$shell = New-Object -ComObject WScript.Shell
if ($env:OA_PLACES) { $places = $env:OA_PLACES -split ';' } else {
  $places = @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'), (Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'))
}
function Aim($link) {
  $link.TargetPath = $env:OA_EXE
  $link.WorkingDirectory = Split-Path $env:OA_EXE
  $link.IconLocation = "$($env:OA_EXE),0"
  $link.Description = 'Open Agus: editor de mapas para openOMSI y OMSI 2'
  $link.Save()
}
foreach ($place in $places) {
  if (-not (Test-Path -LiteralPath $place)) { continue }
  foreach ($file in Get-ChildItem -LiteralPath $place -Filter *.lnk) {
    $link = $shell.CreateShortcut($file.FullName)
    if ($env:OA_WAS -and $link.TargetPath -eq $env:OA_WAS) {
      Aim $link
      $name = Join-Path $place 'Open Agus.lnk'
      if ($file.BaseName -like 'openmapper*' -and -not (Test-Path -LiteralPath $name)) { Move-Item -LiteralPath $file.FullName $name }
    }
  }
}
$own = Join-Path $places[0] 'Open Agus.lnk'
if ($env:OA_MAKE -eq '1' -or (Test-Path -LiteralPath $own)) { Aim ($shell.CreateShortcut($own)) }
