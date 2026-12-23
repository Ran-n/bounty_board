; Authors: Ran# <ran.hash@proton.me>
;
; The Windows installer (Inno Setup 6), compiled by scripts/build_windows.py, which passes
; AppVersion, BuildDir (the Flet build folder), Launcher (the pythonw.exe shipped beside the
; executable), IconFile and the output folder.
;
; It installs for the current user only, with no administrator rights, so the app can update
; itself: an update from inside the app replaces the whole {app}\app folder
; (adapters/windows/update_install.py). That is why the app's files go one level below the
; uninstaller, which must outlive that swap, and why uninstalling deletes the folder whole
; instead of the list of files this installer put there.
;
; AppId, AppMutex and the app subfolder are also in src/bounty_board/adapters/windows/installed.py,
; and RunValue in adapters/windows/autostart.py; tests/test_installer.py holds them together.
; The tests compile this script with other values so they never touch a real install.
;
; This is the 0.19 script unchanged (the paths above are the 0.x Python app's, on branch python), kept beside the 1.0
; one (bounty-board.iss, the Rust app's) for crates/tools/release/tests/installer.rs, which compiles it around a
; stand-in 0.x build and upgrades an install of it in place.

#ifndef AppName
  #define AppName "Bounty Board"
#endif
#ifndef AppId
  #define AppId "{{63188584-314C-4F03-89E1-750595EFA7AE}"
#endif
#ifndef AppMutex
  #define AppMutex "BountyBoard.Running"
#endif
#ifndef AppVersion
  #error AppVersion is not set: build with scripts/build_windows.py
#endif
#ifndef BuildDir
  #error BuildDir is not set: build with scripts/build_windows.py
#endif
#ifndef Launcher
  #error Launcher is not set: build with scripts/build_windows.py
#endif
#ifndef IconFile
  #error IconFile is not set: build with scripts/build_windows.py
#endif
#define AppExe "bounty-board.exe"
#define AppSubfolder "app"
#define AppUrl "https://github.com/Ran-n/bounty_board"
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#ifndef RunValue
  #define RunValue "BountyBoard"
#endif

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Ran#
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
AppCopyright=Copyright (C) 2026 Ran#
AppMutex={#AppMutex}
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile=..\LICENSE
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#AppSubfolder}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
ShowLanguageDialog=auto
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=bounty-board-{#AppVersion}-windows-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "gl"; MessagesFile: "Galician.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; a clean folder for every install: a file an older version had and this one doesn't must not stay
Type: filesandordirs; Name: "{app}\{#AppSubfolder}"
Type: filesandordirs; Name: "{app}\{#AppSubfolder}.previous"

[Files]
Source: "{#BuildDir}\*"; DestDir: "{app}\{#AppSubfolder}"; Flags: recursesubdirs createallsubdirs ignoreversion
Source: "{#Launcher}"; DestDir: "{app}\{#AppSubfolder}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; after an update from inside the app these are no longer the files this installer listed
Type: filesandordirs; Name: "{app}\{#AppSubfolder}"
Type: filesandordirs; Name: "{app}\{#AppSubfolder}.previous"

[Code]
{ Start at logon is the app's own Run value (adapters/windows/autostart.py). It goes with the app, but only
  when it starts this copy: one unzipped elsewhere keeps its own. The user's data folder is never touched. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, '{#RunKey}', '{#RunValue}', Command) then
      if Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Command)) > 0 then
        if not RegDeleteValue(HKCU, '{#RunKey}', '{#RunValue}') then
          Log('could not delete the start-at-logon value');
end;
