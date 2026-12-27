; SPDX-License-Identifier: GPL-3.0-only
; The installer: for the current user only, no administrator rights. Profiles
; in %APPDATA%\Screenry stay when the program is removed.
; Built by tools\Package.ps1, which passes /DVersion=...

[Setup]
AppId={{7C1B6E0A-52F4-4C57-9D2B-9E12A6C3F5B1}
AppName=Screenry
AppVersion={#Version}
AppPublisher=9Erza
AppPublisherURL=https://github.com/9Erza
DefaultDirName={localappdata}\Programs\Screenry
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\screenry.ico
UninstallDisplayIcon={app}\screenry.exe
OutputDir=..\dist
OutputBaseFilename=screenry-{#Version}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Ask to close a running Screenry before replacing or removing it.
AppMutex=Local\9Erza.Screenry

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"

[Files]
Source: "..\target\release\screenry.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\NOTICE.md"; DestDir: "{app}"
Source: "..\NOTICE.pl.md"; DestDir: "{app}"
Source: "..\THIRD-PARTY.txt"; DestDir: "{app}"
Source: "..\README.md"; DestDir: "{app}"
Source: "..\README.pl.md"; DestDir: "{app}"

[Icons]
Name: "{userprograms}\Screenry"; Filename: "{app}\screenry.exe"

[Run]
Filename: "{app}\screenry.exe"; Description: "{cm:LaunchProgram,Screenry}"; Flags: nowait postinstall skipifsilent

[Registry]
; "Start with Windows" is set in the program; removing the program removes it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Screenry"; ValueType: none; Flags: uninsdeletevalue dontcreatekey
