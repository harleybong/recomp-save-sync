<p align="center">
  <h1 align="center">Recomp Save Sync</h1>
  <h3 align="center">Feche o jogo no PC. Continue no celular.</h3>
</p>

<p align="center">
  Sincroniza os saves dos seus jogos recompilados entre o PC (Windows) e o celular (Android), só na rede local.<br>
  Sem nuvem, sem conta, sem complicação. Gratuito e de código aberto.
</p>

<p align="center">
  <a href="https://github.com/harleybong/recomp-save-sync/releases/latest"><img src="https://img.shields.io/github/v/release/harleybong/recomp-save-sync?label=vers%C3%A3o&color=2563EB" alt="Última versão"></a>
  <a href="https://github.com/harleybong/recomp-save-sync/releases"><img src="https://img.shields.io/github/downloads/harleybong/recomp-save-sync/total?color=2563EB" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/harleybong/recomp-save-sync?color=2563EB" alt="Licença: MIT"></a>
</p>

<p align="center">
  <b>Windows</b> · <b>Android</b><br>
  <sub>Para jogos recompilados que têm versão de PC e de Android, com save compatível entre as duas.</sub>
</p>

<div align="center">

**[Baixar](#baixar)** · [O que você ganha](#o-que-você-ganha) · [Comece em 3 passos](#comece-em-3-passos) · [Como funciona](#como-funciona) · [Jogos](#jogos) · [Apoie o projeto](#apoie-o-projeto)

</div>

<p align="center">
  <img src="screenshots/windows-escuro.png" width="420" alt="Recomp Save Sync no Windows, tema escuro">
  <img src="screenshots/windows-claro.png" width="420" alt="Recomp Save Sync no Windows, tema claro">
</p>

<p align="center">
  <img src="screenshots/android-inicio.jpg" width="260" alt="Recomp Save Sync no Android, tela inicial">
  <img src="screenshots/android-configuracoes.jpg" width="260" alt="Recomp Save Sync no Android, tela de configurações">
</p>

## O que você ganha

<table>
  <tr>
    <td width="33%" valign="top"><h4>Sync automático de verdade</h4>O save vai sozinho quando o jogo fecha, quando um arquivo muda na pasta do save ou quando o celular encontra o PC na rede. Você não precisa lembrar de nada.</td>
    <td width="33%" valign="top"><h4>Seu save sempre protegido</h4>Backup com data e hora antes de sobrescrever, comparação por SHA-256 e o save mais recente vence. No primeiro sync de cada jogo, você escolhe de qual aparelho vem o save.</td>
    <td width="33%" valign="top"><h4>Sem nuvem, sem conta</h4>Tudo acontece na sua rede local, direto entre o PC e o celular. Nenhum dado seu sai de casa.</td>
  </tr>
  <tr>
    <td valign="top"><h4>Bateria em primeiro lugar</h4>Modo só manual, que não deixa nada rodando em segundo plano; modo só o PC dispara o sync; e pausa fora da Wi-Fi permitida. Você escolhe quanto o app trabalha.</td>
    <td valign="top"><h4>Multi-jogo</h4>Wind Waker HD e Breath of the Wild já vêm configurados, e o catálogo Recompa traz centenas de jogos para escolher, com capa e busca. Qualquer outro recomp com save compatível entra como um novo perfil.</td>
    <td valign="top"><h4>Interface limpa</h4>Cartões com a capa do jogo, barra flutuante de navegação, tema claro e escuro, em português, inglês e espanhol.</td>
  </tr>
</table>

## Comece em 3 passos

1. **No celular:** instale o Shizuku e o APK. O Shizuku vem incluído no app, é só tocar em instalar. Depois conceda a permissão ao Shizuku e o acesso de uso.
2. **No PC:** instale o Recomp Save Sync pelo instalador e deixe-o rodando. Anote o IP e o token que aparecem na janela.
3. **Ligue os dois:** no celular, em Ligação, procure o PC na rede (ou digite o IP) e cole o token. Pronto — feche o jogo num lado e continue no outro.

## Como funciona

Regra de ouro: nunca sincronizar enquanto o jogo estiver aberto em qualquer dos lados, e nunca ao abrir o app. O sync acontece quando o jogo fecha, quando o save muda ou quando os aparelhos se encontram na rede. Tem também o botão **Sincronizar agora** nos dois lados, que é recusado com o jogo aberto.

Em todo sync: backup com data e hora antes de sobrescrever, comparação por SHA-256 (se o arquivo é igual, nada a fazer) e o save mais recente vence.

## Jogos

- **The Legend of Zelda: The Wind Waker HD Recomp** — verificado, save compatível entre PC e Android.
- **The Legend of Zelda: Breath of the Wild** (Savage Wind / BOTWRecomp) — perfil incluído; confirme a pasta do save no Android antes do primeiro sync.
- **Catálogo Recompa** — centenas de jogos para escolher na tela Escolher jogo, com capa, busca e selo de verificado.
- **Qualquer outro recomp** com save compatível entre PC e Android entra como um perfil novo: é só informar os caminhos do save nos dois lados.

> Nenhum arquivo do jogo está incluído aqui — sem dumps, sem chaves. Você usa a sua própria cópia do jogo.

## Baixar

[**Baixar a versão mais recente**](https://github.com/harleybong/recomp-save-sync/releases/latest) — APK para Android e instalador para Windows. O app avisa quando sai uma atualização nova e atualiza sem perder seus dados.

## Novidades na 4.1.0

- Correção da abertura no PC: uma segunda abertura automática ou do instalador não traz mais a janela para a frente quando o app deve ficar escondido na bandeja. Abrir pelo atalho continua trazendo a janela existente.
- Conflito com escolha manual: se o mesmo save mudar no PC e no celular desde o último sync, nada é sobrescrito sozinho. A prévia mostra os dois lados e você escolhe qual vence, com backup do outro.
- Prévia do sync no menu de cada jogo, no PC e no celular, mostrando o que sobe, o que desce e o que já está igual antes de gravar.
- Diagnóstico de conexão na Ligação dos dois lados, sem mostrar token nem conteúdo dos saves.
- Capas mais rápidas no PC, menos trabalho repetido em segundo plano e abertura do celular mais enxuta.

## Novidades na 4.0.0

- Nova aparência Vidro (Liquid Glass) no PC e no celular, com escolha nos Ajustes entre Normal e Vidro. O tema normal continua igual e volta ao escolher Normal.
- O instalador do Windows pergunta se a instalação é só para o usuário atual ou para todos os usuários, nos três idiomas. A atualização dentro do app respeita o escopo já instalado, sem trocar de escopo nem duplicar a instalação.
- O celular abre mais rápido depois de instalar, com o perfil de abertura compilado na instalação, e o pacote final ficou menor e mais enxuto.
- Sincronização mais leve: a mesma conexão é reaproveitada durante a rodada, sem repetir envios.
- Limpeza do código antigo em Python, que já não era usado. A sincronização continua igual: rede local, backup antes de gravar e nunca com o jogo aberto.

## Novidades na 3.0.5

- Correção da janela transparente no PC: vigia permanente fora da interface impõe fechar e minimizar para a bandeja sem moldura, e restaurar redesenha o conteúdo inteiro.

## Novidades na 3.0.4

- Correção da publicação no PC: o instalador volta a sair junto do APK e do programa, com o nome da versão certo.
- Correção de janela transparente fantasma no PC, já preparada na 3.0.3.

## Novidades na 3.0.3

- Correção de janela transparente fantasma no PC: janelas auxiliares do app agora são escondidas pelo padrão completo, com o app aberto e na bandeja, e a área de trabalho fica limpa ao fechar, minimizar e trocar de tela.

## Novidades na 3.0.2

- Todo painel que abre sobre a tela, como Escolher jogo, agora tem um X visível no canto para fechar, no PC e no celular.

## Novidades na 3.0.1

- Correção da interface do PC: textos sem quebra letra por letra e capas dos jogos em alta resolução.
- No celular, a Ligação fica na barra debaixo e tem a opção de sincronizar só em redes Wi-Fi específicas, escolhidas pelo nome.
- O Registro abre curto nos dois lados, com botão para ver o registro inteiro.

## Novidades na 3.0.0

- Interface nova e limpa no PC e no celular, com temas claro, escuro e OLED.
- A tela inicial mostra o estado da sincronização, a atividade recente e o botão de sincronizar. Os jogos ficam em Meus jogos.
- No celular, barra inferior que mostra só o que faz sentido no momento, interface para tablet e voltar navegando dentro do app.
- Português, inglês e espanhol completos nos dois lados, incluindo avisos e notificações.
- Otimizações de velocidade, memória e bateria nos dois lados. A sincronização continua igual: rede local, backup antes de gravar e nunca com o jogo aberto.

## Novidades na 2.0.5

- A lista Escolher jogo ficou mais rápida para abrir, buscar e rolar, no PC e no celular, mesmo com centenas de jogos no catálogo.
- Quando o catálogo não muda, o app reaproveita o que já baixou em vez de baixar tudo de novo.
- A sincronização, as telas e as configurações continuam iguais.

## Novidades na 2.0.4

- Versão de otimização interna: menos trabalho repetido em segundo plano e na montagem da lista de jogos.
- A sincronização, as telas e as configurações continuam iguais.

## Novidades na 2.0.3

- Versão de otimização: o app ficou mais leve no PC e no celular, com arquivos de instalação menores e um pouco mais de velocidade.
- Menor uso de memória no cálculo que compara os saves.

## Novidades na 2.0.2

- Correção do “Iniciar minimizado” no Windows: o app agora abre escondido na bandeja sem piscar a janela — antes, a janela aparecia sempre no arranque, mesmo com a opção ligada ou pelo arranque com o Windows.
- Limpeza do código antigo: saíram menções pessoais dos comentários e dos testes da versão antiga em Python (o app em Rust já estava limpo).

## Novidades na 2.0.1

- Nova opção “Iniciar minimizado” no Windows: em Configurações, o app passa a abrir escondido na bandeja do sistema, sem abrir a janela.

## Novidades na 2.0

- Reescrito em Rust: o app ficou bem mais leve e rápido, no PC e no celular, com o mesmo comportamento de antes.
- O Windows ganhou a mesma cara do Android: cartões com a capa do jogo, navegação lateral e temas claro e escuro.
- A capa do jogo agora vem do catálogo Recompa e aparece no cartão de cada jogo.
- O botão Abrir na bandeja do Windows voltou a funcionar: o app reaparece quando você clica nele.
- O instalador pergunta o que fazer quando já existe uma versão instalada: manter as configurações, instalar do zero (mantendo saves e backups), reparar ou remover a versão atual.
- O botão de apagar o registro no Android agora limpa o registro todo — antes ele só apagava o registro de erro.
- O núcleo de sincronização do Android também é Rust agora, com a mesma interface de antes.

## Novidades na 1.1.11

- A barra de navegação agora fica fixa embaixo da tela: o conteúdo rola só até ela e nada fica coberto, em qualquer aparelho e tamanho de fonte.

## Novidades na 1.1.10

- Botão **Apoie o projeto** no fim das telas: se o app te ajuda, dá para pagar um café para o desenvolvedor no Ko-fi.
- Correção da barra flutuante, que cobria o fim das telas.
- Log mais enxuto: só as últimas 300 linhas e só eventos relevantes.

## Apoie o projeto

O Recomp Save Sync é gratuito e feito por uma pessoa só. Se ele te ajuda, considere [pagar um café no Ko-fi](https://ko-fi.com/harleynascimento).

## Limitações

- Cada jogo precisa do perfil com os caminhos certos do save; o app não descobre sozinho onde outro jogo guarda o save.
- Os relógios do PC e do celular precisam estar certos, porque o save mais recente é decidido pela data de modificação.
- A descoberta automática pode não funcionar em alguns roteadores (rede de convidados, ponto de acesso isolado) — nesse caso, use o IP manual.
- No Android, se o sistema encerrar o serviço em segundo plano, o sync automático ao fechar o jogo para até o app abrir de novo; o botão manual continua funcionando.

## Para desenvolvedores

Detalhes de compilação em `rust/README.md` e `android/README.md`. Licença MIT (`LICENSE`).

