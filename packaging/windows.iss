; Inno Setup 6 — per-user installation, no administrator rights needed.
#ifndef AppVersion
  #error AppVersion must be provided with /DAppVersion=x.y.z
#endif
#define AppName "Lightweight Blue Iris Viewer"
#define AppExe "BlueIrisViewer.exe"
[Setup]
AppId=LightweightBlueIrisViewerMultiOS
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Lightweight Blue Iris Viewer MultiOS
AppPublisherURL=https://github.com/tphockenberry/lightweight-blueiris-viewer-multios
AppSupportURL=https://github.com/tphockenberry/lightweight-blueiris-viewer-multios/issues
AppUpdatesURL=https://github.com/tphockenberry/lightweight-blueiris-viewer-multios/releases
DefaultDirName={localappdata}\Programs\BlueIrisViewer
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=generated\blueirisviewer.ico
OutputDir=..\release-assets
OutputBaseFilename=BlueIrisViewer-{#AppVersion}-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
LicenseFile=..\LICENSE

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

; Remove the previous PyInstaller runtime only, not user settings or vault entries.
[InstallDelete]
Type: filesandordirs; Name: "{app}\_internal"

[Files]
Source: "..\dist\BlueIrisViewer\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Value: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'LightweightBlueIrisViewer', Value) then
      if CompareText(Value, '"' + ExpandConstant('{app}\BlueIrisViewer.exe') + '"') = 0 then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'LightweightBlueIrisViewer');
  end;
end;
