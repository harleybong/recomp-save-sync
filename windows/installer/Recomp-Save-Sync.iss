; Inno Setup — Recomp Save Sync 1.1.11 (Windows)
;
; Compilar NO PC DO HARLEY (o .exe Windows não pode ser gerado nesta VM Linux):
;   1. Rode build-installer.bat (na pasta windows/) — ele gera
;      dist\Recomp-Save-Sync.exe com o PyInstaller e depois compila
;      este .iss com o Inno Setup.
;   2. Ou, com o Inno Setup já instalado e o .exe já gerado:
;      ISCC.exe installer\Recomp-Save-Sync.iss
;   O instalador sai em installer-output\Recomp-Save-Sync-Setup-1.1.11.exe
;
; O instalador NÃO abre portas no firewall sozinho. Na primeira vez que
; o app rodar, o Windows pode perguntar se libera o acesso na rede
; privada — aceite (o celular precisa alcançar o PC nas portas
; 8765 TCP e 8766 UDP). Ver pos-instalacao.txt.
;
; ONDE VIVEM OS DADOS (1.0.1 — correção do crash "Permission denied"):
; os dados graváveis (config.json, store/, save-backups/) vivem em
; %APPDATA%\Recomp Save Sync
; (ex.: C:\Users\Utilizador\AppData\Roaming\Recomp Save Sync), NUNCA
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
;
; INSTALADOR SOMENTE-ATUALIZAÇÃO (1.1) — quando o app JÁ está
; instalado neste PC, o instalador oferece APENAS a atualização:
;   - Deteção: a chave de desinstalação do AppId (registo) + o
;     .exe na pasta instalada (InstallLocation). Se o registo existir
;     mas a pasta/.exe tiverem sido apagados à mão, trata-se como
;     instalação nova (o utilizador volta a escolher a pasta).
;   - Em modo de atualização, o assistente SALTA as páginas de
;     pasta de instalação (wpSelectDir), de tarefas (wpSelectTasks)
;     e de grupo (wpSelectProgramGroup) — não há como trocar a pasta
;     nem "instalar de novo"; {app} é a pasta anterior
;     (UsePreviousAppDir=yes). A página de boas-vindas diz que é uma
;     atualização e onde ela vai ser feita.
;   - Se a versão instalada for MAIS RECENTE que a do instalador,
;     o instalador recusa-se a continuar (não faz downgrade
;     silencioso) e diz para desinstalar primeiro, se for mesmo
;     para voltar atrás.
;   - O app em execução é detetado pelo mutex de instância única
;     (AppMutex=RecompSaveSyncSingleInstance, ver
;     recomp_sync/single_instance.py) e pelo Restart Manager
;     (CloseApplications=yes): o instalador pede para fechar o app
;     antes de substituir o .exe, em vez de falhar ou exigir reboot.
;   - Tudo o que vale para "atualizar sem perder nada" acima
;     continua: os dados em %APPDATA% nunca são tocados, e o backup
;     config.json.bak.<data-hora> continua a ser feito antes de
;     instalar.
;   - Sem instalação anterior, o instalador comporta-se como sempre:
;     instalação nova completa (pasta à escolha, tarefas, atalhos).

#define MyAppName "Recomp Save Sync"
#define MyAppVersion "1.1.11"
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
; Atualização (1.1): a pasta da instalação anterior é sempre
; reutilizada — ver ShouldSkipPage em [Code]. Numa instalação nova,
; DefaultDirName acima continua a valer.
UsePreviousAppDir=yes
; O app em execução é detetado pelo mutex de instância única (ver
; recomp_sync/single_instance.py) e pelo Restart Manager: o
; instalador pede para fechar o app antes de substituir o .exe, em
; vez de falhar ou exigir reboot a meio de uma atualização.
AppMutex=RecompSaveSyncSingleInstance
CloseApplications=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
OutputDir=installer-output
OutputBaseFilename=Recomp-Save-Sync-Setup-1.1.11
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
// ------------------------------------------------------------------
// Instalador somente-atualização (1.1) — ver o cabeçalho do script.
// Deteção da instalação existente: chave de desinstalação do AppId
// (registo) + .exe na pasta instalada. Sem instalação anterior, o
// assistente corre completo, como uma instalação nova.
// ------------------------------------------------------------------
const
  AppGuid = '{EC050B95-FD92-4BE0-9AF8-AEC28832A100}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + AppGuid + '_is1';

var
  // True quando já existe uma instalação válida neste PC (registo +
  // .exe na pasta); a versão instalada fica em InstalledVersion.
  IsUpdateMode: Boolean;
  InstalledVersion: String;

// Lê um valor da chave de desinstalação (HKLM 64 bits, HKLM 32 bits,
// HKCU — por esta ordem; a instalação é admin, por isso o normal é
// HKLM 64 bits).
function GetInstalledValue(const ValueName: String): String;
var
  Value: String;
begin
  Result := '';
  if RegQueryStringValue(HKLM64, UninstallKey, ValueName, Value) then
    Result := Value
  else if RegQueryStringValue(HKLM32, UninstallKey, ValueName, Value) then
    Result := Value
  else if RegQueryStringValue(HKCU, UninstallKey, ValueName, Value) then
    Result := Value;
end;

// Pasta da instalação anterior: InstallLocation primeiro; se faltar,
// tira-se do UninstallString ("<pasta>\unins000.exe", com aspas).
function GetInstalledDir(): String;
var
  Dir: String;
begin
  Result := '';
  Dir := GetInstalledValue('InstallLocation');
  if Dir <> '' then
  begin
    Result := Dir;
    Exit;
  end;
  Dir := GetInstalledValue('UninstallString');
  if (Length(Dir) >= 2) and (Dir[1] = '"') then
    Dir := Copy(Dir, 2, Length(Dir) - 2);
  if (Length(Dir) > 13) and (Copy(Dir, Length(Dir) - 12, 13) = '\unins000.exe') then
    Result := Copy(Dir, 1, Length(Dir) - 13);
end;

// Compara versões "1.0.2" / "v1.1.0": -1 se A < B, 0 se iguais,
// 1 se A > B. Partes em falta valem 0 ("1.1" = "1.1.0").
function VersionPart(var S: String): Integer;
var
  Dot: Integer;
  Part: String;
begin
  Dot := Pos('.', S);
  if Dot = 0 then
  begin
    Part := S;
    S := '';
  end
  else
  begin
    Part := Copy(S, 1, Dot - 1);
    Delete(S, 1, Dot);
  end;
  Result := StrToIntDef(Part, 0);
end;

function CompareVersions(A, B: String): Integer;
var
  RestA, RestB: String;
  PartA, PartB: Integer;
begin
  if (Length(A) > 0) and ((A[1] = 'v') or (A[1] = 'V')) then
    Delete(A, 1, 1);
  if (Length(B) > 0) and ((B[1] = 'v') or (B[1] = 'V')) then
    Delete(B, 1, 1);
  RestA := A;
  RestB := B;
  Result := 0;
  while (RestA <> '') or (RestB <> '') do
  begin
    PartA := VersionPart(RestA);
    PartB := VersionPart(RestB);
    if PartA < PartB then
    begin
      Result := -1;
      Exit;
    end;
    if PartA > PartB then
    begin
      Result := 1;
      Exit;
    end;
  end;
end;

function InitializeSetup(): Boolean;
var
  InstalledDir: String;
begin
  Result := True;
  IsUpdateMode := False;
  InstalledVersion := GetInstalledValue('DisplayVersion');
  if InstalledVersion <> '' then
  begin
    InstalledDir := GetInstalledDir();
    if (InstalledDir <> '') and FileExists(InstalledDir + '\{#MyAppExeName}') then
      IsUpdateMode := True
    else
      // Registo sem ficheiros: instalação quebrada ou removida à mão
      // — trata-se como instalação nova (o utilizador volta a
      // escolher a pasta) e a entrada de desinstalação antiga é
      // substituída por esta.
      InstalledVersion := '';
  end;
  if IsUpdateMode and (CompareVersions(InstalledVersion, '{#MyAppVersion}') > 0) then
  begin
    // Não fazer downgrade silencioso: uma versão mais recente já
    // instalada nunca é substituída por uma mais antiga.
    MsgBox('Já existe uma versão mais recente do Recomp Save Sync (' + InstalledVersion + ') instalada neste PC.' + #13#10 + #13#10 +
      'Este instalador é a versão {#MyAppVersion} e não pode substituir uma versão mais recente.' + #13#10 +
      'Para voltar a uma versão anterior, desinstale primeiro a versão atual no Painel de Controlo.',
      mbInformation, MB_OK);
    Result := False;
  end;
end;

// Em modo de atualização, saltar as páginas que só fazem sentido
// numa instalação nova: pasta (não se troca), tarefas (não se
// recriam atalhos/opções) e grupo. Ficam Boas-vindas, Pronto e
// Instalação — e {app} é a pasta anterior (UsePreviousAppDir=yes).
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if IsUpdateMode then
  begin
    if (PageID = wpSelectDir) or (PageID = wpSelectTasks) or (PageID = wpSelectProgramGroup) then
      Result := True;
  end;
end;

procedure InitializeWizard();
begin
  if IsUpdateMode then
  begin
    WizardForm.WelcomeLabel1.Caption := 'Atualizar o Recomp Save Sync';
    WizardForm.WelcomeLabel2.Caption := 'Já existe uma instalação do Recomp Save Sync ' + InstalledVersion +
      ' neste PC.' + #13#10 + #13#10 +
      'Este instalador vai ATUALIZAR essa instalação, na mesma pasta (' + GetInstalledDir() + ') — sem opção de instalação nova, sem trocar de pasta e sem apagar nada.' + #13#10 + #13#10 +
      'Os seus dados (configuração, saves sincronizados e backups em %APPDATA%\Recomp Save Sync) ficam intactos.';
  end;
end;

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
