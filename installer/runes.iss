; Runes installer. Build the release binary first:
;   cargo build --release --target x86_64-pc-windows-msvc
; then compile this file with Inno Setup 6:
;   "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" installer\runes.iss
;
; The target is spelled out: a plain `cargo build --release` on an ARM64
; machine yields an ARM64 binary, which the x64-only setup below would ship
; to PCs that cannot run it.
;
; The AppId is deliberately stable: installing a newer setup over an existing
; Runes installation updates that installation in place.

#define AppName "Runes"
#define AppVersion "1.0.0"
#define AppExe "runes.exe"

[Setup]
AppId={{6F2C1B7E-3A4D-4E8B-9C51-7D2A8F4E6B90}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Runes
AppPublisherURL=https://github.com/Baanaanek/runes
DefaultDirName={autopf}\Runes
DefaultGroupName=Runes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Runes-Setup-{#AppVersion}
SetupIconFile=..\assets\runes.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UsePreviousAppDir=yes
CloseApplications=yes
RestartApplications=no
VersionInfoVersion=1.0.0.0
VersionInfoCompany=Runes
VersionInfoDescription=Runes font editor installer
VersionInfoProductName=Runes
VersionInfoProductVersion={#AppVersion}

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
; Licenses of the fonts and icons embedded in runes.exe
Source: "..\assets\fonts\Inter-OFL.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\Lucide-LICENSE.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\NotoEmoji-OFL.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Run]
; Starts Runes after an interactive setup (as a checked option) and after
; the silent setup that Runes itself starts to install an update.
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall

[Icons]
Name: "{autoprograms}\Runes"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\Runes"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,Runes}"; Flags: nowait postinstall skipifsilent
