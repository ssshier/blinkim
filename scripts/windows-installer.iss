#ifndef AppVersion
  #error AppVersion must be supplied by build-windows.ps1
#endif
#ifndef AppExe
  #error AppExe must be supplied by build-windows.ps1
#endif
#ifndef OutputDir
  #error OutputDir must be supplied by build-windows.ps1
#endif

[Setup]
AppId={{A136D3DC-2E42-40CC-854B-12F380DB46A9}
AppName=BlinkIM
AppVersion={#AppVersion}
AppPublisher=BlinkIM
VersionInfoVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\BlinkIM
DefaultGroupName=BlinkIM
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=BlinkIM-{#AppVersion}-windows-x86_64-setup
SetupIconFile=..\assets\blinkim-windows.ico
UninstallDisplayIcon={app}\BlinkIM.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked
Name: "contextmenu"; Description: "Add ""Send with BlinkIM"" to Explorer context menu & Send To"; GroupDescription: "OS Integration:"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "BlinkIM.exe"; Flags: ignoreversion
Source: "..\assets\blinkim-windows.ico"; DestDir: "{app}"; DestName: "BlinkIM.ico"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\BlinkIM"; Filename: "{app}\BlinkIM.exe"; WorkingDir: "{app}"; AppUserModelID: "dev.blinkim.windows"
Name: "{autodesktop}\BlinkIM"; Filename: "{app}\BlinkIM.exe"; WorkingDir: "{app}"; AppUserModelID: "dev.blinkim.windows"; Tasks: desktopicon
Name: "{usersendto}\BlinkIM"; Filename: "{app}\BlinkIM.exe"; Parameters: "--quick-drop"; WorkingDir: "{app}"; IconFilename: "{app}\BlinkIM.ico"; Tasks: contextmenu

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\dev.blinkim.windows"; ValueType: string; ValueName: "DisplayName"; ValueData: "BlinkIM"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\dev.blinkim.windows"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\BlinkIM.ico"
Root: HKCU; Subkey: "Software\Classes\*\shell\BlinkIMQuickDrop"; ValueType: string; ValueName: ""; ValueData: "Send with BlinkIM"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\BlinkIMQuickDrop"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\BlinkIM.exe"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\BlinkIMQuickDrop\command"; ValueType: string; ValueName: ""; ValueData: """{app}\BlinkIM.exe"" --quick-drop ""%1"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\BlinkIMQuickDrop"; ValueType: string; ValueName: ""; ValueData: "Send with BlinkIM"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\BlinkIMQuickDrop"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\BlinkIM.exe"",0"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\BlinkIMQuickDrop\command"; ValueType: string; ValueName: ""; ValueData: """{app}\BlinkIM.exe"" --quick-drop ""%1"""; Tasks: contextmenu

[Run]
Filename: "{app}\BlinkIM.exe"; Description: "Launch BlinkIM"; Flags: nowait postinstall skipifsilent
Filename: "{app}\BlinkIM.exe"; Flags: nowait postinstall; Check: ShouldAutoStart

[Code]
const
  WM_CLOSE = $0010;

function ShouldAutoStart(): Boolean;
begin
  Result := ExpandConstant('{param:AUTOSTART|0}') = '1';
end;

procedure CloseRunningBlinkIM();
var
  TrayWnd: HWND;
  Attempts: Integer;
  ResultCode: Integer;
begin
  // 1. Ask the running instance to quit cleanly via its hidden tray window
  //    so SQLite WAL and active sessions flush before exit.
  TrayWnd := FindWindowByClassName('BlinkIMTrayWindowClass');
  if TrayWnd <> 0 then
  begin
    PostMessage(TrayWnd, WM_CLOSE, 0, 0);
    Attempts := 0;
    while (FindWindowByClassName('BlinkIMTrayWindowClass') <> 0) and (Attempts < 10) do
    begin
      Sleep(150);
      Attempts := Attempts + 1;
    end;
    // Give the main process a brief moment to complete app.quit() after tray teardown.
    Sleep(600);
  end;

  // 2. Fallback for older builds (<= 0.2.0) that ignored external WM_CLOSE on the
  //    tray window or stayed resident in the background tray.
  if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM BlinkIM.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
  begin
    if ResultCode = 0 then
      Sleep(400);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseRunningBlinkIM();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  CloseRunningBlinkIM();
  Result := True;
end;
