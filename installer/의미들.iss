; 의미들 Inno Setup 설치 스크립트
;
; [로컬 빌드] cargo build --release --bin "의미들" 후 iscc 실행:
;   scripts\package-portable.ps1 -Version 0.2.1
;   iscc installer\의미들.iss
;
; [CI] release.yml에서 자동 실행 (BuildDir은 CI 퍼블리시 경로와 동일)
;
; 설계 메모: 이 앱은 config.json을 exe 옆에 읽고 기록하므로 설치 디렉터리는
; 사용자 쓰기 가능해야 한다. 따라서 Program Files(관리자) 설치는 하지 않고
; per-user 설치({userappdata})를 사용한다. (AltKey의 admin 설치 패턴과 다름)
; 사전 데이터 data/ko_core.db는 NIKL 공식 덤프·다국어 코퍼스의 파생물이므로 코드와 분리해서 배포한다.
; CC BY-SA 2.0 KR 귀속 고지(LICENSE-DATA.md)를 설치 디렉터리에 함께 배포한다.

#define AppName       "의미들"
#define AppOutputName "Uimideul"
; CI는 /DAppVersion="x.y.z"로 덮어쓴다 (파일을 수정하지 않음). 로컬용 기본값: 0.2.1.
#ifndef AppVersion
  #define AppVersion  "0.2.1"
#endif
#define AppPublisher  "CrowKing63"
#define AppURL        "https://github.com/CrowKing63/Uimideul"
#define AppExeName    "의미들.exe"
#define BuildDir      "..\dist\publish"

[Setup]
AppId={{60AFBCB4-ECDA-4713-A752-9318AB659FAE}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
; per-user 설치 (Program Files 권한 불필요 — config.json이 exe 옆에 있어야 함)
DefaultDirName={userappdata}\{#AppName}
DefaultGroupName={#AppName}
AllowNoIcons=yes
OutputDir=..\dist
OutputBaseFilename={#AppOutputName}-Setup-v{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExeName}
SetupIconFile=..\src\assets\app.ico
MinVersion=10.0
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=lowest

[Languages]
Name: "korean"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BuildDir}\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\config.json";    DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\LICENSE-DATA.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BuildDir}\data\*";        DestDir: "{app}\data"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}";              Filename: "{app}\{#AppExeName}"
Name: "{group}\{#AppName} 제거";         Filename: "{uninstallexe}"
Name: "{commondesktop}\{#AppName}";      Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; \
    Description: "{#AppName} 실행"; \
    Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/f /im {#AppExeName}"; Flags: runhidden; RunOnceId: "KillUimideul"

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
    Exec('taskkill.exe', '/f /im {#AppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;
