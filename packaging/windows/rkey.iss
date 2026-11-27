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
; With the rKey service, the service starts it instead (see CurStepChanged).
Filename: "{app}\rkey.exe"; Flags: nowait; Check: not ServiceInstalled
Filename: "{app}\rkey-settings.exe"; Description: "Open rKey"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\rkey.exe"; Parameters: "startup disable"; Flags: runhidden; RunOnceId: "startup"
Filename: "taskkill.exe"; Parameters: "/IM rkey.exe /F"; Flags: runhidden; RunOnceId: "kill"

[Code]
// The rKey service (startup mode "As a Windows service") runs from this same
// rkey.exe, as LocalSystem. This per-user setup can't stop it, and Windows
// won't overwrite a running program, but it does allow renaming one.
function ServiceInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM, 'SYSTEM\CurrentControlSet\Services\rKey');
end;

// Before replacing files: tell the rKey service to wait (it would otherwise
// start rkey.exe again within a second), stop the running copy and any open
// window, then move rkey.exe aside in case the service still holds it.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Rc: Integer;
  Exe: String;
begin
  Result := '';
  Exe := ExpandConstant('{app}\rkey.exe');
  DeleteFile(Exe + '.old');
  if FileExists(Exe) then
  begin
    SaveStringToFile(ExpandConstant('{app}\updating'), 'setup', False);
    Exec(Exe, 'quit', '', SW_HIDE, ewWaitUntilTerminated, Rc);
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM rkey-settings.exe /F', '', SW_HIDE, ewWaitUntilTerminated, Rc);
    Sleep(700);
    if not DeleteFile(Exe) then
      RenameFile(Exe, Exe + '.old');
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Rc: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    DeleteFile(ExpandConstant('{app}\updating'));
    // The service still runs the old code: restart it (one admin prompt), and
    // it starts the new rkey.exe. If that's declined, start rKey here.
    if ServiceInstalled then
    begin
      WizardForm.StatusLabel.Caption := 'Restarting the rKey service. Windows asks for admin rights.';
      if not ShellExec('runas', ExpandConstant('{app}\rkey.exe'), 'service restart', '', SW_HIDE, ewWaitUntilTerminated, Rc) or (Rc <> 0) then
        Exec(ExpandConstant('{app}\rkey.exe'), '', '', SW_SHOW, ewNoWait, Rc);
    end;
  end;
end;

// If setup stopped early, put rkey.exe back.
procedure DeinitializeSetup;
var
  Exe: String;
begin
  try
    // {app} isn't known if setup was closed before choosing a folder.
    Exe := ExpandConstant('{app}\rkey.exe');
    if (not FileExists(Exe)) and FileExists(Exe + '.old') then
      RenameFile(Exe + '.old', Exe);
    DeleteFile(ExpandConstant('{app}\updating'));
  except
  end;
end;

function HasWinHotKey: Boolean;
begin
  Result := RegKeyExists(HKCU, 'Software\Brian Mathis\WinHotKey\Default');
end;
