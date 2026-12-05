; Inno Setup — Recomp Save Sync 1.0.2 (Windows)
;
; Compilar NO PC DO HARLEY (o .exe Windows não pode ser gerado nesta VM Linux):
;   1. Rode build-installer.bat (na pasta windows/) — ele gera
;      dist\Recomp-Save-Sync.exe com o PyInstaller e depois compila
;      este .iss com o Inno Setup.
;   2. Ou, com o Inno Setup já instalado e o .exe já gerado:
;      ISCC.exe installer\Recomp-Save-Sync.iss
;   O instalador sai em installer-output\Recomp-Save-Sync-Setup-1.0.1.exe
;
; O instalador NÃO abre portas no firewall sozinho. Na primeira vez que
; o app rodar, o Windows pode perguntar se libera o acesso na rede
; privada — aceite (o celular precisa alcançar o PC nas portas
; 8765 TCP e 8766 UDP). Ver pos-instalacao.txt.
;
; ONDE VIVEM OS DADOS (1.0.1 — correção do crash "Permission denied"):
; os dados graváveis (config.json, store/, save-backups/) vivem em
; %APPDATA%\Recomp Save Sync
; (ex.: C:\Users\Harley\AppData\Roaming\Recomp Save Sync), NUNCA
; em Program Files — um utilizador normal não pode escrever em
; C:\Program Files\, e o app 1.0.0 rebentava aí com
; "Permission denied: config.json". A pasta de instalação
; ({autopf}\Recomp Save Sync) é SÓ DE LEITURA (.exe + README +
; config.example.json). O instalador NUNCA toca no AppData, exceto o
; backup de precaução do config.json em [Code] abaixo.
;
; Na desinstalação, o .exe e os atalhos são removidos, mas os dados em
; %APPDATA%\Recomp Save Sync são MANTIDOS de propósito — são os seus
; saves e backups. Apague essa pasta manualmente se quiser remover tudo.
;
; ATUALIZAR SEM PERDER NADA (1.0 / 1.0.1) — o instalador foi feito
; para se poder correr por cima da instalação antiga sem apagar nada
; do utilizador:
;   - config.json (token, jogos, pastas, sync diário, arranque
;     automático), store/ (saves sincronizados, incluindo os
;     marcadores do sync inicial em store/.initial/) e save-backups/
;     NUNCA são apagados nem substituídos por este instalador — vivem
;     no AppData, fora do alcance do instalador.
;   - [Files] só instala o .exe, o README e o config.example.json
;     (o EXEMPLO — nunca o config.json real). Não há nenhuma entrada
;     de [Files] a apontar para config.json, store/ ou save-backups/.
;   - [InstallDelete] só remove o .exe ANTIGO (para não ficar um
;     executável velho se a instalação falhar a meio) — nunca config,
;     store ou backups.
;   - Antes de instalar, o [Code] abaixo faz um backup do config.json
;     existente (no AppData) para config.json.bak.<data-hora> na
;     mesma pasta, por precaução.
;   - NÃO há secção [UninstallDelete]: o desinstalador remove só os
;     ficheiros que o instalador instalou (.exe, README,
;     config.example.json, atalhos). O que o app criou a correr
;     (config.json, store/, save-backups/, config.json.bak.*) fica.
;   - MIGRAÇÃO 1.0.1: quem vinha da 1.0.0 com os dados na pasta de
;     instalação (Program Files) não precisa de fazer nada — na
;     primeira execução o app COPIA config.json, store/ e
;     save-backups/ para %APPDATA%\Recomp Save Sync (os originais
;     ficam lá, intactos) e passa a usar o novo local. Ver
;     recomp_sync/paths.py (migrate_legacy_data).

#define MyAppName "Recomp Save Sync"
#define MyAppVersion "1.0.2"
#define MyAppPublisher "Recomp Save Sync"
#define MyAppExeName "Recomp-Save-Sync.exe"

[Setup]
AppId={{EC050B95-FD92-4BE0-9AF8-AEC28832A100}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Recomp Save Sync
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
OutputDir=installer-output
OutputBaseFilename=Recomp-Save-Sync-Setup-1.0.2
SetupIconFile=
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
InfoAfterFile=installer\pos-instalacao.txt
; Caminhos relativos no script ([Files], InfoAfterFile) são relativos
; ao SourceDir. O .iss vive em installer\, mas o .exe, o README e o
; config.example.json vivem na pasta windows\ — por isso o SourceDir
; é a pasta acima da do script (pasta windows\).
SourceDir={#SourcePath}\..

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; O .exe é gerado pelo build-installer.bat (PyInstaller, dist\) antes
; de compilar este script. Não inclua nada daqui que seja criado em
; tempo de execução (config.json, store/, save-backups/) — esses ficam
; e NÃO são apagados na desinstalação.
; ATENÇÃO (atualização 1.0): só se instala o config.EXAMPLE.json —
; o config.json real do utilizador nunca é tocado por esta secção.
Source: "dist\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "config.example.json"; DestDir: "{app}"; DestName: "config.example.json"; Flags: ignoreversion

[InstallDelete]
; Atualização 1.0: apagar SÓ o .exe antigo antes de instalar o novo —
; nunca config.json, store/ ou save-backups/ (nem os backups
; config.json.bak.*). Sem isto, um .exe velho podia sobreviver a uma
; atualização falhada; com isto, o .exe novo é sempre o que fica.
Type: files; Name: "{app}\{#MyAppExeName}"

[Code]
// Backup do config.json antes de instalar (1.0 / 1.0.1):
// se já existir um config.json no AppData, copia-o para
// config.json.bak.<data-hora> (ex.: config.json.bak.2026-12-05_183000)
// na mesma pasta, por precaução. Corre no início da instalação
// (ssInstall), antes de [InstallDelete] e de [Files] — por isso,
// mesmo que a instalação falhe a meio, a config antiga continua
// guardada. Nunca apaga nem substitui nada: só COPIA.
procedure BackupConfig();
var
  ConfigPath, BackupPath, Stamp: String;
begin
  ConfigPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json');
  if FileExists(ConfigPath) then
  begin
    Stamp := GetDateTimeString('yyyy-mm-dd_hhnnss', '-', '_');
    BackupPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json.bak.') + Stamp;
    if FileCopy(ConfigPath, BackupPath, False) then
      Log('Backup da config guardado em ' + BackupPath)
    else
      Log('AVISO: nao consegui fazer backup de ' + ConfigPath);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    BackupConfig();
end;

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
