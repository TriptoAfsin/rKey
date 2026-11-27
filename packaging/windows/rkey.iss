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
Filename: "{app}\rkey.exe"; Parameters: "import winhotkey --quiet"; Tasks: import; Flags: runhidden
Filename: "{app}\rkey.exe"; Parameters: "startup enable"; Tasks: startup; Flags: runhidden
Filename: "{app}\rkey.exe"; Description: "Start rKey now"; Flags: nowait postinstall
Filename: "{app}\rkey-settings.exe"; Description: "Open rKey settings"; Flags: nowait postinstall unchecked

[UninstallRun]
Filename: "{app}\rkey.exe"; Parameters: "startup disable"; Flags: runhidden; RunOnceId: "startup"
Filename: "taskkill.exe"; Parameters: "/IM rkey.exe /F"; Flags: runhidden; RunOnceId: "kill"

[Code]
function HasWinHotKey: Boolean;
begin
  Result := RegKeyExists(HKCU, 'Software\Brian Mathis\WinHotKey\Default');
end;
