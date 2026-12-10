; Inno Setup — Recomp Save Sync 2.0.0 (Windows, Rust)
;
; Compilar no GitHub Actions (workflow .github/workflows/rust.yml,
; job build-windows): depois do `cargo build --release -p recomp-sync`,
; o job instala o Inno Setup e corre
;   ISCC.exe rust/installer/Recomp-Save-Sync.iss
; O instalador sai em rust/installer-output\Recomp-Save-Sync-Setup-2.0.0.exe
; e é publicado como artefato (recomp-sync-windows-setup).
; Localmente, com o Inno Setup instalado e o .exe já gerado:
;   ISCC.exe rust\installer\Recomp-Save-Sync.iss
;
; O instalador NÃO abre portas no firewall sozinho. Na primeira vez que
; o app rodar, o Windows pode perguntar se libera o acesso na rede
; privada — aceite (o celular precisa alcançar o PC nas portas
; 8765 TCP e 8766 UDP). Ver pos-instalacao.txt.
;
; ONDE VIVEM OS DADOS (igual à 1.1.x):
; os dados graváveis (config.json, store/, save-backups/) vivem em
; %APPDATA%\Recomp Save Sync
; (ex.: C:\Users\Harley\AppData\Roaming\Recomp Save Sync), NUNCA
; em Program Files — um utilizador normal não pode escrever em
; C:\Program Files\. A pasta de instalação
; ({autopf}\Recomp Save Sync) é SÓ DE LEITURA (.exe + README).
; O instalador NUNCA toca no AppData, exceto o backup de precaução
; do config.json em [Code] abaixo. O .exe do Rust é autónomo: a base
; de recomps (~818 jogos) vai embutida no binário (include_str!), por
; isso não há ficheiros de dados para instalar ao lado do .exe.
;
; Na desinstalação, o .exe e os atalhos são removidos, mas os dados em
; %APPDATA%\Recomp Save Sync são MANTIDOS de propósito — são os seus
; saves e backups. Apague essa pasta manualmente se quiser remover tudo.
; A entrada de arranque automático ([Registry] abaixo) também é
; removida na desinstalação (uninsdeletevalue).
;
; ATUALIZAR SEM PERDER NADA — o instalador foi feito para se poder
; correr por cima da instalação antiga sem apagar nada do utilizador:
;   - config.json (token, jogos, pastas, sync diário, arranque
;     automático), store/ (saves sincronizados, incluindo os
;     marcadores do sync inicial em store/.initial/) e save-backups/
;     NUNCA são apagados nem substituídos por este instalador — vivem
;     no AppData, fora do alcance do instalador.
;   - [Files] só instala o .exe e o README. Não há nenhuma entrada
;     de [Files] a apontar para config.json, store/ ou save-backups/.
;   - [InstallDelete] só remove o .exe ANTIGO (para não ficar um
;     executável velho se a instalação falhar a meio) — nunca config,
;     store ou backups.
;   - Antes de instalar, o [Code] abaixo faz um backup do config.json
;     existente (no AppData) para config.json.bak.<data-hora> na
;     mesma pasta, por precaução.
;   - NÃO há secção [UninstallDelete]: o desinstalador remove só os
;     ficheiros que o instalador instalou (.exe, README, atalhos).
;     O que o app criou a correr (config.json, store/,
;     save-backups/, config.json.bak.*) fica.
;   - MIGRAÇÃO da 1.1.x: o AppId é o MESMO da 1.1.x, por isso instalar
;     a 2.0 por cima da 1.1.x é uma atualização normal (e a versão
;     2.0.0 é maior que qualquer 1.1.x, por isso o bloqueio de
;     downgrade não dispara). Os dados no AppData são os mesmos e o
;     app Rust lê-os no mesmo formato — ver
;     rust/recomp-sync/src/paths.rs (migrate_legacy_data).
;
; INSTALADOR SOMENTE-ATUALIZAÇÃO — quando o app JÁ está instalado
; neste PC, o instalador oferece APENAS a atualização:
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
;     rust/recomp-sync/src/single_instance.rs) e pelo Restart Manager
;     (CloseApplications=yes): o instalador pede para fechar o app
;     antes de substituir o .exe, em vez de falhar ou exigir reboot.
;   - Tudo o que vale para "atualizar sem perder nada" acima
;     continua: os dados em %APPDATA% nunca são tocados, e o backup
;     config.json.bak.<data-hora> continua a ser feito antes de
;     instalar.
;   - Sem instalação anterior, o instalador comporta-se como sempre:
;     instalação nova completa (pasta à escolha, tarefas, atalhos).
;
; ARRANQUE COM O WINDOWS — a 1.1.x não tinha esta opção no
; instalador; a 2.0 tem (tarefa "autostart", desmarcada por
; omissão). Escreve o MESMO valor que o app usa nas Configurações
; ("Iniciar com o Windows"): HKCU\...\Run, valor "RecompSaveSync",
; comando "<pasta>\recomp-sync.exe" --tray — ver
; rust/recomp-sync/src/autostart.rs. Como é o mesmo valor, a
; caixa nas Configurações lê-o e mostra o estado certo, e
; desmarcá-la lá apaga a entrada criada aqui.

#define MyAppName "Recomp Save Sync"
#define MyAppVersion "2.0.0"
#define MyAppPublisher "Recomp Save Sync"
#define MyAppExeName "recomp-sync.exe"

[Setup]
AppId={{EC050B95-FD92-4BE0-9AF8-AEC28832A100}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Recomp Save Sync
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; Atualização: a pasta da instalação anterior é sempre
; reutilizada — ver ShouldSkipPage em [Code]. Numa instalação nova,
; DefaultDirName acima continua a valer.
UsePreviousAppDir=yes
; O app em execução é detetado pelo mutex de instância única (ver
; rust/recomp-sync/src/single_instance.rs) e pelo Restart Manager: o
; instalador pede para fechar o app antes de substituir o .exe, em
; vez de falhar ou exigir reboot a meio de uma atualização.
AppMutex=RecompSaveSyncSingleInstance
CloseApplications=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
OutputDir=installer-output
OutputBaseFilename=Recomp-Save-Sync-Setup-2.0.0
SetupIconFile=
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#MyAppExeName}
InfoAfterFile=installer\pos-instalacao.txt
; Caminhos relativos no script ([Files], InfoAfterFile) são relativos
; ao SourceDir. O .iss vive em installer\, mas o .exe vive em
; target\release\ e o README na pasta rust\ — por isso o SourceDir
; é a pasta acima da do script (pasta rust\).
SourceDir={#SourcePath}\..

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "Iniciar junto com o Windows (escondido na bandeja)"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; O .exe é gerado pelo `cargo build --release -p recomp-sync` (no CI,
; job build-windows) antes de compilar este script. Não inclua nada
; daqui que seja criado em tempo de execução (config.json, store/,
; save-backups/) — esses ficam no AppData e NÃO são apagados na
; desinstalação.
Source: "target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; Apagar SÓ o .exe antigo antes de instalar o novo — nunca config.json,
; store/ ou save-backups/ (nem os backups config.json.bak.*). Sem
; isto, um .exe velho podia sobreviver a uma atualização falhada;
; com isto, o .exe novo é sempre o que fica.
Type: files; Name: "{app}\{#MyAppExeName}"

[Registry]
; Arranque com o Windows (tarefa "autostart"): o MESMO valor que o app
; escreve nas Configurações — ver rust/recomp-sync/src/autostart.rs
; (APP_NAME = "RecompSaveSync", comando com --tray para arrancar
; escondido na bandeja). Apagado na desinstalação.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "RecompSaveSync"; ValueData: """{app}\{#MyAppExeName}"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

[Code]
// ------------------------------------------------------------------
// Instalador somente-atualização — ver o cabeçalho do script.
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

// Compara versões "1.0.2" / "v1.1.0" / "2.0.0": -1 se A < B, 0 se
// iguais, 1 se A > B. Partes em falta valem 0 ("1.1" = "1.1.0").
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

// Backup do config.json antes de instalar:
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
