; Usage, after `cargo build --release`: ISCC /DVersion=X.Y.Z packaging\windows.iss
; Writes dist\Keepo-X.Y.Z-setup.exe.
#ifndef Version
  #error Pass the version with /DVersion=X.Y.Z
#endif

[Setup]
; Never change it: an update finds the installed Keepo by this id.
AppId={{87143353-F05C-42F3-87DA-B6756B192CC1}
AppName=Keepo
AppVersion={#Version}
AppPublisher=Keepo contributors
VersionInfoVersion={#Version}
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={autopf}\Keepo
DisableProgramGroupPage=yes
CloseApplications=yes
WizardStyle=modern
SetupIconFile=assets\logo\icon.ico
UninstallDisplayIcon={app}\icon.ico
SolidCompression=yes
SourceDir=..
OutputDir=dist
OutputBaseFilename=Keepo-{#Version}-setup

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "target\release\keepo.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\logo\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Keepo"; Filename: "{app}\keepo.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\Keepo"; Filename: "{app}\keepo.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

; For "start with the computer", the app writes the first value (login_item in rune-shell) and
; Windows the second. Installing leaves them alone, and uninstalling removes them.
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "app.keepo.Keepo"; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: none; ValueName: "app.keepo.Keepo"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\keepo.exe"; Description: "{cm:LaunchProgram,Keepo}"; Flags: nowait postinstall skipifsilent

[Code]
function SetFileAttributes(Path: String; Attributes: DWORD): BOOL;
external 'SetFileAttributesW@kernel32.dll stdcall uninstallonly';

function IsOpen(Path: String): Boolean;
begin
  Result := False;
  try
    TFileStream.Create(Path, fmOpenReadWrite or fmShareDenyNone).Free;
  except
    Result := True;
  end;
end;

{ Windows does not delete a running program, and only the installer knows how to close it. }
function InitializeUninstall: Boolean;
var
  App: String;
begin
  App := ExpandConstant('{app}\keepo.exe');
  Result := True;
  { A read-only file would look open, and could not be deleted. }
  if FileExists(App) then
    SetFileAttributes(App, FILE_ATTRIBUTE_NORMAL);
  while Result and FileExists(App) and IsOpen(App) do
    Result := SuppressibleMsgBox('Feche o Keepo para desinstalar.', mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;
