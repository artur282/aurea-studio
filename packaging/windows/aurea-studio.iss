; Inno Setup script for Aurea Studio.
; ISCC is invoked with /DMyAppVersion, /DMyOutputDir, /DMySourceExe, /DMyIcon.

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "dist"
#endif
#ifndef MySourceExe
  #define MySourceExe "target\release\aurea-studio.exe"
#endif
#ifndef MyIcon
  #define MyIcon "packaging\aurea-studio.ico"
#endif
#ifndef MyVoicesDir
  #define MyVoicesDir "target\bundled-voices"
#endif

[Setup]
AppId={{7E5B6E1E-6D94-4A4A-9F04-3B5F4B2A9C11}
AppName=Aurea Studio
AppVersion={#MyAppVersion}
AppPublisher=Aurea Studio contributors
AppPublisherURL=https://github.com/artur282/aurea-studio
AppSupportURL=https://github.com/artur282/aurea-studio/issues
AppUpdatesURL=https://github.com/artur282/aurea-studio/releases
DefaultDirName={autopf}\Aurea Studio
DefaultGroupName=Aurea Studio
DisableProgramGroupPage=yes
OutputDir={#MyOutputDir}
OutputBaseFilename=aurea-studio-{#MyAppVersion}-x86_64-pc-windows-msvc-setup
SetupIconFile={#MyIcon}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\aurea-studio.ico
LicenseFile=..\\..\\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
Source: "{#MySourceExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MyIcon}"; DestDir: "{app}"; DestName: "aurea-studio.ico"; Flags: ignoreversion
Source: "{#MyVoicesDir}\*"; DestDir: "{app}\voices"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\Aurea Studio"; Filename: "{app}\aurea-studio.exe"; IconFilename: "{app}\aurea-studio.ico"
Name: "{autodesktop}\Aurea Studio"; Filename: "{app}\aurea-studio.exe"; IconFilename: "{app}\aurea-studio.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\aurea-studio.exe"; Description: "Launch Aurea Studio"; Flags: nowait postinstall skipifsilent
