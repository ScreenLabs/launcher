; Inno Setup 6 script for the per-user Windows installer of Péricles, the Rede Screen launcher.
; Builds screen-launcher-setup-windows-x64.exe from a release screen-launcher.exe.
; Required defines (pass with /D on the ISCC command line):
;   AppVersion  version shown in Apps & features, e.g. 0.1.0
;   Exe         absolute path of the release screen-launcher.exe to package
;   OutDir      absolute path of the folder that receives the installer
; .github/scripts/installer.ps1 finds ISCC and passes all three.

#ifndef AppVersion
  #error AppVersion is not defined: pass /DAppVersion=<version>
#endif
#ifndef Exe
  #error Exe is not defined: pass /DExe=<path to screen-launcher.exe>
#endif
#ifndef OutDir
  #error OutDir is not defined: pass /DOutDir=<output folder>
#endif

[Setup]
AppId={{28030F96-B752-48DC-9001-958A40A14F80}
AppName=Péricles
AppVersion={#AppVersion}
AppPublisher=Rede Screen
AppPublisherURL=https://loja.redescreen.com
DefaultDirName={localappdata}\Programs\Screen Launcher
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
; The launcher creates this mutex in crates/app/src/instance.rs.
AppMutex=ScreenLauncher-28030F96-B752-48DC-9001-958A40A14F80
MinVersion=10.0
SetupIconFile=..\crates\app\assets\screen.ico
UninstallDisplayIcon={app}\screen-launcher.exe
UninstallDisplayName=Péricles
OutputDir={#OutDir}
OutputBaseFilename=screen-launcher-setup-windows-x64

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

; Shortcuts from when the launcher was called Screen Launcher.
[InstallDelete]
Type: files; Name: "{autoprograms}\Screen Launcher.lnk"
Type: files; Name: "{autodesktop}\Screen Launcher.lnk"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "screen-launcher.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Péricles"; Filename: "{app}\screen-launcher.exe"
Name: "{autodesktop}\Péricles"; Filename: "{app}\screen-launcher.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\screen-launcher.exe"; Description: "{cm:LaunchProgram,Péricles}"; Flags: nowait postinstall skipifsilent

; The self-updater swaps the executable through these files; remove any leftover
; so the program folder disappears on uninstall.
[UninstallDelete]
Type: files; Name: "{app}\screen-launcher.exe.*"
