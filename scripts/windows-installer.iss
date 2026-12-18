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

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "BlinkIM.exe"; Flags: ignoreversion
Source: "..\assets\blinkim-windows.ico"; DestDir: "{app}"; DestName: "BlinkIM.ico"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\BlinkIM"; Filename: "{app}\BlinkIM.exe"; WorkingDir: "{app}"; AppUserModelID: "dev.blinkim.windows"
Name: "{autodesktop}\BlinkIM"; Filename: "{app}\BlinkIM.exe"; WorkingDir: "{app}"; AppUserModelID: "dev.blinkim.windows"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\dev.blinkim.windows"; ValueType: string; ValueName: "DisplayName"; ValueData: "BlinkIM"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\dev.blinkim.windows"; ValueType: string; ValueName: "IconUri"; ValueData: "{app}\BlinkIM.ico"

[Run]
Filename: "{app}\BlinkIM.exe"; Description: "Launch BlinkIM"; Flags: nowait postinstall skipifsilent
