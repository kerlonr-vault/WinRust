# WinRust Delphos

![Barra Delphos](../docs/screenshots/delphos-bar.png)

A barra do WinRust (`plugins/topbar`) no visual Delphos, sobre o [WinRust oficial](https://github.com/Lemxy/WinRust) v0.5.8,
com correções para os apps da Microsoft Store e do Windows continuarem abrindo com a barra ativa.

Precisa de Windows 10 ou 11 de 64 bits e de uma conta de administrador.

## Instalar

1. Baixe **`WinRust-Delphos-Setup.exe`** da [última release](https://github.com/kerlonr-vault/WinRust/releases/latest).
2. Dê dois cliques nele e aceite o pedido de administrador (UAC).
   O exe não tem assinatura de código, então o SmartScreen pode avisar: clique em **Mais informações → Executar assim mesmo**.
3. Siga o assistente: **Avançar → Instalar**. No fim ele mostra **"Barra Delphos instalada"**.

![Assistente de instalação](../docs/screenshots/delphos-instalador.png)

Sem o assistente, `instalar-barra-delphos.exe` faz a mesma instalação com uma janela de console e caixas de mensagem.

Se o PC ainda não tem o WinRust, o instalador baixa o WinRust oficial v0.5.8 antes. Isso leva alguns minutos.

O instalador:

| Passo | Detalhe |
|---|---|
| Instala o WinRust, se faltar | Baixa o `WinRust.exe` v0.5.8 da release oficial e só o executa se o SHA-256 bater com o de [`hashes.txt`](hashes.txt). Componentes: busca, gerenciador de tarefas, barra, mapa de disco, visualizador de fotos e configurações |
| Desliga `WinRust-update` | A atualização automática do WinRust colocaria a barra original de volta |
| Guarda a barra original | Em `C:\Program Files\topbar\topbar.original.exe`, só na primeira vez |
| Troca a barra | Copia a si mesmo para `C:\Program Files\topbar\topbar.exe` |
| Ativa o tema Delphos | Guarda o tema e as cores anteriores em `style.bak` e `colors.bak` (em `%ProgramData%\WinRust`) |
| Reinicia a barra | Prioridade normal para as tarefas `topbar` e `rs-launcher`, depois inicia a tarefa `topbar` |

O registro de cada instalação fica em `%ProgramData%\WinRust\instalar-delphos.log`.

### Conferir o download

O SHA-256 de cada arquivo está na página da release. No PowerShell:

```powershell
Get-FileHash .\WinRust-Delphos-Setup.exe
```

`instalar-barra-delphos.exe` e `topbar.exe` são o mesmo arquivo. O nome decide o que ele faz: começando por `instalar`, ele instala; como `topbar.exe`, é a barra.

## Voltar atrás

- **Só a barra original:** baixe o zip do repositório e rode `delphos\instalar.ps1 -Desfazer` como administrador. Isso também devolve o tema e as cores anteriores.
- **Tirar o WinRust inteiro:** abra o `WinRust.exe` oficial como administrador e clique em **Remover tudo**.
- **Sem barra nenhuma na tela:** Ctrl+Alt+Del → Gerenciador de Tarefas → Executar nova tarefa → `explorer.exe`.

## O que esta versão corrige

| Problema | Causa | Correção |
|---|---|---|
| Apps WinUI 3 fecham ao abrir (Muse e outros) | A barra cria um `Shell_TrayWnd` próprio, que os apps encontram antes do do Explorer, mas sem a propriedade `TaskbandHWND`. `ITaskbarList::HrInit` falhava com `E_NOTIMPL` (`0x80004001`) e `AppWindow.IsShownInSwitchers` derrubava o app | A barra espelha o `TaskbandHWND` do Explorer: ao iniciar, quando o Explorer reinicia e a cada segundo |
| Janelas maximizadas crescem por baixo da barra depois do login | O Explorer ainda não aceitava appbars quando a barra se registrou | O registro é repetido até o Explorer aceitar |

## Problemas do Windows que parecem da barra

Não são causados pela barra, mas aparecem junto. Teste nesta ordem.

**Configurações e Microsoft Store abrem congeladas ou não aparecem.** O estado das áreas de trabalho virtuais do usuário
está corrompido: o Explorer não acompanha as janelas, e o Windows esconde e suspende os apps da Store. No PowerShell,
como o seu usuário (sem administrador):

```powershell
reg export 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops' "$HOME\backup-virtualdesktops.reg" /y
Stop-Process -Name explorer -Force
Remove-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops' -Recurse -Force -ErrorAction SilentlyContinue
Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\SessionInfo' | ForEach-Object { Remove-Item "$($_.PSPath)\VirtualDesktops" -Recurse -Force -ErrorAction SilentlyContinue }
Start-Process explorer.exe
```

As áreas de trabalho virtuais extras somem; o Windows recria a principal sozinho.

**Win+V não abre o histórico da área de transferência.** O processo do painel (`TextInputHost`) ficou preso.
Feche-o; o Windows o abre de novo no próximo uso:

```powershell
Stop-Process -Name TextInputHost -Force
```

**Os apps de "Inicializar com o Windows" não abrem no login.** Se o problema acima das Configurações também acontece,
corrija-o e reinicie o PC: com aquele estado, o Explorer pode não chegar a abrir os apps de inicialização.

## Instalar pelo PowerShell

Alternativa ao instalador, útil para conferir tudo antes:

1. Baixe o repositório: <https://github.com/kerlonr-vault/WinRust/archive/refs/heads/main.zip> e extraia, por exemplo, em `C:\WinRust-main`.
2. Abra o PowerShell (normal, sem administrador) nessa pasta.
3. Opcional: confira os downloads sem mudar nada:
   ```powershell
   powershell -ExecutionPolicy Bypass -File delphos\instalar-tudo.ps1 -Verificar
   ```
4. Instale (ele pede administrador sozinho) e espere a linha `PRONTO`:
   ```powershell
   powershell -ExecutionPolicy Bypass -File delphos\instalar-tudo.ps1
   ```

Se aparecer `ERRO: ... nao confere com o hash`, o arquivo da release não é o deste commit: baixe o zip de novo.

## Para quem mexe no código

| Arquivo | O que faz |
|---|---|
| `compilar.ps1` | Compila, roda os testes e deixa `delphos\topbar.exe` pronto (não precisa de administrador) |
| `instalar.ps1` | Troca só a barra pelo `delphos\topbar.exe` (administrador). `-Desfazer` volta à original |
| `instalar-tudo.ps1` | PC novo pelo PowerShell: instala o WinRust oficial, se faltar, e troca a barra. `-Verificar` só baixa e confere |
| `hashes.txt` | SHA-256 do que o `instalar-tudo.ps1` baixa |
| `../plugins/topbar/src/instalar.rs` | O instalador de dois cliques, dentro da própria barra |
| `instalador/` | O assistente (Inno Setup): `WinRust-Delphos.iss`, a arte e o `arte.py` que a desenha |

Publicar uma versão nova da barra:

1. `delphos\instalador\compilar.ps1 -Versao N`: roda o `delphos\compilar.ps1` e gera `dist\WinRust-Delphos-Setup.exe`.
   Precisa do Inno Setup 6: `winget install JRSoftware.InnoSetup --scope user`.
2. Atualize a linha `topbar.exe` de `hashes.txt` com o SHA-256 do `delphos\topbar.exe` e a URL da release em `instalar-tudo.ps1`, no mesmo commit.
3. Na release, anexe `dist\WinRust-Delphos-Setup.exe` e o `delphos\topbar.exe` duas vezes: como `topbar.exe` e como `instalar-barra-delphos.exe`.

Outras notas:

- O hash do `WinRust.exe` oficial aparece em `hashes.txt` e em `instalar.rs`; um teste garante que os dois são iguais.
- Prévia sem instalar: `topbar --preview bar|start|tray|quick|mixer|wifi|cal|menu|thumbs`, com `WINRUST_STYLE=delphos`.
  `TOPBAR_NET=sinal,internet,conectando` simula a rede (ex.: `-1,0,0` desconectado).
