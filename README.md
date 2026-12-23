# Péricles

Launcher de Minecraft: Java Edition, de código aberto. O Péricles é o slime
amarelo do ícone. Com ele você cria várias instâncias do jogo, cada uma com a
própria versão e o próprio modloader, adiciona mods, texturas e shaders do
Modrinth e do CurseForge e importa modpacks `.mrpack`.

O Péricles nasceu como o launcher do servidor Screen e hoje é um projeto
independente, de uso geral. Não traz servidor, modpack nem marca de ninguém.

**Não é um produto oficial do Minecraft. Não é aprovado nem associado à Mojang
ou à Microsoft.** Para jogar é preciso entrar com uma conta Microsoft que tenha o
Minecraft: Java Edition. Não há modo offline.

É um protótipo: um programa só, e no Windows há um instalador (veja
[Instalar no Windows](#instalar-no-windows)). Ele se atualiza sozinho (veja
[Releases e atualização](#releases-e-atualização)).

## In English

Péricles is an independent, open-source, third-party Minecraft: Java Edition
launcher. It manages separate game instances, installs mods, resource packs and
shaders from Modrinth and CurseForge, and imports `.mrpack` modpacks.

Péricles started as the launcher of the Screen server and is now an independent,
general-purpose launcher. It no longer includes the server, its mod pack or its
branding.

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
  trocar de novo. Um `.jar` seu que não serve é desligado, não apagado. O Forge e o NeoForge usam o instalador oficial, uma
  vez por versão, e a instância fica na versão deles com que abriu até você
  clicar em **Buscar atualizações**.
- As **flags da JVM** entram depois da memória, então um `-Xmx` seu vale mais. O
  que impediria o jogo de abrir (`-jar`, `-cp`…) é recusado.
- **Exportar…** gera um `.zip` (`pericles-o-launcher-<nome>.zip`) com o que você escolher: mods, texturas,
  shaders, mundos, servidores e opções. Outra pessoa usa **Importar**, na janela
  de nova instância (o **+** do menu) ou na lista de instâncias. Mods, texturas e shaders dos sites vão como lista e são
  baixados do outro lado; só os seus arquivos vão dentro do `.zip`. Memória, flags e tempo de jogo não
  vão. Importe só de quem você confia: mods são programas.
- **Importar** também aceita um modpack `.mrpack`, do Modrinth: vira uma instância
  com a versão do Minecraft, o modloader e os arquivos que ele pede. O que vem do
  Modrinth entra na lista como se você tivesse adicionado, na versão do modpack,
  e só muda quando você busca atualizações; o resto fica como arquivo seu. Não
  são aceitos modpacks de Quilt nem os que baixam de sites fora da
  [lista do formato](https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack).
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
  para ver também snapshots, pre-releases e release candidates com Fabric.
- O launcher começa sem nenhuma instância e não cria nenhuma sozinho: o
  Início pede para criar a primeira. A janela já vem com a versão mais recente do
  Minecraft escolhida (sem contar snapshots); o nome é opcional e, sem ele, a instância fica com o nome da
  versão. Dois nomes iguais não são aceitos. A lista de versões vem da internet e
  fica guardada: só na primeira vez é preciso estar conectado para criar.
- Apagar uma instância apaga a pasta dela inteira, depois de uma confirmação
  que diz quantos mundos vão junto, e só com o jogo dela fechado.
- Quem já usava o launcher não perde nada: as pastas de jogo de antes (uma por
  versão) viram instâncias chamadas `Minecraft <versão>`, no mesmo lugar, com
  os mods que tinham sido adicionados. Os mods que vinham no pack do launcher até
  a 0.7 ficam como estão, na sua lista, e o servidor continua na lista do jogo.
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
- Instala os mods que você escolher na busca do Modrinth ou do CurseForge. Só aparecem mods do modloader e da versão do Minecraft da
  instância. A busca do CurseForge precisa de uma chave (veja
  [A chave do CurseForge](#a-chave-do-curseforge)).
- Qualquer mod, textura ou shader pode ser desligado sem apagar (o arquivo ganha
  `.disabled` no nome) ou excluído. O que outro mod usa só pode ser desligado.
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
- O jogo abre no menu: só entra direto num servidor ou mundo quando você clica
  nele no Início ou no Jogo rápido.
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

- Instala em `%LOCALAPPDATA%\Programs\Pericles`, só para o seu usuário. Quem já
  tinha instalado continua na pasta de antes.
- Cria o atalho no Menu Iniciar e, marcado por padrão, na área de trabalho. O
  launcher também aparece em "Apps instalados".
- Desinstalar remove o programa e os atalhos, mas mantém seus dados em
  `%APPDATA%\Pericles` (instâncias, mundos, mods) ou na
  [pasta de antes](#pasta-de-dados).
- Instalar por cima de uma instalação existente atualiza o executável.
- Com o launcher aberto, o instalador e o desinstalador se recusam a seguir e
  pedem para fechá-lo (em modo silencioso, saem com erro sem mexer em nada).

O endereço fixo da última versão:
`https://github.com/pericles-launcher/pericles/releases/latest/download/pericles-setup-windows-x64.exe`

Esse endereço vale desde a `v0.8.0`.

Para gerar um instalador na mão, precisa do [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install -e --id JRSoftware.InnoSetup`):

```powershell
cargo build --release -p pericles
powershell -ExecutionPolicy Bypass -File .github/scripts/installer.ps1 -Version 0.8.0 -Exe target/release/pericles.exe -OutDir target/dist
```

O resultado é `target\dist\pericles-setup-windows-x64.exe`. Sem o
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
cargo run -- ping <endereço>      # status de um servidor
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

### Pasta de dados

| Sistema | Pasta |
|---|---|
| Windows | `%APPDATA%\Pericles\data` |
| macOS | `~/Library/Application Support/Pericles` |
| Linux | `~/.local/share/pericles` |

Quem usou o launcher até a 0.7, quando ele tinha outro nome, continua na pasta de
antes, e nada é movido: `%APPDATA%\RedeScreen\ScreenLauncher\data` no Windows,
`~/Library/Application Support/com.RedeScreen.ScreenLauncher` no macOS e
`~/.local/share/screenlauncher` no Linux. A variável `SCREEN_LAUNCHER_HOME`
troca a pasta, o que serve para testar sem tocar na instalação de verdade.

Em build de desenvolvimento, `SCREEN_LAUNCHER_TAB=mods|texturas|shaders|buscar|instancias|quickplay|log|ajustes|skins`
abre a janela direto em outra tela (útil para tirar capturas).

## Releases e atualização

Ninguém cria tag nem release à mão. O workflow
[`release.yml`](.github/workflows/release.yml) roda a cada push no `main` e, se a
`version` de `Cargo.toml` ainda não tem release, publica a `v<versão>` com o
executável de cada sistema, o instalador do Windows e o `latest.json`. Uma
release que já existe não é refeita: o que muda só chega aos jogadores com uma
versão nova.

Nada sai de branch ou de PR. Neles o [`build.yml`](.github/workflows/build.yml)
roda os testes e compila, sem publicar. Só o commit na ponta do `main` publica.
O launcher só é publicado se o segredo `SCREEN_MSA_CLIENT_ID` existir no
repositório (veja [O ID da Microsoft](#o-id-da-microsoft)).

### O que o launcher faz ao abrir

Lê `…/releases/latest/download/latest.json`, que diz a versão mais nova e o
sha256 do executável de cada sistema. Se for mais nova que a dele, baixa o
executável para o lado do atual, confere o sha256 e troca: o antigo vira
`<nome>.old` (apagado na abertura seguinte) e o novo fica no lugar. Aí aparece
**Atualizar para v…**, em verde, em cima de **Início**: o clique reinicia o
launcher (com os jogos fechados), e quem ignorar já abre na versão nova da
próxima vez. Se a troca falhar no meio, o antigo volta para o nome dele. Se não
der para gravar na pasta, o mesmo texto abre a página da release.

Nenhuma dessas falhas impede de abrir ou de jogar. Só as releases `v…` são
marcadas como "latest" no GitHub, o que também dá um endereço fixo:
`https://github.com/pericles-launcher/pericles/releases/latest/download/pericles-windows-x64.exe`
(e `pericles-linux-x64`). O macOS está pausado desde a `v0.6.0`.

Esses endereços e o formato do `latest.json` são um contrato com os launchers que
já estão com os jogadores. Os de até a 0.7 procuram em `ScreenLabs/launcher`, o
endereço de antes, e só chegam aqui porque o GitHub redireciona: criar outro
repositório com aquele nome corta a atualização deles.

### Testar sem publicar

Build de desenvolvimento não se atualiza, a não ser que você aponte para outro
lugar com `SCREEN_UPDATE_URL=<base>`: ele procura
`<base>/latest/download/latest.json` e baixa de
`<base>/download/v<versão>/<nome>`. `pericles update` faz pelo terminal a mesma
atualização que a janela faz ao abrir. Para gerar o arquivo como o CI gera:

```sh
cargo run -p xtask -- manifest --version <v> --dir <pasta com os executáveis>
```

O ícone do launcher (executável, instalador e janela) é desenhado por
`crates/xtask/src/slime_icon.rs`. Os dois arquivos já estão no repositório, então
só precisa rodar se o desenho mudar:

```sh
cargo run -p xtask -- icon --out crates/app/assets/pericles.ico --png crates/app/assets/launcher-icon.png
```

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
pedido de aprovação foi recusado em 22/12/2026, e falta mandar o novo. Até a aprovação,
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
SCREEN_MSA_CLIENT_ID=<id> cargo run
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
`release.yml` avisa que não publicou.

## O que ainda falta

- **Jogar pelo launcher**: depende da aprovação da Mojang (veja
  [O ID da Microsoft](#o-id-da-microsoft)).
- Só o Windows foi usado de verdade até agora. No Linux o CI compila e roda os
  testes, mas ninguém abriu a janela nem o jogo nele. O macOS está pausado.
- Nada é assinado: o Windows (SmartScreen) avisa ao abrir o instalador e o
  executável baixados à mão, e no Linux o primeiro download precisa de
  `chmod +x`. A atualização confia no GitHub por https e no sha256 do
  `latest.json`.
- Linux: o cofre de senhas precisa de um serviço Secret Service rodando
  (GNOME Keyring, KWallet).
- No Windows, o executável de release não tem console, então os comandos de
  terminal não mostram saída nele. Use o build de desenvolvimento para isso.
- A versão que aparece em "Apps instalados" é a do instalador: a atualização
  automática troca o executável e não mexe nela.
- O piso é a 1.19. Versões mais antigas pedem o que o launcher ainda não faz
  (extrair as bibliotecas nativas, Java 8 e 16), então não são oferecidas.
- Mundos são só listados: copiar, renomear ou apagar um mundo é pela pasta. Não
  dá para mudar a versão de uma instância nem duplicar uma. O Quilt segue de fora.
- Apagar uma instância não passa pela lixeira: a pasta some de vez.
- Texturas e shaders: o launcher baixa e mantém os arquivos, mas não liga nada no
  jogo (não mexe em `options.txt` nem na configuração do Iris).
- Cada jogo usa a memória da instância dele: três jogos com 4096 MB pedem 12 GB.

## De onde vem o código

O login da Microsoft, os modelos de dados e o leitor de NBT (`crates/auth`,
`crates/schema`, `crates/nbt`) vêm do
[Pandora Launcher](https://github.com/Moulberry/PandoraLauncher), de Moulberry,
sob licença MIT. O que mudou neles está em [`NOTICE`](NOTICE); a licença, em
[`LICENSE-PANDORA`](LICENSE-PANDORA). O resto foi escrito
para este projeto e também é MIT: a licença está em [`LICENSE`](LICENSE). A
figura do Péricles, no ícone, fica fora dela.

O launcher usa Plus Jakarta Sans, JetBrains Mono e Jersey 10 (licença OFL em
`crates/app/assets/fonts`).
