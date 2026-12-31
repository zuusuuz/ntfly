; Makes the installer for Windows, with Inno Setup 6. The files come from build.ps1.
; It installs for one user and needs no administrator.

#ifndef Version
  #define Version "0.1.0"
#endif
#define Id "io.github.zuusuuz.Ntfly"

[Setup]
AppId={#Id}
AppName=Ntfly
AppVersion={#Version}
AppPublisher=zuusuuz
AppPublisherURL=https://github.com/zuusuuz/ntfly
DefaultDirName={localappdata}\Programs\Ntfly
DisableProgramGroupPage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
SetupIconFile=..\..\data\windows\ntfly.ico
UninstallDisplayIcon={app}\ntfly.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\..\target\windows
OutputBaseFilename=Ntfly-{#Version}-setup
CloseApplications=no

[Files]
Source: "..\..\target\windows\Ntfly\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[InstallDelete]
; Parts of Qt from an older version.
Type: filesandordirs; Name: "{app}\qml"

[Icons]
; The id ties popups and the taskbar to this entry.
Name: "{autoprograms}\Ntfly"; Filename: "{app}\ntfly.exe"; AppUserModelID: "{#Id}"

[Tasks]
Name: startup; Description: "Start Ntfly in the background when I sign in"

[Registry]
; The same entry that the switch in the settings writes.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Ntfly"; ValueData: """{app}\ntflyd.exe"""; Tasks: startup
; What the service writes when it runs.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#Id}"; ValueType: none; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{6F1D3C52-8A47-4B0E-9C65-2E7D1B94A3F8}"; ValueType: none; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\Ntfly.Send"; ValueType: none; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\ntflyd.exe"; Flags: nowait runasoriginaluser
Filename: "{app}\ntfly.exe"; Description: "Open Ntfly"; Flags: nowait postinstall skipifsilent

[Code]
{ The files cannot be replaced while the programs run. }
procedure StopNtfly;
var
  Code: Integer;
begin
  { First the kind way, which takes the icon out of the taskbar. }
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/im ntflyd.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Code = 0 then
    Sleep(1500);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im ntfly.exe /im ntflyd.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Code = 0 then
    Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopNtfly;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
  begin
    StopNtfly;
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Ntfly');
  end;
end;
