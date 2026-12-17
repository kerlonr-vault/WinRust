; Assistente de instalação da barra Delphos (Inno Setup 6.7+).
; Compilar: delphos\instalador\compilar.ps1  (compila a barra e gera dist\WinRust-Delphos-Setup.exe)
; O trabalho de verdade é do próprio topbar.exe (plugins/topbar/src/instalar.rs), chamado com --instalar --assistente:
; este assistente só o leva até o PC, mostra o progresso e o resultado.

#ifndef Versao
  #define Versao "3"
#endif
#ifndef Barra
  #define Barra "..\..\target\release\topbar.exe"
#endif

[Setup]
AppId={{6F1C5D2E-8B7A-4E4B-9C3D-DE1F05A0B7C3}
AppName=WinRust Delphos
AppVersion={#Versao}
AppVerName=WinRust Delphos {#Versao}
AppPublisher=kerlonr
AppPublisherURL=https://github.com/kerlonr-vault/WinRust
AppSupportURL=https://github.com/kerlonr-vault/WinRust/blob/main/delphos/LEIAME.md
VersionInfoDescription=Instalador da barra WinRust Delphos
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; a barra vai para C:\Program Files\topbar, onde o WinRust a procura: não há pasta a escolher
CreateAppDir=no
DisableProgramGroupPage=yes
DisableWelcomePage=no
; desfazer é pelo WinRust.exe (Remover tudo) ou por delphos\instalar.ps1 -Desfazer, como no LEIAME
Uninstallable=no
WizardStyle=modern dark
WizardImageFile=lateral.png,lateral@2x.png
WizardSmallImageFile=pequeno.png,pequeno@2x.png
SetupIconFile=icone.ico
OutputDir=..\..\dist
OutputBaseFilename=WinRust-Delphos-Setup
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
pt.WelcomeLabel1=Barra WinRust Delphos
pt.WelcomeLabel2=Este assistente instala a barra do WinRust no visual Delphos: grafite, azul gelo e ícones de linha.%n%nSe o PC ainda não tem o WinRust, o WinRust oficial v0.5.8 é baixado antes e só é usado se o SHA-256 conferir. Isso leva alguns minutos e precisa de internet.%n%nFeche os programas abertos antes de continuar: a barra é reiniciada no fim.
pt.ReadyLabel2b=Clique em Instalar para trocar a barra. O registro fica em C:\ProgramData\WinRust\instalar-delphos.log.
pt.FinishedHeadingLabel=Barra Delphos instalada
pt.FinishedLabelNoIcons=A barra Delphos está rodando.%n%nPara voltar à barra original: abra o WinRust.exe como administrador e clique em Remover tudo, ou rode delphos\instalar.ps1 -Desfazer.

[Files]
Source: "{#Barra}"; DestDir: "{tmp}"; Flags: ignoreversion

[Code]
var
  Falhou: Boolean;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Codigo: Integer;
begin
  if CurStep <> ssPostInstall then
    Exit;
  WizardForm.StatusLabel.Caption := 'Instalando a barra Delphos (o download do WinRust, se faltar, leva alguns minutos)...';
  WizardForm.ProgressGauge.Style := npbstMarquee;
  Falhou := not Exec(ExpandConstant('{tmp}\topbar.exe'), '--instalar --assistente', '', SW_HIDE, ewWaitUntilTerminated, Codigo) or (Codigo <> 0);
  WizardForm.ProgressGauge.Style := npbstNormal;
  if Falhou then
    SuppressibleMsgBox('A instalação não terminou.' + #13#10#13#10 + 'Detalhes em ' + ExpandConstant('{commonappdata}\WinRust\instalar-delphos.log'), mbError, MB_OK, IDOK);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and Falhou then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'A instalação não terminou';
    WizardForm.FinishedLabel.Caption := 'Veja o motivo em ' + ExpandConstant('{commonappdata}\WinRust\instalar-delphos.log') + ' e rode o instalador de novo.';
  end;
end;
