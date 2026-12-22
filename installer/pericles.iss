; Inno Setup 6 script for the per-user Windows installer of Péricles.
; Builds pericles-setup-windows-x64.exe from a release pericles.exe.
; Required defines (pass with /D on the ISCC command line):
;   AppVersion  version shown in Apps & features, e.g. 0.1.0
;   Exe         absolute path of the release pericles.exe to package
;   OutDir      absolute path of the folder that receives the installer
; .github/scripts/installer.ps1 finds ISCC and passes all three.

#ifndef AppVersion
  #error AppVersion is not defined: pass /DAppVersion=<version>
#endif
#ifndef Exe
  #error Exe is not defined: pass /DExe=<path to pericles.exe>
#endif
#ifndef OutDir
  #error OutDir is not defined: pass /DOutDir=<output folder>
#endif

[Setup]
AppId={{28030F96-B752-48DC-9001-958A40A14F80}
AppName=Péricles
AppVersion={#AppVersion}
AppPublisher=Péricles
AppPublisherURL=https://github.com/pericles-launcher/pericles
; Who already has it stays in the folder of before: Setup finds it by the AppId.
DefaultDirName={localappdata}\Programs\Pericles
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
SetupIconFile=..\crates\app\assets\pericles.ico
UninstallDisplayIcon={app}\pericles.exe
UninstallDisplayName=Péricles
OutputDir={#OutDir}
OutputBaseFilename=pericles-setup-windows-x64

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

; Shortcuts from when the launcher was called Screen Launcher, and its
; executable, which kept that name up to 0.7.
[InstallDelete]
Type: files; Name: "{autoprograms}\Screen Launcher.lnk"
Type: files; Name: "{autodesktop}\Screen Launcher.lnk"
Type: files; Name: "{app}\screen-launcher.exe"
Type: files; Name: "{app}\screen-launcher.exe.*"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "pericles.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Péricles"; Filename: "{app}\pericles.exe"
Name: "{autodesktop}\Péricles"; Filename: "{app}\pericles.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\pericles.exe"; Description: "{cm:LaunchProgram,Péricles}"; Flags: nowait postinstall skipifsilent

; The self-updater swaps the executable through these files; remove any leftover
; so the program folder disappears on uninstall. Who only updated from inside
; the launcher still has the executable under its old name.
[UninstallDelete]
Type: files; Name: "{app}\pericles.exe.*"
Type: files; Name: "{app}\screen-launcher.exe"
Type: files; Name: "{app}\screen-launcher.exe.*"
