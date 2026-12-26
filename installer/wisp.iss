; Wisp Windows Inno Setup 6 Installer Script
; Parameters injected by xtask: /DAppVersion, /DTargetTriple, /DArchLabel, /DRepoRoot

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef TargetTriple
  #define TargetTriple "x86_64-pc-windows-msvc"
#endif
#ifndef ArchLabel
  #define ArchLabel "x64"
#endif
#ifndef RepoRoot
  #define RepoRoot ".."
#endif

[Setup]
AppId={{8E3F4C2A-9D17-4B6E-A205-7C1D9B5E3A42}
AppName=Wisp
AppVersion={#AppVersion}
AppPublisher=1gcat
AppPublisherURL=https://github.com/1gcat/Wisp
AppSupportURL=https://github.com/1gcat/Wisp/issues
AppUpdatesURL=https://github.com/1gcat/Wisp/releases
DefaultDirName={autopf}\Wisp
DefaultGroupName=Wisp
DisableProgramGroupPage=yes
LicenseFile={#RepoRoot}\LICENSE
SetupIconFile={#RepoRoot}\assets\icon.ico
UninstallDisplayIcon={app}\Wisp.exe
OutputDir={#RepoRoot}
OutputBaseFilename=Wisp-{#AppVersion}-windows-{#ArchLabel}-setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
#if ArchLabel == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Launch Wisp automatically when Windows starts (minimized to tray)"; GroupDescription: "Additional options:"; Flags: unchecked

[Files]
Source: "{#RepoRoot}\target\{#TargetTriple}\release\Wisp.exe"; DestDir: "{app}"; DestName: "Wisp.exe"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.zh-CN.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Wisp"; Filename: "{app}\Wisp.exe"
Name: "{autodesktop}\Wisp"; Filename: "{app}\Wisp.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Wisp"; ValueData: """{app}\Wisp.exe"" --minimized"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\Wisp.exe"; Description: "{cm:LaunchProgram,Wisp}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Wisp.exe"; Flags: nowait runasoriginaluser; Check: ShouldRelaunchAfterSilentUpdate

[Code]
function HasSwitch(SwitchName: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), SwitchName) = 0 then
    begin
      Result := True;
      exit;
    end;
  end;
end;

function GetSwitchValue(SwitchPrefix: String): String;
var
  I: Integer;
  Arg: String;
  PrefixLen: Integer;
begin
  Result := '';
  PrefixLen := Length(SwitchPrefix);
  for I := 1 to ParamCount do
  begin
    Arg := ParamStr(I);
    if (Length(Arg) > PrefixLen) and
       (CompareText(Copy(Arg, 1, PrefixLen), SwitchPrefix) = 0) then
    begin
      Result := Copy(Arg, PrefixLen + 1, MaxInt);
      exit;
    end;
  end;
end;

function ShouldRelaunchAfterSilentUpdate: Boolean;
begin
  Result := HasSwitch('/RELAUNCH');
end;

procedure WaitForHostExitByPid(HostPid: String);
var
  Pid: Integer;
  PidText: String;
  CmdExe: String;
  TasklistExe: String;
  ResultCode: Integer;
  Attempt: Integer;
begin
  Pid := StrToIntDef(Trim(HostPid), 0);
  if Pid <= 0 then
    exit;
  PidText := IntToStr(Pid);
  CmdExe := ExpandConstant('{cmd}');
  TasklistExe := ExpandConstant('{sys}\tasklist.exe');
  for Attempt := 1 to 20 do
  begin
    if (not Exec(CmdExe,
      '/C ""' + TasklistExe + '" /FI "PID eq ' + PidText + '" /NH | findstr /C:"' + PidText + '" >nul"',
      '', SW_HIDE, ewWaitUntilTerminated, ResultCode)) or (ResultCode <> 0) then
      break;
    Sleep(250);
  end;
end;

procedure StopRunningHost;
var
  TaskkillExe: String;
  ResultCode: Integer;
begin
  // Never pass /T: during auto-update, SetupLdr is spawned by Wisp.exe.
  TaskkillExe := ExpandConstant('{sys}\taskkill.exe');
  Exec(TaskkillExe, '/F /IM Wisp.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ReadyFile: String;
  HostPid: String;
begin
  ReadyFile := GetSwitchValue('/WISP_READY_FILE=');
  if ReadyFile <> '' then
  begin
    SaveStringToFile(ReadyFile, 'ready', False);
    HostPid := GetSwitchValue('/WISP_PID=');
    WaitForHostExitByPid(HostPid);
  end;
  StopRunningHost;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopRunningHost;
  Result := True;
end;
