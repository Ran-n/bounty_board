; Authors: Ran# <ran.hash@proton.me>
;
; The Windows installer (Inno Setup 6), compiled by `bounty-board-package build` (crates/tools/release,
; src/package/inno.rs), which passes AppVersion, AppNumericVersion (Windows' version fields take numbers only),
; AppBinary (the release build's bounty-board.exe), IconFile, OutputName (bounty-board-asset-name --setup's
; name) and the output folder.
;
; It installs for all users, into C:\Program Files with administrator rights, unless the dialog (or /CURRENTUSER) says
; only for this one, into %LOCALAPPDATA%\Programs. An update keeps the mode the copy has: an installed
; copy runs the new version's setup silently as it closes (platform/windows, update/setup.rs, and [Code] below:
; /WAITFORAPP, /WAITPID, /NOTE, /REOPEN); 1.0.0's updater replaced {app}\app\bounty-board.exe, and a 0.x copy's update
; replaced the whole {app}\app folder. That is why the app goes one level below the uninstaller,
; which must outlive such a swap, and why installing and uninstalling delete that folder whole instead of the
; list of files this installer put there.
;
; AppId is the 0.x installer's: this one upgrades a 0.x install in place and keeps its entry under Installed
; apps. AppId, AppMutex and the app subfolder are also in crates/platform/windows/src/installed.rs, RunKey and
; RunValue in autostart.rs, AppUserModelId in crates/model/core/src/identity.rs;
; crates/tools/release/tests/installer.rs holds them together. The tests compile this script with other values
; (AppName, AppId, AppMutex, RunKey, RunValue; a test's AppId brings a test AppUserModelId) so they never touch a
; real install, the real Run key or the real AppUserModelID's key.

; A build that names an AppId of its own (the tests) also gets an AppUserModelID of its own, unless it names one: its
; uninstall deletes that id's key, never the real app's.
#ifdef AppId
  #ifndef AppUserModelId
    #define AppUserModelId "com.breren.BountyBoard.test"
  #endif
#endif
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
  #error AppVersion is not set: build with bounty-board-package build
#endif
#ifndef AppNumericVersion
  #error AppNumericVersion is not set: build with bounty-board-package build
#endif
#ifndef AppBinary
  #error AppBinary is not set: build with bounty-board-package build
#endif
#ifndef IconFile
  #error IconFile is not set: build with bounty-board-package build
#endif
#ifndef OutputName
  #error OutputName is not set: build with bounty-board-package build
#endif
#define AppExe "bounty-board.exe"
#define AppSubfolder "app"
#ifndef AppUserModelId
  #define AppUserModelId "com.breren.BountyBoard"
#endif
#ifndef AppUserModelIdRoot
  #define AppUserModelIdRoot "Software\Classes\AppUserModelId"
#endif
#define AppUserModelIdKey AppUserModelIdRoot + "\" + AppUserModelId
#define AppUrl "https://github.com/Ran-n/bounty_board"
#ifndef RunKey
  #define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#endif
#ifndef RunValue
  #define RunValue "BountyBoard"
#endif

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Breren
AppPublisherURL=https://breren.com
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
AppCopyright=Copyright (C) 2026 Ran#
AppMutex={#AppMutex}
VersionInfoVersion={#AppNumericVersion}
VersionInfoProductName={#AppName}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoDescription={#AppName} Setup
; "dialog" has to stay: without it Setup ignores UsePreviousPrivileges, and a copy installed for one user that updates
; itself would leave a second one, for all users, beside it.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousPrivileges=yes
DefaultDirName={autopf}\{#AppName}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 10 1809: the oldest Windows every Breren app ships for
MinVersion=10.0.17763
LicenseFile=..\LICENSE
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#AppSubfolder}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
ShowLanguageDialog=auto
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename={#OutputName}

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
; a clean folder for every install: a file an older version had and this one doesn't must not stay (a 0.x
; install's Python and Flet files, the program an update moved aside)
Type: filesandordirs; Name: "{app}\{#AppSubfolder}"
Type: filesandordirs; Name: "{app}\{#AppSubfolder}.previous"

[Files]
Source: "{#AppBinary}"; DestDir: "{app}\{#AppSubfolder}"; DestName: "{#AppExe}"; Flags: ignoreversion

[Icons]
; The AppUserModelID on the Start menu entry is the one the app's window and toasts carry: Windows groups them
; under this entry and shows toasts in its name.
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"; AppUserModelID: "{#AppUserModelId}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"; AppUserModelID: "{#AppUserModelId}"; Tasks: desktopicon

[Run]
; runasoriginaluser: the app must not inherit the administrator rights of an install for all users
Filename: "{app}\{#AppSubfolder}\{#AppExe}"; WorkingDir: "{app}\{#AppSubfolder}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallDelete]
; after an update from inside the app these are no longer the files this installer listed
Type: filesandordirs; Name: "{app}\{#AppSubfolder}"
Type: filesandordirs; Name: "{app}\{#AppSubfolder}.previous"
; an update for all users ran from the first and logged to the second (platform/windows, update/all_users.rs)
Type: files; Name: "{app}\bounty-board-setup.exe"
Type: files; Name: "{app}\setup.log"

[Code]
{ An update from inside the app (platform/windows, update/setup.rs) starts this setup as the app closes, with four
  parameters of its own: /WAITFORAPP=<seconds> waits that long for the closing copy's running mark to go (AppMutex is
  checked only after InitializeSetup, and a silent setup that finds it stops at once), then stops before changing
  anything, leaving the copy running and the note there; /NOTE=<file> names the note the app wrote, deleted only once
  the install has finished, so the next start can tell a setup that stopped part-way; /REOPEN=1 opens the app again
  (/REOPEN=tray in the tray) when the setup ends, finished or not, unless the copy never closed. /WAITPID=<id> also
  waits, in the same time, for the closing process itself, which lets its mark go a moment before it ends. An update for
  all users has no /NOTE, since with administrator rights it touches nothing in the user's folders, and no /REOPEN: the
  app leaves a process of the user's own to open it again. A setup run by hand has none of them. }
var
  AppStillRunning, WrongMode, Finished: Boolean;
  { Where an update run keeps the old program until the install has finished; empty when it moved none. }
  KeptOld: String;
  { The copies of its shortcuts kept meanwhile. }
  KeptLinks: String;

const
  SYNCHRONIZE = $00100000;

function OpenProcess(Access: Cardinal; Inherit: BOOL; Id: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Milliseconds: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

{ Whether process Id has ended within Milliseconds (one that can't be opened has). }
function ProcessEnded(Id: Cardinal; Milliseconds: Cardinal): Boolean;
var
  Process: THandle;
begin
  Result := True;
  if Id = 0 then
    exit;
  Process := OpenProcess(SYNCHRONIZE, False, Id);
  if Process = 0 then
    exit;
  Result := WaitForSingleObject(Process, Milliseconds) = 0;
  CloseHandle(Process);
end;

function InitializeSetup(): Boolean;
var
  Waits, Tries: Integer;
  Id: Cardinal;
begin
  Result := True;
  Waits := StrToIntDef(ExpandConstant('{param:WAITFORAPP|0}'), 0) * 4;
  Tries := 0;
  while (Tries < Waits) and CheckForMutexes('{#AppMutex}') do
  begin
    Sleep(250);
    Tries := Tries + 1;
  end;
  Id := StrToIntDef(ExpandConstant('{param:WAITPID|0}'), 0);
  if (Waits > 0) and (CheckForMutexes('{#AppMutex}')
      or not ProcessEnded(Id, (Waits - Tries) * 250 + 1000)) then
  begin
    Log('the closing copy is still running: stopping before changing anything');
    AppStillRunning := True;
    Result := False;
  end
  { Only the update of a copy for one user gives a note. A 1.1 copy doesn't say its mode, and where the PC has a copy for
    all users too Setup picks that one: it would move that install into this user's folder. The note stays, so the
    copy opened again tells of it. }
  else if IsAdminInstallMode and (ExpandConstant('{param:NOTE|}') <> '') then
  begin
    Log('the update of a copy for one user, on a PC with one for all users: stopping before changing anything');
    WrongMode := True;
    Result := False;
  end;
end;

function InstalledProgram: String;
begin
  Result := ExpandConstant('{app}\{#AppSubfolder}\{#AppExe}');
end;

{ The shortcuts, copied out (Keep) or put back where the rollback deleted them: Inno Setup replaces them before its last
  steps, and a failure in one of those takes them along. }
procedure CopyLinks(Keep: Boolean);
var
  Links: array[0..1] of String;
  Kept: String;
  I: Integer;
begin
  Links[0] := ExpandConstant('{autoprograms}\{#AppName}.lnk');
  Links[1] := ExpandConstant('{autodesktop}\{#AppName}.lnk');
  for I := 0 to 1 do
  begin
    Kept := KeptLinks + IntToStr(I) + '.lnk';
    if Keep and FileExists(Links[I]) then
      CopyFile(Links[I], Kept, False);
    if not Keep and FileExists(Kept) and not FileExists(Links[I]) then
      if CopyFile(Kept, Links[I], False) then
        Log('put back the shortcut ' + Links[I])
      else
        Log('could not put back the shortcut ' + Links[I]);
  end;
end;

function UninstallEntry: String;
begin
  Result := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + ExpandConstant('{#AppId}') + '_is1';
end;

{ Its entry under Installed apps, saved to a file (Keep) or put back where the rollback deleted it: Inno Setup writes it
  anew before it saves the uninstaller's own record, and a failure there takes the entry along. Without it the copy
  would count as a portable one. }
procedure CopyRecord(Keep: Boolean);
var
  Key, Root, Kept, Told: String;
  Code: Integer;
begin
  Key := UninstallEntry;
  Root := 'HKCU';
  if IsAdminInstallMode then
    Root := 'HKLM';
  Kept := ExpandConstant('{tmp}\kept-record.reg');
  if Keep then
    Told := 'export "' + Root + '\' + Key + '" "' + Kept + '" /y'
  else
    Told := 'import "' + Kept + '"';
  if Keep <> RegKeyExists(HKA, Key) then
    exit;
  if not Keep and not FileExists(Kept) then
    exit;
  if Exec(ExpandConstant('{sys}\reg.exe'), Told, '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0) then
    Log('the entry under Installed apps: reg ' + Told)
  else
    Log('could not keep or put back the entry under Installed apps: reg ' + Told);
end;

{ On an update run: the old program moved aside first, so a process of it that is still ending (a page or sign-in
  window of the copy that closed) can't stop the install. Windows lets a running program be renamed. It waits beside
  the uninstaller, outside the app folder that InstallDelete empties, because Inno Setup's rollback doesn't bring back
  what InstallDelete took: a setup that stops part-way puts it back (PutOldBack). One that can't be moved stops the setup
  before it changes anything. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Old, Aside: String;
begin
  Result := '';
  if ExpandConstant('{param:WAITFORAPP|0}') = '0' then
    exit;
  Old := InstalledProgram;
  Aside := ExpandConstant('{app}\{#AppExe}.previous');
  if not FileExists(Old) then
    exit;
  if FileExists(Aside) then
    DeleteFile(Aside);
  if RenameFile(Old, Aside) then
  begin
    KeptOld := Aside;
    KeptLinks := ExpandConstant('{tmp}\kept-');
    CopyLinks(True);
    CopyRecord(True);
    Log('moved the old program aside to ' + Aside);
  end
  else
    Result := 'could not move the old program aside to ' + Aside + ': nothing was changed';
end;

{ An update run that didn't finish: the old program back in its place, over whatever the setup left there. }
procedure PutOldBack;
var
  Old: String;
begin
  if (KeptOld = '') or Finished then
    exit;
  CopyLinks(False);
  CopyRecord(False);
  Old := InstalledProgram;
  ForceDirectories(ExtractFileDir(Old));
  if FileExists(Old) then
    DeleteFile(Old);
  if RenameFile(KeptOld, Old) then
    Log('the install did not finish: put the old program back in ' + Old)
  else
    Log('the install did not finish, and the old program could not be put back from ' + KeptOld);
end;

{ Once the install has finished. A process of the old program that is still ending holds the file: the new version
  deletes it at its start (platform/windows, update/installer.rs, leftovers), or Windows at its next one when only an
  administrator can. }
procedure DeleteOld;
begin
  Finished := True;
  if KeptOld <> '' then
    if not DeleteFile(KeptOld) then
    begin
      Log('the old program is still in use: deleted later: ' + KeptOld);
      if IsAdminInstallMode then
        RestartReplace(KeptOld, '');
    end;
end;

procedure DeleteNote;
var
  Note: String;
begin
  Note := ExpandConstant('{param:NOTE|}');
  if (Note <> '') and FileExists(Note) then
    if DeleteFile(Note) then
      Log('the install finished: deleted the note ' + Note)
    else
      Log('could not delete the note ' + Note);
end;

procedure DeinitializeSetup();
var
  Code: Integer;
  App, How, Told: String;
begin
  PutOldBack;
  How := ExpandConstant('{param:REOPEN|0}');
  if ((How <> '1') and (How <> 'tray')) or AppStillRunning then
    exit;
  Told := '';
  if How = 'tray' then
    Told := '--minimized';
  try
    { The install folder isn't known yet when the setup stopped at once. }
    if WrongMode then
      App := AddBackslash(ExpandConstant('{param:DIR|}')) + '{#AppSubfolder}\{#AppExe}'
    else
      App := InstalledProgram;
  except
    Log('no install folder to reopen the app from: ' + GetExceptionMessage);
    exit;
  end;
  { Never with administrator rights, which only the wrong mode has here. }
  if ExecAsOriginalUser(App, Told, ExtractFileDir(App), SW_SHOWNORMAL, ewNoWait, Code) then
    Log('reopened ' + App + ' ' + Told)
  else
    Log('could not reopen ' + App + ' ' + Told + ': ' + SysErrorMessage(Code));
end;

{ Start at logon is the app's own Run value (platform/windows, autostart.rs). It belongs to this copy when it
  starts a program in this install's folder; one unzipped elsewhere keeps its own. It is each user's own, so removing a
  copy for all users takes only the value of the person who removes it. }
function StartsThisCopy(Command: String): Boolean;
begin
  Result := Pos(AnsiLowercase(ExpandConstant('{app}\')), AnsiLowercase(Command)) > 0;
end;

{ The version this setup installed, in a value only a setup writes (platform/windows, installed.rs, SETUP_VERSION): a
  copy whose program an older updater swapped runs its own version's setup once. }
procedure WriteSetupVersion;
begin
  if not RegWriteStringValue(HKA, UninstallEntry, 'BountyBoardSetup', '{#AppVersion}') then
    Log('could not record which version this setup installed');
end;

{ Windows keeps a file's old spelling when it is written over: a shortcut called otherwise only in case is renamed. }
procedure RenewSpelling(Link: String);
var
  Found: TFindRec;
  Old: String;
begin
  if not FindFirst(Link, Found) then
    exit;
  Old := Found.Name;
  FindClose(Found);
  if Old <> ExtractFileName(Link) then
    if RenameFile(ExtractFilePath(Link) + Old, Link) then
      Log('renamed the shortcut ' + Old + ' to ' + ExtractFileName(Link))
    else
      Log('could not rename the shortcut ' + Old);
end;

{ A 0.x install's value starts its pythonw.exe, which this install deletes: it now starts the app itself, hidden in
  the tray, as the app writes it (autostart.rs, launch_command). Without this, start at logon would start nothing
  until the app's next start rewrote it. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  Command: String;
begin
  if CurStep = ssDone then
  begin
    DeleteOld;
    DeleteNote;
  end;
  if CurStep = ssPostInstall then
  begin
    WriteSetupVersion;
    RenewSpelling(ExpandConstant('{autoprograms}\{#AppName}.lnk'));
    RenewSpelling(ExpandConstant('{autodesktop}\{#AppName}.lnk'));
    if RegQueryStringValue(HKCU, '{#RunKey}', '{#RunValue}', Command) then
      if StartsThisCopy(Command) and (Pos('\pythonw.exe"', Lowercase(Command)) > 0) then
        if not RegWriteStringValue(HKCU, '{#RunKey}', '{#RunValue}',
            '"' + ExpandConstant('{app}\{#AppSubfolder}\{#AppExe}') + '" --minimized') then
          Log('could not carry the 0.x start-at-logon value over');
  end;
end;

{ It goes with the app, but only when it starts this copy. The user's data folder is never touched. }
procedure DeleteStartAtLogon;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, '{#RunKey}', '{#RunValue}', Command) then
    if StartsThisCopy(Command) then
      if not RegDeleteValue(HKCU, '{#RunKey}', '{#RunValue}') then
        Log('could not delete the start-at-logon value');
end;

{ Each start of the app registers its AppUserModelID for its toasts (crates/app/bounty-board, start/app_id.rs, under
  HKCU\Software\Classes\AppUserModelId): it goes with the app. A portable copy still on the PC writes it again at its
  next start. }
procedure DeleteAppUserModelId;
begin
  if RegKeyExists(HKCU, '{#AppUserModelIdKey}') then
    if not RegDeleteKeyIncludingSubkeys(HKCU, '{#AppUserModelIdKey}') then
      Log('could not delete the AppUserModelID key');
end;

{ What an update kept that no start of the new version has deleted yet. }
procedure DeleteKeptProgram;
var
  Kept: String;
begin
  Kept := ExpandConstant('{app}\{#AppExe}.previous');
  if FileExists(Kept) then
    if not DeleteFile(Kept) then
      Log('could not delete ' + Kept);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    DeleteKeptProgram;
    DeleteStartAtLogon;
    DeleteAppUserModelId;
  end;
end;
