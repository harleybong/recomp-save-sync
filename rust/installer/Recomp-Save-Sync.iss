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
; do config.json em [Code] abaixo — e, na opção "instalação limpa",
; a remoção do config.json (ver a página de escolha abaixo).
; O .exe do Rust é autónomo: a base de recomps (~818 jogos) vai
; embutida no binário (include_str!), por isso não há ficheiros de
; dados para instalar ao lado do .exe.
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
;     no AppData, fora do alcance do instalador. Exceção: a opção
;     "instalação limpa" da página de escolha apaga o config.json
;     (e só ele), depois de fazer o backup de precaução.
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
; VERSÃO JÁ INSTALADA — PÁGINA DE ESCOLHA — quando o app JÁ está
; instalado neste PC, o instalador mostra uma página de escolha com
; 4 opções (botões de rádio), logo a seguir às Boas-vindas:
;   (a) Remover a versão atual — corre o desinstalador existente
;       (silencioso) e termina o setup sem instalar nada. Os dados
;       em %APPDATA%\Recomp Save Sync (config, saves, backups)
;       NÃO são apagados na desinstalação — ver acima.
;   (b) Instalar a nova versão mantendo as configurações — o
;       comportamento de atualização de sempre: instala a 2.0.0 na
;       mesma pasta, config.json preservado (com o backup de
;       precaução config.json.bak.<data-hora>).
;   (c) Instalação limpa — instala a 2.0.0 do zero e APAGA o
;       config.json (configuração e lista de jogos). Os saves em
;       store/ e os backups (save-backups/ e os config.json.bak.*)
;       são MANTIDOS. Como o config.json guarda o token, depois de
;       uma instalação limpa é preciso emparelhar o celular outra
;       vez. Antes de apagar, o backup de precaução continua a ser
;       feito — a configuração antiga fica guardada num
;       config.json.bak.<data-hora>.
;   (d) Reparar a instalação atual — reinstala os ficheiros da
;       2.0.0 por cima da instalação atual, mantendo o config.json.
;       Serve para quando o app não abre ou faltam ficheiros, e
;       funciona mesmo que a versão instalada já seja a 2.0.0 (o
;       bloqueio de downgrade não impede o reparo da mesma versão).
;   - Deteção: a chave de desinstalação do AppId (registo) + o
;     .exe na pasta instalada (InstallLocation). Se o registo existir
;     mas a pasta/.exe tiverem sido apagados à mão, trata-se como
;     instalação nova (o utilizador volta a escolher a pasta) e a
;     página de escolha não aparece.
;   - Se a versão instalada for MAIS RECENTE que a do instalador,
;     o instalador recusa-se a continuar (não faz downgrade
;     silencioso) e diz para desinstalar primeiro — como antes, a
;     página de escolha nem chega a aparecer nesse caso (o reparo
;     com um instalador mais antigo substituiria ficheiros mais
;     recentes por ficheiros mais antigos).
;   - Nas três opções de instalação (b, c, d), o assistente SALTA
;     as páginas de pasta de instalação (wpSelectDir), de tarefas
;     (wpSelectTasks) e de grupo (wpSelectProgramGroup) — {app} é a
;     pasta anterior (UsePreviousAppDir=yes). Ficam Boas-vindas,
;     Escolha, Pronto e Instalação.
;   - Instalação silenciosa (/SILENT ou /VERYSILENT): a página não
;     aparece e vale a opção (b) — atualizar mantendo as
;     configurações, como sempre.
;   - O app em execução é detetado pelo mutex de instância única
;     (AppMutex=RecompSaveSyncSingleInstance, ver
;     rust/recomp-sync/src/single_instance.rs) e pelo Restart Manager
;     (CloseApplications=yes): o instalador pede para fechar o app
;     antes de substituir o .exe, em vez de falhar ou exigir reboot.
;   - Tudo o que vale para "atualizar sem perder nada" acima
;     continua: os dados em %APPDATA% nunca são tocados (exceto o
;     config.json na opção (c), depois do backup), e o backup
;     config.json.bak.<data-hora> continua a ser feito antes de
;     instalar.
;   - Sem instalação anterior, o instalador comporta-se como sempre:
;     instalação nova completa (pasta à escolha, tarefas, atalhos) e
;     a página de escolha não aparece.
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
// Versão já instalada — página de escolha (ver o cabeçalho).
// Deteção da instalação existente: chave de desinstalação do AppId
// (registo) + .exe na pasta instalada. Sem instalação anterior, o
// assistente corre completo, como uma instalação nova, e a página
// de escolha não aparece (ver ShouldSkipPage).
// ------------------------------------------------------------------
const
  AppGuid = '{EC050B95-FD92-4BE0-9AF8-AEC28832A100}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + AppGuid + '_is1';
  // Opções da página de escolha (valor de InstallChoice).
  ChoiceRemove = 0;
  ChoiceKeep = 1;
  ChoiceClean = 2;
  ChoiceRepair = 3;

var
  // True quando já existe uma instalação válida neste PC (registo +
  // .exe na pasta); a versão instalada fica em InstalledVersion.
  IsUpdateMode: Boolean;
  InstalledVersion: String;
  // O que fazer com a instalação existente (página de escolha).
  // Omissão: ChoiceKeep — atualizar mantendo as configurações, que
  // é também o que vale numa instalação silenciosa (/SILENT ou
  // /VERYSILENT), onde a página nunca aparece.
  InstallChoice: Integer;
  // True quando a opção "Remover" já correu o desinstalador e o
  // setup está a sair — o fecho não mostra a pergunta "Sair do
  // instalador?" (ver CancelButtonClick).
  RemoveAndExit: Boolean;
  // Página de escolha e os seus controlos.
  ChoicePage: TWizardPage;
  RadioRemove, RadioKeep, RadioClean, RadioRepair: TRadioButton;
  DescRemove, DescKeep, DescClean, DescRepair: TLabel;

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
  InstallChoice := ChoiceKeep;
  RemoveAndExit := False;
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
    // instalada nunca é substituída por uma mais antiga. A página
    // de escolha nem chega a aparecer neste caso — o reparo com um
    // instalador mais antigo substituiria ficheiros mais recentes
    // por ficheiros mais antigos.
    MsgBox('Já existe uma versão mais recente do Recomp Save Sync (' + InstalledVersion + ') instalada neste PC.' + #13#10 + #13#10 +
      'Este instalador é a versão {#MyAppVersion} e não pode substituir uma versão mais recente.' + #13#10 +
      'Para voltar a uma versão anterior, desinstale primeiro a versão atual no Painel de Controlo.',
      mbInformation, MB_OK);
    Result := False;
  end;
end;

// A página de escolha só aparece quando há uma versão instalada.
// Nas três opções de instalação, saltar as páginas que só fazem
// sentido numa instalação nova: pasta (não se troca), tarefas
// (não se recriam atalhos/opções) e grupo. Ficam Boas-vindas,
// Escolha, Pronto e Instalação — e {app} é a pasta anterior
// (UsePreviousAppDir=yes).
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if Assigned(ChoicePage) and (PageID = ChoicePage.ID) then
  begin
    Result := not IsUpdateMode;
    Exit;
  end;
  if IsUpdateMode then
  begin
    if (PageID = wpSelectDir) or (PageID = wpSelectTasks) or (PageID = wpSelectProgramGroup) then
      Result := True;
  end;
end;

procedure InitializeWizard();
var
  Intro: TLabel;
begin
  if IsUpdateMode then
  begin
    WizardForm.WelcomeLabel1.Caption := 'Já existe uma versão instalada';
    WizardForm.WelcomeLabel2.Caption := 'Já existe uma instalação do Recomp Save Sync ' + InstalledVersion +
      ' neste PC.' + #13#10 + #13#10 +
      'Na próxima página, escolha o que fazer com ela: remover, atualizar mantendo as configurações, fazer uma instalação limpa ou reparar.' + #13#10 + #13#10 +
      'Os saves sincronizados e os backups em %APPDATA%\Recomp Save Sync nunca são apagados por este instalador.';
  end;

  // Página de escolha — criada sempre (mesmo numa instalação nova),
  // para o ID existir quando o assistente pergunta se deve saltar a
  // página (ver ShouldSkipPage). Só é mostrada quando há uma versão
  // instalada. Fica logo a seguir às Boas-vindas (wpWelcome).
  ChoicePage := CreateCustomPage(wpWelcome,
    'Já existe uma versão instalada',
    'Escolha o que fazer com a instalação atual do Recomp Save Sync.');

  Intro := TLabel.Create(ChoicePage);
  Intro.Parent := ChoicePage.Surface;
  Intro.Caption := 'Foi encontrada a versão ' + InstalledVersion + ' do Recomp Save Sync neste PC.' + #13#10 +
    'Escolha o que fazer com ela:';
  Intro.Left := ScaleX(0);
  Intro.Top := ScaleY(0);
  Intro.Width := ScaleX(411);
  Intro.Height := ScaleY(28);
  Intro.AutoSize := False;
  Intro.WordWrap := True;

  RadioRemove := TRadioButton.Create(ChoicePage);
  RadioRemove.Parent := ChoicePage.Surface;
  RadioRemove.Caption := 'Remover a versão atual';
  RadioRemove.Left := ScaleX(0);
  RadioRemove.Top := ScaleY(32);
  RadioRemove.Width := ScaleX(411);
  RadioRemove.Height := ScaleY(17);
  RadioRemove.TabOrder := 0;
  RadioRemove.Checked := False;

  DescRemove := TLabel.Create(ChoicePage);
  DescRemove.Parent := ChoicePage.Surface;
  DescRemove.Caption := 'Desinstala o Recomp Save Sync e termina o instalador sem instalar nada. Os saves e os backups em %APPDATA% não são apagados.';
  DescRemove.Left := ScaleX(16);
  DescRemove.Top := ScaleY(50);
  DescRemove.Width := ScaleX(395);
  DescRemove.Height := ScaleY(26);
  DescRemove.AutoSize := False;
  DescRemove.WordWrap := True;

  RadioKeep := TRadioButton.Create(ChoicePage);
  RadioKeep.Parent := ChoicePage.Surface;
  RadioKeep.Caption := 'Instalar a versão {#MyAppVersion} mantendo as configurações';
  RadioKeep.Left := ScaleX(0);
  RadioKeep.Top := ScaleY(80);
  RadioKeep.Width := ScaleX(411);
  RadioKeep.Height := ScaleY(17);
  RadioKeep.TabOrder := 1;
  RadioKeep.Checked := True;

  DescKeep := TLabel.Create(ChoicePage);
  DescKeep.Parent := ChoicePage.Surface;
  DescKeep.Caption := 'Instala a versão {#MyAppVersion} na mesma pasta. A configuração, os jogos, os saves e os backups ficam como estão (é feita uma cópia de segurança da configuração).';
  DescKeep.Left := ScaleX(16);
  DescKeep.Top := ScaleY(98);
  DescKeep.Width := ScaleX(395);
  DescKeep.Height := ScaleY(26);
  DescKeep.AutoSize := False;
  DescKeep.WordWrap := True;

  RadioClean := TRadioButton.Create(ChoicePage);
  RadioClean.Parent := ChoicePage.Surface;
  RadioClean.Caption := 'Instalação limpa (sem manter as configurações)';
  RadioClean.Left := ScaleX(0);
  RadioClean.Top := ScaleY(128);
  RadioClean.Width := ScaleX(411);
  RadioClean.Height := ScaleY(17);
  RadioClean.TabOrder := 2;
  RadioClean.Checked := False;

  DescClean := TLabel.Create(ChoicePage);
  DescClean.Parent := ChoicePage.Surface;
  DescClean.Caption := 'Instala a versão {#MyAppVersion} do zero e apaga o config.json (configuração e lista de jogos). Os saves em store/ e os backups são MANTIDOS — e fica uma cópia de segurança do config antigo. Depois será preciso emparelhar o celular outra vez (novo token).';
  DescClean.Left := ScaleX(16);
  DescClean.Top := ScaleY(146);
  DescClean.Width := ScaleX(395);
  DescClean.Height := ScaleY(40);
  DescClean.AutoSize := False;
  DescClean.WordWrap := True;

  RadioRepair := TRadioButton.Create(ChoicePage);
  RadioRepair.Parent := ChoicePage.Surface;
  RadioRepair.Caption := 'Reparar a instalação atual';
  RadioRepair.Left := ScaleX(0);
  RadioRepair.Top := ScaleY(190);
  RadioRepair.Width := ScaleX(411);
  RadioRepair.Height := ScaleY(17);
  RadioRepair.TabOrder := 3;
  RadioRepair.Checked := False;

  DescRepair := TLabel.Create(ChoicePage);
  DescRepair.Parent := ChoicePage.Surface;
  DescRepair.Caption := 'Reinstala os ficheiros da versão {#MyAppVersion} por cima da instalação atual, mantendo a configuração. Use se o app não abre ou se faltam ficheiros.';
  DescRepair.Left := ScaleX(16);
  DescRepair.Top := ScaleY(208);
  DescRepair.Width := ScaleX(395);
  DescRepair.Height := ScaleY(26);
  DescRepair.AutoSize := False;
  DescRepair.WordWrap := True;
end;

// "Avançar" na página de escolha: guarda a opção escolhida e, se for
// "Remover", corre o desinstalador existente (silencioso) e sai do
// setup sem instalar nada. Se o desinstalador não for encontrado ou
// falhar, fica na página para o utilizador escolher outra opção.
// O fecho não pede confirmação (ver CancelButtonClick /
// RemoveAndExit). Numa instalação silenciosa esta função também é
// chamada, mas os botões estão na omissão (manter as configurações).
function NextButtonClick(CurPageID: Integer): Boolean;
var
  Uninstaller: String;
  ResultCode: Integer;
begin
  Result := True;
  if Assigned(ChoicePage) and (CurPageID = ChoicePage.ID) then
  begin
    if RadioKeep.Checked then
      InstallChoice := ChoiceKeep
    else if RadioClean.Checked then
      InstallChoice := ChoiceClean
    else if RadioRepair.Checked then
      InstallChoice := ChoiceRepair
    else
      InstallChoice := ChoiceRemove;
    if InstallChoice = ChoiceRemove then
    begin
      Uninstaller := GetInstalledDir() + '\unins000.exe';
      if not FileExists(Uninstaller) then
      begin
        MsgBox('Não encontrei o desinstalador da versão atual (' + Uninstaller + ').' + #13#10 +
          'Escolha outra opção ou remova a versão atual no Painel de Controlo.',
          mbError, MB_OK);
        Result := False;
        Exit;
      end;
      if not Exec(Uninstaller, '/SILENT', '', SW_SHOW, ewWaitUntilTerminated, ResultCode) then
      begin
        MsgBox('Não consegui correr o desinstalador da versão atual.' + #13#10 +
          'Escolha outra opção ou remova a versão atual no Painel de Controlo.',
          mbError, MB_OK);
        Result := False;
      end
      else if ResultCode <> 0 then
      begin
        MsgBox('A remoção da versão atual terminou com um erro (código ' + IntToStr(ResultCode) + ').' + #13#10 +
          'Escolha outra opção ou remova a versão atual no Painel de Controlo.',
          mbError, MB_OK);
        Result := False;
      end
      else
      begin
        MsgBox('A versão ' + InstalledVersion + ' do Recomp Save Sync foi removida deste PC.' + #13#10 +
          'O instalador vai fechar sem instalar nada.',
          mbInformation, MB_OK);
        RemoveAndExit := True;
        WizardForm.Close;
        Result := False;
      end;
    end;
  end;
end;

// O fecho do assistente pede confirmação ("Sair do instalador?"),
// exceto quando a opção "Remover" já correu o desinstalador e o
// setup está a sair por si (RemoveAndExit) — aí sai direto, sem
// perguntar outra vez.
procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := not RemoveAndExit;
end;

// Backup do config.json antes de instalar:
// se já existir um config.json no AppData, copia-o para
// config.json.bak.<data-hora> (ex.: config.json.bak.2026-12-05_183000)
// na mesma pasta, por precaução. Corre no início da instalação
// (ssInstall), antes de [InstallDelete] e de [Files] — por isso,
// mesmo que a instalação falhe a meio, a config antiga continua
// guardada. Nunca apaga nem substitui nada: só COPIA. Na instalação
// limpa, este backup corre na mesma (ver DeleteConfig) — a
// configuração antiga fica guardada, só deixa de ser a ativa.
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

// Instalação limpa: apaga SÓ o config.json no AppData (configuração
// e lista de jogos). Os saves em store/, os backups em
// save-backups/, os config.json.bak.* e a cache de capas ficam.
// Corre no início da instalação (ssInstall), DEPOIS do
// BackupConfig() — por isso a configuração antiga fica sempre
// guardada num config.json.bak.<data-hora>. Na primeira execução, o
// app cria um config.json novo (com um token novo — é preciso
// emparelhar o celular outra vez).
procedure DeleteConfig();
var
  ConfigPath: String;
begin
  ConfigPath := ExpandConstant('{userappdata}\Recomp Save Sync\config.json');
  if FileExists(ConfigPath) then
  begin
    if DeleteFile(ConfigPath) then
      Log('Instalacao limpa: config.json apagado (' + ConfigPath + ')')
    else
      Log('AVISO: instalacao limpa nao conseguiu apagar ' + ConfigPath);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    BackupConfig();
    if InstallChoice = ChoiceClean then
      DeleteConfig();
  end;
end;

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
