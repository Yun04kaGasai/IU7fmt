#ifndef AppVersion
  #error AppVersion must be supplied (for example /DAppVersion=0.1.0).
#endif
#ifndef BinaryPath
  #error BinaryPath must point to a Windows iu7fmt.exe.
#endif
#ifndef OutputDirectory
  #define OutputDirectory "dist"
#endif
#ifndef TargetArch
  #define TargetArch "x64"
#endif
#if TargetArch == "x64"
  #define AllowedArch "x64compatible"
#elif TargetArch == "arm64"
  #define AllowedArch "arm64"
#else
  #error TargetArch must be x64 or arm64.
#endif

[Setup]
AppId={{F18FDD15-CA4F-46E4-B443-DD8439AE69D3}
AppName=IU7fmt
AppVersion={#AppVersion}
AppVerName=IU7fmt {#AppVersion}
AppPublisher=IU7fmt contributors
DefaultDirName={localappdata}\Programs\IU7fmt
DefaultGroupName=IU7fmt
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#AllowedArch}
ArchitecturesInstallIn64BitMode={#AllowedArch}
MinVersion=10.0
ChangesEnvironment=yes
LicenseFile=..\..\LICENSE
InfoBeforeFile=prerequisites.txt
OutputDir={#OutputDirectory}
OutputBaseFilename=iu7fmt-{#AppVersion}-windows-{#TargetArch}-setup
SetupLogging=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=IU7fmt
UninstallDisplayIcon={app}\iu7fmt.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"; InfoBeforeFile: "prerequisites.ru.txt"

[CustomMessages]
english.PathTask=Add IU7fmt to the current user's PATH
russian.PathTask=Добавить IU7fmt в PATH текущего пользователя
english.CliGroup=Command-line integration:
russian.CliGroup=Интеграция с командной строкой:
english.OpenGuide=View the LLVM and CodeChecker setup guide
russian.OpenGuide=Открыть руководство по установке LLVM и CodeChecker
english.GuideFile=prerequisites.txt
russian.GuideFile=prerequisites.ru.txt
english.GuideName=Installation guide
russian.GuideName=Руководство по установке
english.ReadmeName=Readme
russian.ReadmeName=Документация
english.CommandPrompt=IU7fmt command prompt
russian.CommandPrompt=Командная строка IU7fmt
english.UninstallName=Uninstall IU7fmt
russian.UninstallName=Удалить IU7fmt

[Tasks]
Name: "addtopath"; Description: "{cm:PathTask}"; GroupDescription: "{cm:CliGroup}"

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "iu7fmt.exe"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.ru.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.en.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.zh-CN.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\assets\bmstu-logo-card.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\..\assets\it7-logo.svg"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\setup-checker.py"; DestDir: "{app}"; Flags: ignoreversion
Source: "prerequisites.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "prerequisites.ru.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{cm:GuideName}"; Filename: "{app}\{cm:GuideFile}"
Name: "{group}\{cm:ReadmeName}"; Filename: "{app}\README.md"
Name: "{group}\{cm:CommandPrompt}"; Filename: "{cmd}"; Parameters: "/K """"{app}\iu7fmt.exe"" --help"""; WorkingDir: "{userdocs}"
Name: "{group}\{cm:UninstallName}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{cm:GuideFile}"; Description: "{cm:OpenGuide}"; Flags: postinstall shellexec skipifsilent unchecked

[Code]
const
  EnvKey = 'Environment';
  StateKey = 'Software\IU7fmt';
  PathMarker = 'InstallerPathEntry';

{ Matching trims only for comparison; original PATH bytes of other entries are
  retained. Case and trailing directory separators are immaterial on Windows. }
function NormalizePathSegment(Value: String): String;
begin
  Value := Trim(Value);
  if Length(Value) >= 2 then
    if (Value[1] = '"') and (Value[Length(Value)] = '"') then
      Value := Copy(Value, 2, Length(Value) - 2);
  StringChange(Value, '/', '\');
  while Length(Value) > 3 do
  begin
    if Value[Length(Value)] <> '\' then Break;
    Delete(Value, Length(Value), 1);
  end;
  Result := Lowercase(Value);
end;

{ Find the last matching PATH entry. Keeping offsets instead of round-tripping
  through a string list preserves quotes, empty items and original spelling. }
function FindPathSegment(const Value, Entry: String; var First, Last: Integer): Boolean;
var
  I, SegmentStart: Integer;
  Target, Segment: String;
begin
  Target := NormalizePathSegment(Entry);
  Result := False;
  First := 0;
  Last := 0;
  if Target = '' then Exit;
  SegmentStart := 1;
  for I := 1 to Length(Value) + 1 do
  begin
    if I = Length(Value) + 1 then
      Segment := Copy(Value, SegmentStart, I - SegmentStart)
    else if Value[I] = ';' then
      Segment := Copy(Value, SegmentStart, I - SegmentStart)
    else
      Continue;
    if NormalizePathSegment(Segment) = Target then
    begin
      First := SegmentStart;
      Last := I - 1;
      Result := True;
    end;
    SegmentStart := I + 1;
  end;
end;

{ Remove just one entry that our installer previously appended; never remove a
  pre-existing user entry or the entire PATH. }
function RemovePathSegment(const Value, Entry: String): String;
var
  First, Last: Integer;
begin
  Result := Value;
  if not FindPathSegment(Value, Entry, First, Last) then Exit;
  if First > 1 then
    First := First - 1
  else if Last < Length(Value) then
    Last := Last + 1;
  Delete(Result, First, Last - First + 1);
end;

function ReadUserPath(var Value: String): Boolean;
begin
  Value := '';
  Result := RegQueryStringValue(HKCU, EnvKey, 'Path', Value);
  { A missing PATH is valid; failure to read an existing value is not. }
  if not Result then
    Result := not RegValueExists(HKCU, EnvKey, 'Path');
end;

function WriteUserPath(const Value: String): Boolean;
begin
  { RegWriteStringValue preserves an existing REG_EXPAND_SZ value, so
    variables such as %USERPROFILE% retain their original semantics. }
  Result := RegWriteStringValue(HKCU, EnvKey, 'Path', Value);
end;

procedure WarnPath(const MessageText: String);
begin
  Log(MessageText);
  if not WizardSilent then
    MsgBox(MessageText, mbInformation, MB_OK);
end;

procedure AddManagedPath;
var
  OldValue, NewValue, PreviousEntry, InstallEntry: String;
  First, Last: Integer;
  PreviousOwned, Added: Boolean;
begin
  InstallEntry := ExpandConstant('{app}');
  if Pos(';', InstallEntry) > 0 then
  begin
    WarnPath('The installation path contains a semicolon. Add IU7fmt to PATH manually.');
    Exit;
  end;
  if not ReadUserPath(OldValue) then
  begin
    WarnPath('The user PATH could not be read. Add IU7fmt to PATH manually.');
    Exit;
  end;
  NewValue := OldValue;
  PreviousOwned := RegQueryStringValue(HKCU, StateKey, PathMarker, PreviousEntry);
  { An upgrade might have chosen a different installation directory. }
  if PreviousOwned and (NormalizePathSegment(PreviousEntry) <> NormalizePathSegment(InstallEntry)) then
    NewValue := RemovePathSegment(NewValue, PreviousEntry);

  Added := not FindPathSegment(NewValue, InstallEntry, First, Last);
  if Added then
  begin
    if NewValue <> '' then NewValue := NewValue + ';';
    NewValue := NewValue + InstallEntry;
  end;
  if Length(NewValue) >= 32767 then
  begin
    WarnPath('PATH is too long to add another entry safely. Add IU7fmt manually.');
    Exit;
  end;
  if (NewValue <> OldValue) and not WriteUserPath(NewValue) then
  begin
    WarnPath('The user PATH could not be updated. Add IU7fmt manually.');
    Exit;
  end;

  if Added or (PreviousOwned and
     (NormalizePathSegment(PreviousEntry) = NormalizePathSegment(InstallEntry))) then
  begin
    if not RegWriteStringValue(HKCU, StateKey, PathMarker, InstallEntry) then
    begin
      { Don't claim ownership when marker creation failed. Restore the original
        string if it wasn't modified by anything else meanwhile. }
      if ReadUserPath(PreviousEntry) and (PreviousEntry = NewValue) then
        WriteUserPath(OldValue);
      WarnPath('Could not save PATH ownership. Add IU7fmt to PATH manually.');
    end;
  end
  else if PreviousOwned then
    RegDeleteValue(HKCU, StateKey, PathMarker);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddManagedPath;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Entry, OldValue, NewValue: String;
begin
  if CurUninstallStep <> usUninstall then Exit;
  if not RegQueryStringValue(HKCU, StateKey, PathMarker, Entry) then Exit;
  if not ReadUserPath(OldValue) then
  begin
    Log('Could not read the user PATH during uninstall.');
    Exit;
  end;
  NewValue := RemovePathSegment(OldValue, Entry);
  if (NewValue <> OldValue) and not WriteUserPath(NewValue) then
  begin
    Log('Could not remove the managed PATH entry during uninstall.');
    Exit;
  end;
  RegDeleteValue(HKCU, StateKey, PathMarker);
  RegDeleteKeyIfEmpty(HKCU, StateKey);
end;
