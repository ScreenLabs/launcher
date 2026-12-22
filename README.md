# Péricles

Launcher de Minecraft do Screen. O Péricles é o slime amarelo do ícone. Abre o jogo já com o pack do servidor (Fabric,
Simple Voice Chat e o servidor `redescreen.com` na lista), deixa criar várias
instâncias do jogo, cada uma com a própria versão, e somar mods do Modrinth por
cima.

**Não é um produto oficial do Minecraft. Não é aprovado nem associado à Mojang
ou à Microsoft.** Para jogar é preciso entrar com uma conta Microsoft que tenha o
Minecraft: Java Edition. Não há modo offline.

É um protótipo: um programa só, e no Windows há um instalador (veja
[Instalar no Windows](#instalar-no-windows)). Ele se atualiza sozinho e busca o
pack em vigor ao abrir (veja [Releases e atualização](#releases-e-atualização)).

## In English

Péricles is an independent, third-party Minecraft: Java Edition launcher made by
Screen, a Brazilian Minecraft server (`redescreen.com`). It manages separate game
instances and installs mods, resource packs and shaders from Modrinth and
CurseForge.

**NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR
MICROSOFT.**

How sign-in works:

1. The player signs in on Microsoft's own page, in the system browser (OAuth 2.0
   authorization code flow with PKCE, answered on `http://localhost:3160/auth`).
   The launcher never sees the password.
2. The launcher uses its own Azure application ID, and exchanges the Microsoft
   token for Xbox Live, XSTS and Minecraft services tokens.
3. It asks `api.minecraftservices.com/minecraft/profile` for the player's profile.
   An account without Minecraft: Java Edition is refused and is not saved.
4. The game only starts with the session of an account that went through these
   steps. There are no offline, demo or nickname-only accounts, in release or in
   development builds, and no alternative authentication service.

Tokens are kept in the operating system's credential store (Windows Credential
Manager, macOS Keychain or Secret Service on Linux) and are sent only to
Microsoft, Xbox and Minecraft services and to the game itself. The game files are
downloaded from Mojang's servers, or copied from another launcher on the same
computer when their hashes match; this repository and its releases contain none.
The Skins screen shows and selects only the skins and official capes of the
signed-in account, through the official Minecraft services.

The code of the sign-in is in [`crates/auth`](crates/auth) and
[`crates/launcher/src/account.rs`](crates/launcher/src/account.rs).

## Demonstração

### Launcher

![Tela Início com a última instância, os lugares recentes e as instâncias](docs/capturas/inicio.png)

<details>
<summary>Ver a entrada com a conta Microsoft</summary>

![Tela Início sem conta, com o botão Entrar com Microsoft](docs/capturas/entrar.png)

</details>

<details>
<summary>Ver as abas Mods, Texturas e Shaders</summary>

![Busca de mods de Fabric no Modrinth](docs/capturas/mods-busca.png)

![Busca de pacotes de recursos na aba Texturas](docs/capturas/texturas-busca.png)

![Busca de shaders compatíveis com Iris](docs/capturas/shaders-busca.png)

</details>

### Menu dentro do Minecraft

![O menu do Screen com o portal, a skin e o Péricles](docs/capturas/pericles-menu.png)

<details>
<summary>Ver o menu compacto</summary>

![O mesmo menu na menor janela](docs/capturas/pericles-menu-320.png)

</details>

## O que ele faz

- Abre no **Início**: a última instância jogada com o botão **Jogar**, os
  últimos mundos e servidores de todas as instâncias (até seis) e cada
  instância com o seu botão de jogar. Clicar num mundo ou servidor abre o jogo
  direto nele, a partir do Minecraft 1.20. Os servidores vêm do log do jogo e
  ficam em `recent.json`, na pasta de dados; nada disso sai do seu computador.
- Tem instâncias, como o Prism: cada uma é um jogo separado, com nome, versão
  do Minecraft, mods, texturas, shaders, mundos e opções próprios. Na barra
  lateral, use o **+** ao lado de **Instâncias** para criar uma ou clique no
  título para ver a lista completa. Clique no nome de uma instância para
  acessar o botão **Jogar** e gerenciar os
  mods, as texturas, os shaders, os mundos e os ajustes dela.
- Na aba **Ajustes** de cada instância dá para trocar o nome, a memória e o
  ícone (cinco prontos, ou uma imagem sua por **Escolher imagem…** ou arrastando
  o arquivo), escolher o modloader, pôr flags da JVM, exportar, abrir a pasta e apagar.
- O modloader pode ser **Fabric**, **Forge**, **NeoForge** ou **Vanilla** (sem
  mods), na criação ou depois. Ao trocar, cada mod do Modrinth ou CurseForge vai
  para a versão feita para o novo; o que não tiver fica de fora e volta se você
  trocar de novo. Um `.jar` seu que não serve é desligado, não apagado. Os mods
  do pack são só de Fabric. O Forge e o NeoForge usam o instalador oficial, uma
  vez por versão, e a instância fica na versão deles com que abriu até você
  clicar em **Buscar atualizações**.
- As **flags da JVM** entram depois da memória, então um `-Xmx` seu vale mais. O
  que impediria o jogo de abrir (`-jar`, `-cp`…) é recusado.
- **Exportar…** gera um `.zip` (`pericles-o-launcher-<nome>.zip`) com o que você escolher: mods, texturas,
  shaders, mundos, servidores e opções. Outra pessoa usa **Importar**, na janela
  de nova instância (o **+** do menu) ou na lista de instâncias. Mods, texturas e shaders dos sites vão como lista e são
  baixados do outro lado; só os seus arquivos vão dentro do `.zip`. Memória, flags e tempo de jogo não
  vão. Importe só de quem você confia: mods são programas.
- A aba **Jogo rápido** é a primeira de cada instância: mundos de um lado,
  servidores do outro, cada um com busca e um botão que abre o jogo direto
  nele (a partir do Minecraft 1.20; antes disso o jogo abre no menu). Cada
  servidor mostra a mensagem dele com a fonte do jogo, os jogadores e o ping.
  Com o jogo fechado, arraste um servidor ou use as setas para mudar a ordem.
  A lista é a mesma do menu Multijogador do Minecraft, que é onde se adiciona,
  edita ou remove um servidor. Em cima ficam o tempo da sessão atual e o total jogado.
  A contagem começa na versão 0.5.4 e o total é salvo quando o jogo fecha.
- Uma instância pode ser de qualquer release do Minecraft a partir da 1.19 que
  o Fabric marca como estável. Ligue **Mostrar snapshots** na janela de criar
  para ver também snapshots, pre-releases e release candidates com Fabric. O pack do servidor só entra nas versões que ele
  lista (veja [O pack](#o-pack)): fora delas a instância começa só com o
  Fabric, o Screen não é posto na lista de servidores e o jogo abre no
  menu.
- O launcher começa sem nenhuma instância e não cria nenhuma sozinho: o
  Início pede para criar a primeira. A janela já vem com a versão mais recente do
  Minecraft escolhida (sem contar snapshots); o nome é opcional e, sem ele, a instância fica com o nome da
  versão. Dois nomes iguais não são aceitos. Se o pack mudar de versão, as suas instâncias ficam como estão;
  para jogar na versão nova, crie outra. Todas podem ser apagadas.
- Apagar uma instância apaga a pasta dela inteira, depois de uma confirmação
  que diz quantos mundos vão junto, e só com o jogo dela fechado.
- Quem já usava o launcher não perde nada: as pastas de jogo de antes (uma por
  versão) viram instâncias chamadas `Minecraft <versão>`, no mesmo lugar, com
  os mods que tinham sido adicionados.
- Guarda várias contas, e a marcada é a que o botão Jogar usa. Todas são
  contas Microsoft que têm o Minecraft: Java Edition: sem isso o jogo não abre.
  O token fica no cofre de senhas do sistema, nunca em arquivo. As contas offline
  que existiam até a 0.6.0 somem da lista ao atualizar; as instâncias, os mundos e
  os mods ficam. O launcher não tem botão para remover uma conta.
- Mostra a cabeça da skin de cada conta no seletor de contas (canto de cima à
  direita) e no menu dele. Sem skin nenhuma
  fica a inicial do nome. A skin é pedida à Mojang (o uuid da conta vai na pergunta) e a cabeça fica guardada em
  `heads/` na pasta de dados, para aparecer sem rede.
- Abre vários jogos ao mesmo tempo, um por conta. Os jogos da mesma instância
  dividem opções, lista de servidores e mundos, e vale o que o último gravar.
  Um segundo jogo numa instância que já está aberta não mexe nos mods.
  Adicionar, remover e atualizar mods, texturas e shaders pede todos os jogos
  fechados.
- Baixa o Minecraft, o Java certo para a versão e o Fabric, conferindo o hash
  de cada arquivo. O download começa assim que a instância é criada, e as
  instâncias dividem esses arquivos. O que outro launcher do computador já tem
  (o oficial, Pandora, Prism, Modrinth ou CurseForge) é copiado em vez de
  baixado; as pastas deles só são lidas.
- Instala os mods do pack e os que você escolher na busca do Modrinth ou do
  CurseForge. Só aparecem mods do modloader e da versão do Minecraft da
  instância. A busca do CurseForge precisa de uma chave (veja
  [A chave do CurseForge](#a-chave-do-curseforge)).
- Qualquer mod, textura ou shader pode ser desligado sem apagar (o arquivo ganha
  `.disabled` no nome) ou excluído, os do pack também; **Trazer de volta** repõe
  os do pack. O que outro mod usa só pode ser desligado.
- **Importar**, ao lado de Modrinth e CurseForge, ou arrastar o arquivo para a tela, copia um `.jar` ou
  `.zip` seu para a instância. Mod que não é do modloader da instância ou que já está lá é recusado.
- Dentro de cada instância, as abas Mods, Texturas e Shaders têm listas de instalados e buscas
  separadas. Texturas vão para `resourcepacks/` e shaders para
  `shaderpacks/` da pasta da instância. Com um shader na lista, o
  Iris (o mod que desenha shaders) e o que ele precisa entram sozinhos nos
  mods, no Fabric e no NeoForge. O launcher só baixa: ligar a textura ou o shader é dentro do jogo, em
  Opções.
- Mostra o ícone de cada mod, textura e shader na busca e
  nos instalados. Os ícones vêm do servidor de imagens do Modrinth
  (`cdn.modrinth.com`) e ficam guardados em `icons/` na pasta de dados, para
  aparecer na hora e sem rede da próxima vez. O que não tem ícone, ou ainda
  não baixou, aparece com a inicial do nome.
- Nas instâncias do servidor, coloca o Screen na lista de servidores sem mexer
  nos outros. O jogo abre no menu: só entra direto num servidor ou mundo quando
  você clica nele no Início ou no Jogo rápido.
- Ao clicar em Jogar, abre a aba **Log ao vivo** da instância: mostra o preparo e
  depois o que o jogo escreve na hora. O log fica lá depois que o jogo fecha.
  Se o launcher fechar com um jogo aberto, o jogo continua, e o launcher o
  reencontra ao abrir de novo (as anotações ficam em `running/` na pasta de dados).
  Dá para procurar (Ctrl+F), ver só os avisos ou só os erros, copiar e
  **Baixar** o log inteiro (até as últimas 20 mil linhas) num `.txt`.
- **Skins**, no menu, mostra a skin e as capas da conta selecionada num
  boneco que gira. Escolha outra skin (as usadas e as adicionadas ficam em
  `skins/` na pasta de dados), o tipo de braço ou a capa e clique em **Usar**: só
  aí a troca vai para a Mojang.
- Não há tela de ajustes gerais. A memória é de cada instância (4096 MB por
  padrão) e o launcher baixa o Java certo para cada versão. Quem quiser trocar
  os padrões edita `memory_mb` e `java_path` no `config.json`, na pasta de dados.

Cada instância é uma pasta em `instances/`, na pasta de dados, com um
`instance.json` dentro (o nome, a versão do Minecraft, o modloader, a memória própria, as flags e o
que você adicionou do Modrinth). O nome da pasta nasce do nome da instância e
não muda mais: renomear troca só o nome que aparece. Uma pasta copiada à mão,
com o `instance.json` junto, aparece como mais uma instância; uma com o arquivo
ilegível não é listada nem mexida.

O launcher só apaga ou troca um arquivo das pastas `mods`, `resourcepacks` e
`shaderpacks` enquanto ele for, byte a byte, o arquivo que o próprio launcher
baixou. Um arquivo que você colocou ou trocou à mão fica como está, e a aba
correspondente avisa quando isso acontece. Seus servidores, mundos e opções também
não são mexidos.

## Instalar no Windows

O instalador não pede administrador nem pergunta a pasta:

- Instala em `%LOCALAPPDATA%\Programs\Screen Launcher`, só para o seu usuário.
- Cria o atalho no Menu Iniciar e, marcado por padrão, na área de trabalho. O
  launcher também aparece em "Apps instalados".
- Desinstalar remove o programa e os atalhos, mas mantém seus dados em
  `%APPDATA%\RedeScreen` (instâncias, mundos, mods).
- Instalar por cima de uma instalação existente atualiza o executável.
- Com o launcher aberto, o instalador e o desinstalador se recusam a seguir e
  pedem para fechá-lo (em modo silencioso, saem com erro sem mexer em nada).

O endereço fixo da última versão:
`https://github.com/ScreenLabs/launcher/releases/latest/download/screen-launcher-setup-windows-x64.exe`

Esse endereço vale desde a `v0.2.0`, a primeira publicada com o instalador (a
`v0.1.0` saiu sem ele).

Para gerar um instalador na mão, precisa do [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install -e --id JRSoftware.InnoSetup`):

```powershell
cargo build --release -p screen-launcher
powershell -ExecutionPolicy Bypass -File .github/scripts/installer.ps1 -Version 0.3.0 -Exe target/release/screen-launcher.exe -OutDir target/dist
```

O resultado é `target\dist\screen-launcher-setup-windows-x64.exe`. Sem o
`SCREEN_MSA_CLIENT_ID` o executável sai sem login Microsoft (veja
[O ID da Microsoft](#o-id-da-microsoft)).

## Compilar e rodar

Precisa do [Rust](https://rustup.rs) (1.88 ou mais novo). No Windows, também
das ferramentas de C++ do Visual Studio. No Linux:

```sh
sudo apt-get install libxkbcommon-dev libwayland-dev libgl1-mesa-dev libxcb1-dev
```

Depois:

```sh
cargo run                 # abre a janela
cargo test --workspace    # testes
```

Para entrar numa conta e abrir o jogo, o build precisa do ID da Microsoft (veja
[O ID da Microsoft](#o-id-da-microsoft)). Sem ele tudo compila e o resto funciona.

Pelo terminal dá para usar o mesmo núcleo sem janela:

```sh
cargo run -- ping                 # status do servidor
cargo run -- instances            # as instâncias (* marca a selecionada)
cargo run -- mods                 # o que a instância selecionada recebe
cargo run -- prepare              # baixa jogo, Java e mods, sem abrir
cargo run -- prepare criativo     # o mesmo, para outra instância
cargo run -- prepare 1.20.1       # ou para uma versão do Minecraft
cargo run -- launch               # abre o jogo no menu
cargo run -- launch --account <nome>  # abre com essa conta (padrão: a selecionada)
SCREEN_UPDATE_URL=<base> cargo run -- update   # atualiza o launcher (veja Releases e atualização)
```

`mods`, `prepare` e `launch` aceitam uma instância: o nome da pasta dela (a
primeira coluna de `instances`) ou o nome que aparece no launcher. Uma versão
do Minecraft no lugar usa a instância dessa versão e, em `prepare` e `launch`,
cria uma chamada `Minecraft <versão>` quando ainda não há nenhuma. Nada disso
muda qual é a instância selecionada.

O executável, as pastas e os arquivos publicados mantêm o nome antigo
(`screen-launcher`, `ScreenLauncher`), para quem já usa não perder nada e
continuar recebendo atualização. Os dados ficam em `%APPDATA%\RedeScreen\ScreenLauncher\data` no Windows,
`~/Library/Application Support/com.RedeScreen.ScreenLauncher` no macOS e
`~/.local/share/screenlauncher` no Linux. A variável `SCREEN_LAUNCHER_HOME`
troca essa pasta, o que serve para testar sem tocar na instalação de verdade.

Em build de desenvolvimento, `SCREEN_LAUNCHER_TAB=mods|texturas|shaders|buscar|instancias|quickplay|log|ajustes|skins`
abre a janela direto em outra tela (útil para tirar capturas).

## O pack

O pack é o arquivo [`pack/screen.json`](pack/screen.json). Ele vai embutido no
programa na hora de compilar e, a cada push no `main`, é publicado nas Releases,
que é de onde o launcher dos jogadores lê (veja
[Releases e atualização](#releases-e-atualização)). O build de desenvolvimento
usa sempre o embutido, então o que você editar aqui é o que `cargo run` abre.

```json
{
  "format": 1,
  "name": "Screen",
  "server": { "name": "Rede Screen", "address": "redescreen.com" },
  "loader": "fabric",
  "default_version": "1.21.11",
  "versions": ["1.21.11", "26.4", "26.4.1"],
  "mods": [
    { "modrinth": "simple-voice-chat" },
    { "modrinth": "fabric-api", "minecraft": ["1.21.11"] }
  ]
}
```

- `versions` são as versões do Minecraft em que o pack vale: uma instância de
  uma delas recebe os mods e o servidor do Screen, e as outras não recebem nada
  do pack. `default_version` é a da instância que o launcher cria para o Screen.
  Para o pack valer em outra versão, acrescente aqui e confira com
  `cargo run -- prepare <versão>` se todos os mods do pack têm build para ela.
  Tirar uma versão daqui não apaga nada de ninguém: as instâncias dela seguem
  existindo, sem o pack.
- `mods` são projetos do Modrinth (slug ou id). O launcher escolhe o build mais
  novo para a versão do jogo (release, senão beta) e guarda a escolha em
  `pack.lock.json` na pasta da instância. Para fixar um build, use
  `{ "modrinth": "simple-voice-chat", "version": "fabric-1.21.11-2.6.22" }`
  (o número da versão, como aparece no Modrinth).
- `"minecraft": [...]` num mod limita em quais versões do jogo ele entra. Sem
  isso ele entra em todas. O pack base inclui Fabric API na 1.21.11. Ao montar a
  release com os três JARs, o CI inclui Fabric API também na 26.4 e na 26.4.1.
- Um mod que não está no Modrinth entra por endereço direto, com `url`,
  `sha1`, `filename`, `name`, `version` e, se quiser, `minecraft`. É assim que
  o [mod do Screen](#o-mod) entra, a partir das Releases deste repositório.
  O endereço precisa ser `https`, público e fixo para aquele arquivo: o
  launcher confere o SHA-1 e recusa arquivos diferentes. A cada release, o CI
  gera uma entrada `Screen` para cada versão do jogo a partir do pack base. Esse
  nome não muda, porque é por ele que o launcher lembra quem tirou ou desligou o
  mod; na tela, o jogador vê **Péricles**.
- Os mods do Modrinth são sempre baixados de lá na máquina do jogador. O `.jar`
  do Simple Voice Chat não pode ser redistribuído (licença "All Rights
  Reserved"), então ele nunca entra no repositório nem no executável.

## O mod

A pasta [`mod/`](mod) tem um mod de Fabric para **1.21.11, 26.4 e 26.4.1**, o
Péricles. Ele troca o menu principal por uma vista do portal do Screen em
tela cheia e traz recursos para usar durante o jogo. Por dentro o id continua
`screen`, e os jars, `screen-<versão>.jar`.

- **Jogar no Screen** entra no servidor como quem clica nele na lista, com o pack
  de texturas do servidor já aceito.
- A contagem de jogadores dentro do botão de jogar é atualizada a cada 30 s.
- Um jogador, Multijogador, Opções e Sair abrem as telas normais do jogo. O
  aviso de copyright da Mojang continua no rodapé e abre os créditos.
- Ao sair do servidor do Screen, o jogo volta para este menu, e não para a
  lista de servidores. Saindo de outro servidor, nada muda.
- Enter com o menu recém-aberto já aciona Jogar.
- Se o menu der erro ao montar, desenhar ou atualizar, o jogo volta ao menu
  padrão e o mod não tenta de novo até reiniciar. O erro fica no log com "O menu
  do Screen falhou".

O endereço, o nome do servidor e os atalhos ficam em
[`mod/src/main/resources/screen.json`](mod/src/main/resources/screen.json),
dentro do jar. O mod inclui as fontes, o logo e a imagem do portal.

### Recursos do Péricles

O slime mora no menu, ao lado da skin: pisca, pula no clique e fala. A linha
**Péricles, o mod** abre o painel que liga, desliga e ajusta o resto, em qualquer
mundo ou servidor. Durante o jogo ele abre pelo botão de mesmo nome no menu do Esc
ou com Shift direito:

| Recurso | Como usar | Começa |
|---|---|---|
| HUD | FPS, ping, coordenadas, armadura (com a durabilidade da ferramenta na mão), efeitos e teclas; **Editar** abre o editor, para arrastar cada peça e mudar as cores dela | desligado |
| Zoom | segure C; a roda do mouse vai de 2x a 10x, a força aparece embaixo da mira e o mouse fica mais lento junto | ligado, 4x |
| Aviso de chat | destaca o seu nick e toca um som quando alguém cita você; a sua própria mensagem e os avisos do jogo não contam | ligado |
| Atalhos do Screen | segure o botão do meio do mouse no Screen, aponte e solte; soltar no meio ou Esc não manda nada. Um toque rápido continua escolhendo o bloco. **Editar** monta a roda | ligado |

![O painel do Péricles aberto dentro do jogo](docs/capturas/pericles-painel.png)

![O botão do Péricles no menu do Esc](docs/capturas/pericles-esc.png)

![O HUD na tela](docs/capturas/pericles-hud.png)

![As cores de uma peça no editor do HUD](docs/capturas/pericles-cores.png)

![A roda de atalhos do Screen](docs/capturas/pericles-roda.png)

![A tela que monta a roda de atalhos](docs/capturas/pericles-atalhos.png)

- A tecla do zoom e a dos atalhos são trocadas com um clique nelas, no painel,
  e aceitam botões do mouse. Também estão em Opções, Controles, na categoria
  **Péricles**.
- Cada peça do HUD tem duas cores, como os números e as letras das coordenadas.
  **Mudar as cores**, no editor, mostra uma paleta e aceita um código como
  `#FF9F1A`. O botão **RGB** troca a cor parada por todas elas, correndo devagar numa
  onda. Avisos continuam em amarelo e vermelho: ping alto, item quase
  quebrando e efeito acabando.
- O botão do menu do Esc fica embaixo dos botões do jogo. Sem espaço ali, vai para
  um canto livre.
- O HUD some com F1, com o F3 aberto e fora de um mundo. As coordenadas também
  somem quando o servidor pede para escondê-las do F3.
- As escolhas ficam em `config/pericles.json`, na pasta da instância. Campo
  errado ou número fora da faixa vale o padrão. Um arquivo quebrado vai para
  `pericles.json.bad` antes de ser trocado por um novo.
- Se um recurso der erro, só ele é desligado até reiniciar. O painel mostra
  "Falhou; volta ao reiniciar o jogo" e o log diz "O recurso … do Péricles
  falhou".

Em **Editar**, o jogador escolhe quantos atalhos tem (de um a oito), a ordem, e
o nome (até 16 letras), o comando e o ícone de cada um; qualquer item do jogo
serve de ícone. Vale na hora e fica em `config/pericles.json`. Um atalho sem
comando não é guardado, e a tela avisa antes de fechar.

Quem não mexe usa os do `screen.json`, que vêm no jar. Desses, os que o servidor
atual não oferece ao jogador ficam apagados; os que o jogador escreveu valem
sempre:

```json
"shortcuts": [
  { "label": "Spawn", "command": "spawn", "icon": "compass" },
  { "label": "Loja", "command": "loja", "icon": "emerald" }
]
```

### Entrar no servidor

- **Jogar no Screen** entra com o Screen da lista de servidores do jogador, se ele
  estiver lá, e manda ao servidor o mesmo que a lista manda.
- Um keep-alive que chega ao entrar ou mudar de servidor, no instante em que o jogo troca de
  protocolo, derrubava a conexão com "Pipeline has no outbound protocol
  configured". Desde a 0.4.1 a resposta espera a troca acabar. Vale para qualquer
  servidor e qualquer jeito de entrar.
- Quando o servidor recusa a entrada, o motivo vai para o log: "Entrada no
  servidor recusada: …".

### Telas do servidor

Desde a 0.2.0 o mod também desenha as telas que o servidor abre (loja, kits,
confirmações), no lugar da dialog do jogo. O plugin `resourcepack` do servidor já
calcula onde fica cada peça da tela; para quem entra com o mod ele manda essa
lista pronta e o mod pinta com as fontes do pack de texturas do servidor:

- Ao entrar, o mod se apresenta no canal `screen:hello` (protocolo 1 e a versão
  do mod), e só para servidor que anuncia esse canal. Nos outros nada é
  enviado e tudo segue como no jogo sem mod. (O jogo avisa a todo servidor
  quais canais o cliente escuta, e `screen:ui` está na lista; uma tela mandada
  por qualquer servidor passa pelas mesmas checagens.)
- A tela chega pelo canal `screen:ui`: peças (texto do pack, retângulos,
  cabeça de jogador, item, sprite), áreas clicáveis com tooltip e o título. O
  mod centraliza, rola com a roda do mouse quando a tela é mais alta que a
  janela, destaca a área sob o mouse e mostra o tooltip.
- Clique em botão do servidor volta pelo mesmo canal (token da tela + número
  da área); comando, link e copiar são feitos pelo próprio jogo, com as mesmas
  confirmações de um clique no chat. Sugestão de comando não faz nada fora do
  chat (na dialog também não).
- Esc fecha e avisa o servidor. Quando o servidor marca a tela como "não fecha
  com Esc", o Esc abre o mesmo aviso das dialogs do jogo, com Sair do servidor
  e Voltar: o jogador nunca fica preso numa tela.
- Se outra tela entra por cima (uma dialog de outro plugin) e depois devolve a
  do mod, ela sai sozinha: o servidor já foi avisado de que fechou, e os botões
  não responderiam mais.
- Mensagem fora do formato (cortada, com sobra, acima dos limites, índice que
  não existe) é recusada inteira e fica no log com "Mensagem de tela
  recusada"; o jogo segue. Erro ao pintar fecha a tela e também vai para o log.
- Tela com campos de texto, com item do jogo no corpo ou com botões no rodapé
  continua na dialog: o servidor decide isso a cada envio.

O formato é o mesmo dos dois lados e tem uma amostra compartilhada
(`mod/src/test/resources/proto/sample-v1.bin` e `.txt`, copiada do repositório
do plugin): o servidor testa que escreve esses bytes e o mod testa que os lê
no mesmo texto. No servidor, o envio fica atrás da chave `ui.mod` do plugin,
desligada por padrão.

### Compilar

Use o **JDK 25** para rodar o Gradle. Cada comando compila e testa uma versão.

| Minecraft | Java do jogo | Comando dentro de `mod/` | Saída |
|---|---|---|---|
| 1.21.11 | 21 | `./gradlew build` | `build/libs/screen-0.5.0.jar` |
| 26.4 | 25 | `./gradlew "-Pmodern=26.4" build` | `build/26.4/libs/screen-mc26.4-0.5.0.jar` |
| 26.4.1 | 25 | `./gradlew "-Pmodern=26.4.1" build` | `build/26.4.1/libs/screen-mc26.4.1-0.5.0.jar` |

No PowerShell, use `.\gradlew.bat` e mantenha as aspas em volta de `-Pmodern=...`.
Troque `build` por `runClient` para abrir um cliente de desenvolvimento com o mod
e a Fabric API correspondentes. Rode uma versão por vez, pois os clientes usam
a mesma pasta `mod/run`.

A interface e o protocolo são compartilhados em `src/main`. A integração com o
cliente fica em `src/legacy` para 1.21.11 e `src/modern` para 26.4 e 26.4.1.

As contas (posições, textos do status, pintura do fundo e dos botões, a leitura
das mensagens do servidor e o encaixe da tela na janela) ficam em
`com.redescreen.mod.core`, sem nenhuma classe do jogo, e têm testes. O que
encosta no Minecraft fica em `menu`, `ui`, `net`, `mixin` e `dev`.

### Testar no jogo

O launcher já instala o mod publicado nas instâncias da 1.21.11. Para testar um
build seu, copie o jar por cima do que está na pasta `mods` da instância (no
Windows, `%APPDATA%\RedeScreen\ScreenLauncher\data\instances\<pasta>\mods`; a
pasta é `rede-screen` numa instalação nova, `1.21.11` em quem já usava o
launcher, e `cargo run -- instances` mostra a de cada uma) e abra o jogo. O
launcher percebe que o arquivo não é mais o que ele baixou, deixa como está e
avisa na aba Mods. O mod precisa do Fabric API, que o pack
já instala nessa versão.

Para olhar o menu sem clicar em nada, o mod lê estas variáveis de ambiente. As
quatro primeiras só valem junto com `SCREEN_MOD_SHOT`; `SCREEN_MOD_SERVER` e
`SCREEN_MOD_BREAK` valem sozinhas, em qualquer jogo aberto com elas; de
`SCREEN_MOD_PREVIEW` a `SCREEN_MOD_ACT`, abrem uma tela do servidor sem servidor nenhum:

| Variável | O que faz |
|---|---|
| `SCREEN_MOD_SHOT=<arquivo.png>` | espera o menu aparecer, grava uma captura e fecha o jogo |
| `SCREEN_MOD_WINDOW=<l>x<a>@<escala>` | tamanho da janela e escala de GUI da captura (a escala original volta antes de fechar) |
| `SCREEN_MOD_CLICK=<x>,<y>;<x>,<y>` | cliques (em pixels de GUI) dados antes da captura |
| `SCREEN_MOD_RETURNING=1` | antes do primeiro clique, finge que o jogador acabou de sair do servidor do Screen |
| `SCREEN_MOD_SERVER=<endereço>` | troca o servidor do `screen.json`, para testar sem tocar no de verdade |
| `SCREEN_MOD_BREAK=1` | o menu falha de propósito, para ver a volta ao menu do jogo |
| `SCREEN_MOD_PREVIEW=<arquivo.bin>` | depois do menu, abre a mensagem "abrir" gravada nesse arquivo como se o servidor a tivesse mandado; cliques e fechamento vão para o log ("prévia: clique", "prévia: fechou"). Sem `SCREEN_MOD_SHOT` a tela fica aberta para você mexer |
| `SCREEN_MOD_SCROLL=<pixels>` | rola a prévia antes da captura |
| `SCREEN_MOD_HOVER=<x>,<y>` | pinta a prévia como se o mouse estivesse nesse ponto (em pixels de GUI), para ver destaque e tooltip na captura |
| `SCREEN_MOD_ACT=<passos>` | passos dados na prévia antes dos cliques, separados por vírgula: `esc` aperta Esc, `cover` põe outra tela por cima, `back` devolve a prévia (como uma dialog faz ao fechar), `replace` redesenha com o token seguinte |
| `SCREEN_MOD_OPEN=panel\|hud` | com `SCREEN_MOD_SHOT`, abre o painel do Péricles ou o editor do HUD por cima do menu, antes dos cliques |

Exemplo, dentro de `mod/`, com o servidor apontado para um endereço morto:

```sh
SCREEN_MOD_SHOT=/tmp/menu.png SCREEN_MOD_WINDOW=1280x720@2 SCREEN_MOD_SERVER=127.0.0.1:1 \
  ./gradlew runClient
```

Os arquivos `.bin` de prévia saem do repositório do plugin
(`./gradlew :resourcepack-preview:modSample -Pout=<pasta>`), junto com o pack de
texturas montado (`screen-preview.zip`, que vai na pasta `resourcepacks` da
instância e precisa estar ligado para as peças aparecerem) e a imagem da mesma
tela na dialog, para comparar.

### Como ele entra no pack

Os três JARs ficam na mesma release `mod-<versão>`. O pack publicado associa
cada versão do Minecraft a um único arquivo e ao seu SHA-1. Para publicar uma versão nova,
suba `version` em `mod/gradle.properties` e mande para o `main`. O CI roda os
testes, cria a release com os três JARs e republica o pack. O launcher de quem já joga
troca o mod na próxima vez que abrir o jogo, sem launcher novo.

**Subir a versão é publicar para todos os jogadores.** Mudança no mod sem subir
a versão não sai: a release daquela versão já existe.

O download é feito sem login, e o repositório é público.

### O que foi e o que não foi provado

Na 0.5.0, um roteiro automático mudou as cores das peças pela paleta, por código e com
RGB, desfez, voltou ao padrão, abriu o painel pelo menu do Esc e voltou para ele, nas três
versões, em 1280x720 e 640x480.

Na 0.4.1, a queda no fim da entrada foi provocada de propósito num mundo local
da 1.21.11 e da 26.4.1, e a conexão caiu; com a correção, a entrada terminou nas
três versões. A volta para a configuração, como numa troca de servidor, também caiu e
deixou de cair. Contra um servidor falso local, o botão e a lista mandaram os mesmos
bytes, e o motivo da recusa saiu no log.

Na versão 0.4.0, um roteiro automático passou pelos recursos do Péricles no
Windows, com `runClient`, num mundo local de cada uma das três versões. As
teclas e a roda do mouse foram simuladas pelo caminho que o jogo usa. Provado:
o menu, o painel e o editor do HUD em 1280x720 e 640x480; o menu inteiro depois
de fechar o painel; o HUD, que some com F1 e F3 e continua com um item do F3
"sempre visível"; o zoom, com a roda ajustando sem trocar o item da mão; o
destaque e o som quando outro cita o nick, e nada disso nas próprias mensagens,
em `/me`, `/say`, conquistas e respostas de comando; e a roda de atalhos, que
não abre fora do Screen, manda o comando ao soltar e nada no meio ou com
Esc. No editor de atalhos: adicionar, tirar, trocar de lugar arrastando e com
Shift e as setas, procurar um ícone, voltar ao padrão, trocar a tecla e o aviso
de atalho sem comando. O Screen e os quatro comandos foram fingidos no mundo local. O jar
da 1.21.11 também abriu pelo launcher, com o pack e o Simple Voice Chat, até o
painel, antes do visual novo.

Não provado na 0.4.0: o Screen de verdade (o formato do chat dele, os
nomes dos comandos e o ping do HUD), mouse e teclado de uma pessoa, e usar o
mod com mods que não são do pack.

Na versão 0.3.0, o menu abriu no Windows com `runClient` nas três versões do
Minecraft. As capturas mostram o número de jogadores, a skin e os controles. O teste
do porte não incluiu uma partida nem as telas enviadas pelo servidor.

Testes anteriores no Windows, abrindo a 1.21.11 pelo launcher, cobriram o menu nos quatro tamanhos
de `docs/capturas/mod-menu-*.png`, o status ao vivo, o estado "fora do ar", o
nick longo cortado com "…", a volta ao menu padrão com `SCREEN_MOD_BREAK=1`, os
cliques em Jogar (contra um endereço morto), Opções e no copyright, ida e
volta, e a troca da lista de servidores pelo menu depois de uma saída
fingida (`SCREEN_MOD_RETURNING=1`), uma vez só.

Não provado: macOS e Linux; entrar e sair de verdade do servidor (os testes
nunca conectam no servidor de produção, então a volta ao menu ao sair só foi vista
com a saída fingida); mouse e teclado de uma pessoa (os cliques dos testes são
simulados, e o Enter em Jogar não foi testado); conta sem multiplayer ou banida. Em
escala de GUI 1 as letras pequenas ficam difíceis de ler.

Das telas do servidor, provado no jogo com o pack de verdade e sem servidor
(`SCREEN_MOD_PREVIEW`, janela 1280x720, escala 2): três telas de exemplo
comparadas a olho com a imagem que a ferramenta de prévia do plugin gera para
a dialog (painéis, botões, cabeça com skin, itens, QR code); rolagem e clique
na área certa depois de rolar; clique fora da parte visível ignorado; destaque
e tooltip no hover; tooltip traduzido com argumentos; redesenho no lugar
(mantém a rolagem e o clique seguinte usa o token novo); Esc numa tela que não
fecha abre o aviso de sair ou voltar, e Voltar devolve a tela; a tela coberta
por outra avisa o fechamento uma vez e sai sozinha ao voltar. Em escala 1 só
a primeira tela foi vista. A comparação com a dialog dentro do jogo, lado a
lado, não foi feita.

Não provado: a conversa ao vivo com um servidor (olá, abrir, clique, fechou,
fechar). O leitor do mod e o escritor do plugin são testados contra a mesma
amostra, e o plugin compila com o envio ligado, mas nenhum servidor rodou com
a chave `ui.mod` ainda. Também não: clique em comando com um jogador de
verdade no mundo, e a HUD e as notificações pelo mod, que são a próxima parte.

## Releases e atualização

Ninguém cria tag nem release à mão. O workflow
[`release.yml`](.github/workflows/release.yml) roda a cada push no `main` e
publica o que ainda não tem release. A versão no arquivo é que manda:

| O quê | Versão em | Release |
|---|---|---|
| Mod | `version` em `mod/gradle.properties` | `mod-<versão>`, com um JAR por versão do Minecraft |
| Pack | não tem versão: sai a cada push | `pack`, sempre a mesma, com o `screen.json` trocado |
| Launcher | `version` em `Cargo.toml` | `v<versão>`, com os três executáveis, o instalador do Windows e o `latest.json` |

Nada sai de branch ou de PR. Neles o [`build.yml`](.github/workflows/build.yml)
roda os testes do launcher nos três sistemas, compila e testa o mod e mostra o
pack que seria publicado, sem publicar.

O launcher só é publicado se o segredo `SCREEN_MSA_CLIENT_ID` existir no
repositório (veja [O ID da Microsoft](#o-id-da-microsoft)). Sem ele o workflow
avisa e segue. O segredo já está definido e a `v0.1.0` foi publicada com ele. O
mod e o pack não dependem disso.

### O que o launcher faz ao abrir

- **Pack.** Lê
  `https://github.com/ScreenLabs/launcher/releases/download/pack/screen.json` e
  guarda uma cópia em `pack.json` na pasta de dados. Sem rede vale a cópia, e
  sem cópia o pack embutido. Um pack publicado que não passa na conferência é
  ignorado do mesmo jeito. Jogar e mexer em mods leem o pack de novo antes de
  começar.
- **Launcher.** Lê `…/releases/latest/download/latest.json`, que diz a versão
  mais nova e o sha256 do executável de cada sistema. Se for mais nova que a
  dele, baixa o executável para o lado do atual, confere o sha256 e troca: o
  antigo vira `<nome>.old` (apagado na abertura seguinte) e o novo fica no
  lugar. Aí aparece **Atualizar para v…**, em verde, em cima de **Início**: o
  clique reinicia o launcher (com os jogos fechados), e quem ignorar já abre
  na versão nova da próxima vez. Se a troca falhar no meio, o antigo volta para
  o nome dele. Se não der para gravar na pasta, o mesmo texto abre
  a página da release.

Nenhuma dessas falhas impede de abrir ou de jogar: só aparecem no terminal, em build de desenvolvimento. Só as
releases `v…` são marcadas como "latest" no GitHub, o que também dá um endereço
fixo para o site:
`https://github.com/ScreenLabs/launcher/releases/latest/download/screen-launcher-windows-x64.exe`
(e `screen-launcher-linux-x64`). Esses endereços valem desde a
`v0.1.0`. O macOS está pausado desde a `v0.6.0`: a última versão com executável
para ele é a `v0.5.5`. Uma release criada à mão e marcada
como "latest" corta a atualização, até a próxima `v…`. O workflow não refaz uma
release que já existe: o que muda no launcher só chega aos jogadores com uma
versão nova em `Cargo.toml`.

Só o commit na ponta do `main` publica. Rodar o workflow à mão em outro branch,
ou rodar de novo uma execução antiga, faz o primeiro job, avisa e para.

Esses endereços e o formato dos dois arquivos são um contrato com os launchers
que já estão com os jogadores. Se o formato do pack mudar, o novo vai em outro
nome de arquivo e o `screen.json` continua sendo o formato 1.

### Testar sem publicar

Build de desenvolvimento não lê o pack publicado nem se atualiza, a não ser
que você aponte para outro lugar:

| Variável | O que faz |
|---|---|
| `SCREEN_PACK_URL=<endereço>` | lê o pack desse endereço |
| `SCREEN_UPDATE_URL=<base>` | procura `<base>/latest/download/latest.json` e baixa de `<base>/download/v<versão>/<nome>` |

As duas só valem em build de desenvolvimento. `screen-launcher update` faz pelo
terminal a mesma atualização que a janela faz ao abrir. Para gerar os dois
arquivos como o CI gera:

```sh
cargo run -p xtask -- pack --base pack/screen.json --jar <jar> --mod-version <v> --minecraft <versão> --modern-dir <pasta-dos-jars-26>
cargo run -p xtask -- manifest --version <v> --dir <pasta com os executáveis>
cargo run -p xtask -- icon --out crates/app/assets/screen.ico --png crates/app/assets/launcher-icon.png
```

O último desenha o ícone do launcher (executável, instalador e janela), que é
diferente do "S" usado no painel. O desenho está em
`crates/xtask/src/slime_icon.rs`; os dois arquivos já estão no repositório, então
só precisa rodar se ele mudar.

## A chave do CurseForge

A API do CurseForge só responde com uma chave, criada em
<https://console.curseforge.com>. Ela entra no build pela variável
`SCREEN_CURSEFORGE_KEY` (nos workflows, o segredo de mesmo nome); o build de
desenvolvimento também a lê do ambiente ao abrir. Sem ela, o launcher publicado
não mostra a aba CurseForge e o resto funciona igual. Alguns autores só deixam
baixar pelo site: nesses, o launcher abre a página.

## O ID da Microsoft

O login precisa de um ID de aplicativo registrado na Microsoft (Azure) e
aprovado pela Mojang para a API do Minecraft. O segredo `SCREEN_MSA_CLIENT_ID`
está definido no repositório e as versões publicadas saem com ele. O primeiro
pedido de aprovação foi enviado em 19/12/2026 e recusado em 22/12/2026. A 0.7.0
tira o que não atendia aos critérios (a conta offline, o ID de outro projeto e a
sessão falsa nos builds de desenvolvimento) para um novo pedido. Até a aprovação,
o login passa pela Microsoft e para no Minecraft com 403 ("Invalid app
registration"), e **ninguém consegue jogar pelo launcher**; ele reconhece essa
recusa e avisa. Isso foi coberto por testes com a resposta conhecida da Mojang,
não com um login de verdade.

- O ID é lido da variável `SCREEN_MSA_CLIENT_ID` na hora de compilar, em build de
  desenvolvimento e de release. Nunca é usado o ID de outro projeto. O
  `release.yml` só publica o launcher quando o segredo existe.
- Um build sem o ID compila, mas não tem login e não abre o jogo: a tela Início
  avisa, e os botões de entrar e de jogar não aparecem.

```sh
SCREEN_MSA_CLIENT_ID=<id do Screen> cargo run
```

O registro: criar o aplicativo no portal do Azure (contas pessoais, plataforma
"aplicativo móvel e de desktop", redirecionamento `http://localhost:3160/auth`)
e pedir a liberação no formulário da Mojang
(<https://aka.ms/mce-reviewappid>).

No GitHub, o ID entra como o segredo `SCREEN_MSA_CLIENT_ID` do repositório. Com
ele, o [`build.yml`](.github/workflows/build.yml) gera os executáveis de release
(e o instalador do Windows) como artefatos e o
[`release.yml`](.github/workflows/release.yml) publica o launcher. Sem ele, o
`build.yml` gera os mesmos artefatos, só que sem login Microsoft, e o
`release.yml` publica o mod e o pack e avisa que o launcher ficou de fora.

## O que ainda falta

- Só o Windows foi usado de verdade até agora. No macOS e no Linux o CI compila
  e roda os testes, mas ninguém abriu a janela nem o jogo neles. O build de
  release dos três sistemas rodou no CI e gerou a `v0.1.0`, a `v0.2.0`, a `v0.3.0`, a `v0.3.1`, a `v0.4.0` e a `v0.5.0`. Conte com ajustes.
- O `release.yml` já rodou no `main` e publicou o mod, o pack e as seis versões do
  launcher (`v0.1.0`, `v0.2.0`, `v0.3.0`, `v0.3.1`, `v0.4.0`, `v0.5.0`). A atualização foi provada, no Windows, de ponta a ponta contra um
  servidor local: baixar, conferir, trocar o executável e reiniciar pelo botão.
  A troca do executável em macOS e Linux só passou pelos testes. Ninguém viu
  ainda um launcher instalado se atualizar sozinho de uma versão publicada
  para a seguinte.
- A atualização não tem assinatura de código: o launcher confia no GitHub por
  https e no sha256 do `latest.json`. O Windows (SmartScreen) e o macOS
  (Gatekeeper) seguem reclamando do executável baixado à mão, e no Linux e no
  macOS o primeiro download precisa de `chmod +x`.
- Um mod quebrado publicado chega a todos na próxima abertura. Para voltar
  atrás, publique uma versão nova do mod; não há "desfazer" pela interface.
- Duas janelas do launcher abertas ao mesmo tempo podem se atropelar na
  atualização.
- macOS: o executável não é assinado nem empacotado como `.app`; o Gatekeeper
  vai reclamar.
- Linux: o cofre de senhas precisa de um serviço Secret Service rodando
  (GNOME Keyring, KWallet).
- No Windows, o executável de release não tem console, então os comandos de
  terminal não mostram saída nele. Use o build de desenvolvimento para isso.
- O instalador só existe para o Windows. Foi provado numa máquina com Windows
  11: gerar, instalar em silêncio, instalar por cima e desinstalar em silêncio
  com sobra de atualização (`.exe.old`, `.new`, `.new.part` e um sufixo
  novo). Com o launcher aberto (simulado por um mutex com o mesmo nome), o
  desinstalador e o instalador em silêncio saem com erro e deixam o
  executável, o atalho e a entrada em "Apps instalados" como estavam; com ele
  fechado, o desinstalador remove a pasta e os dados em `%APPDATA%\RedeScreen`
  ficam. O instalador saiu pela primeira vez na `v0.2.0`, gerado pelo CI. O
  arquivo publicado ainda não foi instalado por ninguém, e as telas do
  assistente (modo interativo) nunca rodaram.
- A versão que aparece em "Apps instalados" é a do instalador: a atualização
  automática troca o executável e não mexe nela.
- O SmartScreen avisa ao abrir o instalador também, porque nada é assinado.
- Só Fabric. A busca no CurseForge só rodou em testes, com respostas montadas:
  ninguém usou uma chave de verdade ainda.
- As capturas deste README são de antes: mostram a tela Jogar, que deu lugar ao
  Início. O Início, o Jogo rápido, o Log ao vivo e a tela Skins foram vistos
  numa janela no Windows, mas os cliques neles só rodaram em testes sem janela.
- Nenhum jogo foi aberto numa instância, nem do servidor nem de fora do pack. O
  que rodou de verdade, pelo terminal no Windows e numa pasta de dados
  separada, foi o `prepare` de 1.19.4, 1.20.1, 1.20.6, 1.21.1 e 1.21.11: as
  quatro primeiras baixaram jogo, Java (17 nas duas primeiras, 21 nas outras)
  e Fabric, sem mod nenhum e sem lista de servidores; a 1.21.11 veio com os
  mods do pack e o Screen na lista. Se o jogo abre de fato numa versão
  fora do pack, ninguém viu.
- A passagem das pastas de antes para instâncias só rodou em testes, com
  pastas montadas para isso. Ninguém abriu o launcher novo por cima de uma
  instalação de verdade.
- O piso é a 1.19. Versões mais antigas pedem o que o launcher ainda não faz
  (extrair as bibliotecas nativas, Java 8 e 16), então não são oferecidas.
  A lista de versões vem da Mojang e do Fabric e fica
  guardada em `meta/`; sem internet e sem essa cópia, só as versões do pack
  aparecem.
- Mundos são só listados (nome e quando foram mexidos): copiar, renomear ou
  apagar um mundo é pela pasta. Não dá para mudar a versão de uma instância,
  duplicar, importar nem exportar. Outros loaders (Forge, NeoForge,
  Quilt) seguem de fora.
- Apagar uma instância não passa pela lixeira: a pasta some de vez. Se apagar
  parar no meio (um arquivo em uso por outro programa), a instância continua
  na lista com o que sobrou, e dá para apagar de novo depois de fechar o que
  usava a pasta. Isso só foi conferido em teste, com um arquivo preso de
  propósito.
- Trocar de instância enquanto o launcher prepara um jogo ou instala mods não
  muda o que está sendo preparado: vale a instância que estava selecionada no
  pedido. Conferido em teste para os mods; para o jogo, só a escolha da
  instância (o teste não abre jogo).
- Conferimos os ícones nas buscas de Mods, Texturas e Shaders no Windows.
  Um ícone animado mostra só
  o primeiro quadro. Abrindo o launcher sem internet, o que ainda não tem
  ícone guardado fica com a inicial até reabrir. A pasta `icons/` não é
  limpa.
- Texturas e shaders: o launcher baixa e mantém os arquivos, mas não liga
  nada no jogo (não mexe em `options.txt` nem na configuração do Iris). A
  resolução foi rodada de verdade contra o Modrinth só na 1.21.11 (uma textura
  e um shader, com o Iris e o Sodium vindo junto); nenhum jogo foi aberto com
  textura ou shader baixado pelo launcher.
- A cabeça da skin só aparece no seletor de contas e no menu dele. O
  recorte da cabeça foi conferido com uma skin real da Mojang, mas o desenho
  na janela só passou pelos testes sem janela.
- O launcher só acompanha os jogos que ele mesmo abriu naquela sessão. Feche os
  jogos antes de reabrir o launcher: um jogo aberto por uma sessão anterior não
  aparece em "Abertos agora" e não conta para a trava dos mods.
- Cada jogo usa a memória da instância dele (a padrão, quando a instância
  não tem uma própria): três jogos com 4096 MB pedem 12 GB.
- As telas de contas e de vários jogos só foram exercitadas por testes
  automáticos que desenham as telas sem janela (cliques e digitação simulados,
  com o backend de verdade numa pasta temporária). Ninguém olhou essas telas na
  janela. Nenhum jogo foi aberto pelo caminho novo de abertura, nem um só: o
  que acontece depois que o clique em Jogar chega ao backend (a sessão, abrir
  o jogo, fechá-lo, um segundo jogo da mesma instância sem mexer nos mods) foi
  lido no código, não rodado. O login Microsoft com duas contas reais nunca
  foi tentado. A `v0.2.0`, a `v0.3.0`, a `v0.3.1`, a `v0.4.0` e a `v0.5.0` foram publicadas assim.

## De onde vem o código

O login da Microsoft, os modelos de dados e o leitor de NBT (`crates/auth`,
`crates/schema`, `crates/nbt`) vêm do
[Pandora Launcher](https://github.com/Moulberry/PandoraLauncher), de Moulberry,
sob licença MIT. O que mudou neles está em [`NOTICE`](NOTICE); a licença, em
[`LICENSE-PANDORA`](LICENSE-PANDORA). O resto (`crates/launcher`, `crates/app`)
foi escrito para este projeto.

O launcher usa Plus Jakarta Sans, JetBrains Mono e Jersey 10 (licença OFL em
`crates/app/assets/fonts`). O mod e o launcher compartilham a Plus Jakarta Sans,
a Jersey 10, o logo e a [imagem do portal](https://i.imgur.com/a2RdC5g.jpeg) da loja do Screen.
