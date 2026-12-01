; Per-user Windows installer for Dictator.
;
; Installs into %APPDATA%\dictator:
;   %APPDATA%\dictator\dictator.exe  (GUI application)
;   %APPDATA%\dictator\dictator.com  (console entry point on user PATH)
;   Start Menu\Programs\Dictator.lnk

#ifndef AppVersion
  #error Pass /DAppVersion=<version>
#endif
#ifndef Executable
  #error Pass /DExecutable=<path to dictator.exe>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif

[Setup]
AppId={{9F4C2A81-7D3B-4E95-B612-8A1E5C0F3D7A}
AppName=Dictator
AppVersion={#AppVersion}
AppVerName=Dictator {#AppVersion}
AppPublisher=Dictator
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
DefaultDirName={userappdata}\dictator
DisableDirPage=yes
UsePreviousAppDir=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableWelcomePage=yes
UninstallFilesDir={app}\uninstall
UninstallDisplayName=Dictator
UninstallDisplayIcon={app}\uninstall\dictator.ico
SetupIconFile=..\..\resources\windows\dictator.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#OutputDir}
OutputBaseFilename=dictator-setup-windows-x64
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes
MinVersion=10.0

[Files]
Source: "{#Executable}"; DestDir: "{app}"; DestName: "dictator.exe"; Flags: ignoreversion
#ifdef Console
Source: "{#Console}"; DestDir: "{app}\bin"; DestName: "dictator.com"; Flags: ignoreversion
#endif
Source: "..\..\resources\windows\dictator.ico"; DestDir: "{app}\uninstall"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Dictator"; Filename: "{app}\dictator.exe"; WorkingDir: "{app}"; Comment: "Dictator"

[Run]
Filename: "{app}\dictator.exe"; Description: "Open Dictator"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\bin"
Type: files; Name: "{app}\dictator.exe"

[Code]
procedure StopRunningDictator();
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -WindowStyle Hidden -Command "Get-Process dictator -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep -Milliseconds 400"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningDictator();
  Result := '';
end;

function NormalPath(Path: String): String;
begin
  Result := ';' + AnsiLowercase(Path) + ';';
  StringChangeEx(Result, '\;', ';', True);
end;

function PathHas(Path, Folder: String): Boolean;
begin
  Result := Pos(';' + AnsiLowercase(Folder) + ';', NormalPath(Path)) > 0;
end;

procedure AddBinToPath();
var
  Path, Bin: String;
begin
  Bin := ExpandConstant('{app}\bin');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then
    Path := '';
  if PathHas(Path, Bin) then
    exit;
  if (Path <> '') and (Copy(Path, Length(Path), 1) <> ';') then
    Path := Path + ';';
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Path + Bin);
end;

procedure RemoveBinFromPath();
var
  Path, Bin, Entry, Kept: String;
  At: Integer;
begin
  Bin := ExpandConstant('{app}\bin');
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Path) then
    exit;
  if not PathHas(Path, Bin) then
    exit;
  Path := Path + ';';
  Kept := '';
  while Path <> '' do
  begin
    At := Pos(';', Path);
    Entry := Copy(Path, 1, At - 1);
    Delete(Path, 1, At);
    if (Entry <> '') and not PathHas(Entry, Bin) then
    begin
      if Kept <> '' then
        Kept := Kept + ';';
      Kept := Kept + Entry;
    end;
  end;
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Kept);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
#ifdef Console
    AddBinToPath();
#endif
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    StopRunningDictator();
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Dictator');
    RemoveBinFromPath();
  end;
end;
