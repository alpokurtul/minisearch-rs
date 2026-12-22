; Mini Search kurulum dosyası (Inno Setup 6).
; Derleme: ISCC.exe installer\setup.iss  (önce browser exe derlenmiş olmalı)
; Yönetici izni istemez; program kullanıcının kendi klasörüne kurulur.

#define AppName "Mini Search"
#define AppVersion "1.0.1"
#define AppExe "Mini Search.exe"

[Setup]
AppId={{8F3C2A1E-5B7D-4E9A-9C41-2D6F0A7B3E85}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=alpokurtul
AppPublisherURL=https://github.com/alpokurtul/minisearch-rs
DefaultDirName={localappdata}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=Mini Search Installer v{#AppVersion}
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "masaustu"; Description: "Masaüstü kısayolu oluştur"; GroupDescription: "Kısayollar:"
Name: "baslat"; Description: "Başlat menüsüne ekle"; GroupDescription: "Kısayollar:"
Name: "calistir"; Description: "Kurulumdan sonra Mini Search'ü çalıştır"; GroupDescription: "Son adım:"

[Files]
Source: "..\target\release\minisearch-browser.exe"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: baslat
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: masaustu

[Run]
Filename: "{app}\{#AppExe}"; Description: "Mini Search'ü çalıştır"; Flags: nowait postinstall skipifsilent; Tasks: calistir

[Code]
var
  PaketSayfasi: TInputOptionWizardPage;

procedure InitializeWizard;
begin
  PaketSayfasi := CreateInputOptionPage(wpSelectDir,
    'Paket seçin',
    'Hangi hazır ayarlarla başlamak istediğinizi seçin.',
    'Ayarları daha sonra Ayarlar sayfasından değiştirebilirsiniz.',
    True, False);
  PaketSayfasi.Add('Normal: sade görünüm, RAM tasarrufu açık');
  PaketSayfasi.Add('Premium: tüm temalar, efektler, ses ve grafik ayarları açık');
  PaketSayfasi.Values[0] := True;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Icerik: String;
begin
  if CurStep = ssPostInstall then
  begin
    if PaketSayfasi.Values[0] then
      Icerik := '{"paket":"normal","tema":"sade","ram_tasarrufu":true,"efektler":false}'
    else
      Icerik := '{"paket":"premium","tema":"neon","ram_tasarrufu":false,"efektler":true}';
    SaveStringToFile(ExpandConstant('{app}\ayarlar.json'), Icerik, False);
  end;
end;
