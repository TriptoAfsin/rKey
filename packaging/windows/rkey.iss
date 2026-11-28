; rKey installer (Inno Setup 6). Installs for all users to Program Files\rKey,
; so it asks for administrator rights once. Hotkeys stay per user, in
; %APPDATA%\rKey. Built by .github/workflows/release.yml:
;   ISCC /DAppVersion=1.2.3 /DArch=x64 /DSourceDir=..\..\dist\rKey packaging\windows\rkey.iss
;
; Updating, from any earlier rKey:
; - Up to 0.1.5 rKey installed per user, in %LOCALAPPDATA%\Programs\rKey. Setup
;   moves that install here: it stops rKey, removes the old program files,
;   shortcut and Apps entry, and keeps everything in %APPDATA%\rKey.
; - However rKey started (sign-in, admin task or the rKey service), it starts
;   the same way afterwards, pointing at the new rkey.exe (rkey startup apply).
; - The service runs from rkey.exe, so setup stops it first and the new one
;   starts it again.

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\rKey"
#endif

#define AppIdGuid "{7B6F2E4A-1C3D-4E8B-9A57-2D6C0F1B8E3A}"

[Setup]
AppId={{#AppIdGuid}
AppName=rKey
AppVersion={#AppVersion}
AppPublisher=Tripto Afsin
AppPublisherURL=https://github.com/TriptoAfsin/rKey
DefaultDirName={autopf}\rKey
DisableProgramGroupPage=yes
PrivilegesRequired=admin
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
Name: "{autoprograms}\rKey"; Filename: "{app}\rkey-settings.exe"

[Tasks]
; Only for a first install: an update keeps however rKey already starts.
Name: "startup"; Description: "Start rKey when I sign in"; Check: not IsUpdate
Name: "import"; Description: "Import my WinHotKey hotkeys"; Flags: checkedonce; Check: HasWinHotKey

[Run]
; Hotkeys are per user: these run as you, not as administrator.
Filename: "{app}\rkey.exe"; Parameters: "import winhotkey"; Tasks: import; Flags: runhidden runasoriginaluser
; "Open rKey" opens the window; the hotkeys start either way (CurStepChanged).
Filename: "{app}\rkey-settings.exe"; Description: "Open rKey"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "{app}\rkey.exe"; Parameters: "startup apply off"; Flags: runhidden; RunOnceId: "startup"
Filename: "{sys}\taskkill.exe"; Parameters: "/IM rkey.exe /F"; Flags: runhidden; RunOnceId: "kill"
Filename: "{sys}\taskkill.exe"; Parameters: "/IM rkey-settings.exe /F"; Flags: runhidden; RunOnceId: "killwindow"

[Code]
const
  OldUninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppIdGuid}_is1';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ServiceKey = 'SYSTEM\CurrentControlSet\Services\rKey';

var
  StartMode: String;      // how rKey started before setup: off, on, elevated, service, service-elevated
  StoppedService: Boolean;
  WasUpdate: Boolean;     // rKey was installed before (per user, or here)
  Finished: Boolean;

function HasWinHotKey: Boolean;
begin
  Result := RegKeyExists(HKCU, 'Software\Brian Mathis\WinHotKey\Default');
end;

function ServiceInstalled: Boolean;
begin
  Result := RegKeyExists(HKLM, ServiceKey);
end;

// The same checks as rkey.exe's `startup status` (win/startup.rs).
function CurrentStartMode: String;
var
  ImagePath: String;
  Rc: Integer;
begin
  if ServiceInstalled then
  begin
    Result := 'service';
    if RegQueryStringValue(HKLM, ServiceKey, 'ImagePath', ImagePath) and (Pos('--elevated', ImagePath) > 0) then
      Result := 'service-elevated';
  end
  else if Exec(ExpandConstant('{sys}\schtasks.exe'), '/Query /TN "rKey\rKey"', '', SW_HIDE, ewWaitUntilTerminated, Rc) and (Rc = 0) then
    Result := 'elevated'
  else if RegValueExists(HKCU, RunKey, 'rKey') then
    Result := 'on'
  else
    Result := 'off';
end;

function InitializeSetup: Boolean;
begin
  StartMode := CurrentStartMode;
  WasUpdate := RegKeyExists(HKCU, OldUninstallKey) or RegKeyExists(HKLM, OldUninstallKey);
  Result := True;
end;

// rKey was installed before: per user (0.1.5 and earlier) or here. An update
// keeps however rKey started, including not at all.
function IsUpdate: Boolean;
begin
  Result := WasUpdate;
end;

// Removes the files of a per-user install (0.1.5 and earlier) from Dir. Only
// rKey's own files: a config.toml someone put there (portable mode) stays.
procedure RemoveOldProgramFiles(Dir: String);
begin
  DeleteFile(Dir + '\rkey.exe');
  DeleteFile(Dir + '\rkey.exe.old');
  DeleteFile(Dir + '\rkey-settings.exe');
  DeleteFile(Dir + '\LICENSE');
  DeleteFile(Dir + '\README.md');
  DeleteFile(Dir + '\updating');
  DeleteFile(Dir + '\unins000.exe');
  DeleteFile(Dir + '\unins000.dat');
  RemoveDir(Dir);
end;

// Before replacing files: stop the rKey service (it runs from rkey.exe), every
// running rkey.exe and the window, then move an old per-user install out.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Rc: Integer;
  OldDir: String;
begin
  Result := '';
  if ServiceInstalled then
  begin
    WizardForm.StatusLabel.Caption := 'Stopping the rKey service...';
    StoppedService := Exec(ExpandConstant('{sys}\net.exe'), 'stop rKey', '', SW_HIDE, ewWaitUntilTerminated, Rc) and (Rc = 0);
  end;
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM rkey-settings.exe /F', '', SW_HIDE, ewWaitUntilTerminated, Rc);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM rkey.exe /F', '', SW_HIDE, ewWaitUntilTerminated, Rc);
  Sleep(500);

  if RegQueryStringValue(HKCU, OldUninstallKey, 'Inno Setup: App Path', OldDir) and
     (CompareText(RemoveBackslashUnlessRoot(OldDir), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) <> 0) then
  begin
    WizardForm.StatusLabel.Caption := 'Moving rKey to ' + ExpandConstant('{app}') + '...';
    RemoveOldProgramFiles(RemoveBackslashUnlessRoot(OldDir));
    DeleteFile(ExpandConstant('{userprograms}\rKey.lnk'));
    RegDeleteKeyIncludingSubkeys(HKCU, OldUninstallKey);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Rc: Integer;
  Mode: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  Finished := True;
  Mode := StartMode;
  if (Mode = 'off') and not WasUpdate and WizardIsTaskSelected('startup') then
    Mode := 'on';
  // Point the startup entry (or task, or service) at this rkey.exe. For the
  // service this also starts it, and it starts rKey for you.
  // The sign-in entry is in your own registry, so that one is written as you.
  WizardForm.StatusLabel.Caption := 'Setting up how rKey starts...';
  if Mode = 'on' then
    ExecAsOriginalUser(ExpandConstant('{app}\rkey.exe'), 'startup apply on', '', SW_HIDE, ewWaitUntilTerminated, Rc)
  else if Mode <> 'off' then
    Exec(ExpandConstant('{app}\rkey.exe'), 'startup apply ' + Mode, '', SW_HIDE, ewWaitUntilTerminated, Rc);
  // Start the hotkeys now, the way they'd start at sign-in.
  if Mode = 'elevated' then
    Exec(ExpandConstant('{sys}\schtasks.exe'), '/Run /TN "rKey\rKey"', '', SW_HIDE, ewWaitUntilTerminated, Rc)
  else if (Mode <> 'service') and (Mode <> 'service-elevated') then
    ExecAsOriginalUser(ExpandConstant('{app}\rkey.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Rc);
end;

// If setup stopped before installing, start the service it stopped again.
procedure DeinitializeSetup;
var
  Rc: Integer;
begin
  if StoppedService and not Finished then
    Exec(ExpandConstant('{sys}\net.exe'), 'start rKey', '', SW_HIDE, ewWaitUntilTerminated, Rc);
end;
