; GRAIN for Windows as an installer: for the current user alone, with no
; administrator, a Start menu entry, grain:// project links opening the editor, and an
; uninstaller (Settings > Apps, or unins000.exe). Not signed. The Start menu entry, the
; links and Settings > Apps show the icon grain.exe carries; the installer has it too.
;
; scripts/package-grain-windows.ps1 compiles it with Inno Setup's ISCC from the folder it
; packed, the same files as the zip:
;
;   ISCC /DSource=<packed folder> /DVersion=<version> /DOutputDir=<folder> /DOutputName=<name> grain.iss
;
; scripts/check-grain-windows-installer.ps1 installs it, checks each of these, and
; uninstalls it. /DWithoutLinks makes one that registers no grain://, which that check has
; to fail (package.yml).

#ifndef Source
  #error Pass /DSource=<the packed folder>
#endif
#ifndef Version
  #error Pass /DVersion=<the version>
#endif
#ifndef OutputDir
  #define OutputDir "."
#endif
#ifndef OutputName
  #define OutputName "GRAIN-" + Version + "-windows-x64-setup"
#endif

[Setup]
; One id for every version, so a newer installer replaces an older install.
AppId={{2226F529-6D3C-47F0-9585-839485B795C2}
AppName=GRAIN
AppVersion={#Version}
AppVerName=GRAIN {#Version}
AppPublisher=GRAIN
AppPublisherURL=https://github.com/imjunseong958-droid/industrial-grain
AppSupportURL=https://github.com/imjunseong958-droid/industrial-grain/issues
AppUpdatesURL=https://github.com/imjunseong958-droid/industrial-grain/releases
; For this user only: %LOCALAPPDATA%\Programs, the user's Start menu, and HKCU.
PrivilegesRequired=lowest
DefaultDirName={autopf}\GRAIN
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
UninstallDisplayName=GRAIN
UninstallDisplayIcon={app}\grain.exe
; The installer's own icon: Kerf's, the one grain.exe carries (tools/grain-icon makes
; it from apps/grain/assets/icon/industrial-grain.svg). Relative to this file.
SetupIconFile=..\..\assets\icon\industrial-grain.ico
; Tells Explorer the grain: scheme changed.
ChangesAssociations=yes
; An open editor is closed before its files are replaced or removed.
CloseApplications=yes
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\GRAIN"; Filename: "{app}\grain.exe"; WorkingDir: "{app}"; Comment: "Edit video by asking"

#ifndef WithoutLinks
[Registry]
; grain://<project>/rev<N>[@TC] opens the editor with the link as its argument.
; HKA is HKCU in a per-user install.
Root: HKA; Subkey: "Software\Classes\grain"; ValueType: string; ValueName: ""; ValueData: "URL:GRAIN link"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\grain"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\grain\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\grain.exe"",0"
Root: HKA; Subkey: "Software\Classes\grain\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\grain.exe"" ""%1"""
#endif

[Run]
Filename: "{app}\grain.exe"; Description: "Open GRAIN"; Flags: nowait postinstall skipifsilent
