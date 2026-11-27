; rKey installer (Inno Setup 6). Per-user: installs to %LOCALAPPDATA%\Programs\rKey
; with no administrator prompt. Built by .github/workflows/release.yml:
;   ISCC /DAppVersion=1.2.3 /DArch=x64 /DSourceDir=..\..\dist\rKey packaging\windows\rkey.iss

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\rKey"
#endif

[Setup]
AppId={{7B6F2E4A-1C3D-4E8B-9A57-2D6C0F1B8E3A}
AppName=rKey
AppVersion={#AppVersion}
AppPublisher=Tripto Afsin
AppPublisherURL=https://github.com/TriptoAfsin/rKey
DefaultDirName={localappdata}\Programs\rKey
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=rKey_{#AppVersion}_{#Arch}_setup
SetupIconFile=rkey.ico
UninstallDisplayIcon={app}\rkey.exe
Compression=lzma2/ultra
SolidCompression=yes
WizardStyle=modern
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Files]
Source: "{#SourceDir}\rkey.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\rkey-settings.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\rKey"; Filename: "{app}\rkey-settings.exe"

[Tasks]
Name: "startup"; Description: "Start rKey when I sign in"; Flags: checkedonce
Name: "import"; Description: "Import my WinHotKey hotkeys"; Flags: checkedonce; Check: HasWinHotKey

[Run]
Filename: "{app}\rkey.exe"; Parameters: "import winhotkey"; Tasks: import; Flags: runhidden
Filename: "{app}\rkey.exe"; Parameters: "startup enable"; Tasks: startup; Flags: runhidden
; The hotkeys start right away (the tray icon); "Open rKey" also opens the window.
Filename: "{app}\rkey.exe"; Flags: nowait
Filename: "{app}\rkey-settings.exe"; Description: "Open rKey"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\rkey.exe"; Parameters: "startup disable"; Flags: runhidden; RunOnceId: "startup"
Filename: "taskkill.exe"; Parameters: "/IM rkey.exe /F"; Flags: runhidden; RunOnceId: "kill"

[Code]
// Before replacing files: tell the rKey service to wait (it would otherwise
// start the old rkey.exe again within a second), then stop the running copy
// and any open window, so nothing holds the files.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Rc: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\rkey.exe')) then
  begin
    SaveStringToFile(ExpandConstant('{app}\updating'), 'setup', False);
    Exec(ExpandConstant('{app}\rkey.exe'), 'quit', '', SW_HIDE, ewWaitUntilTerminated, Rc);
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM rkey-settings.exe /F', '', SW_HIDE, ewWaitUntilTerminated, Rc);
    Sleep(700);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    DeleteFile(ExpandConstant('{app}\updating'));
end;

function HasWinHotKey: Boolean;
begin
  Result := RegKeyExists(HKCU, 'Software\Brian Mathis\WinHotKey\Default');
end;
