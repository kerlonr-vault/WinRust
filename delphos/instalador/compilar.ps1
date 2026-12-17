# Gera dist\WinRust-Delphos-Setup.exe: compila e testa a barra (delphos\compilar.ps1) e monta o assistente com o Inno Setup.
# Precisa, uma vez, além do que pede delphos\compilar.ps1: winget install JRSoftware.InnoSetup --scope user
# A arte (ícone e imagens) já está nesta pasta; para redesenhar: python delphos\instalador\arte.py
param([string]$Versao = '3')
$ErrorActionPreference = 'Stop'
& (Join-Path (Split-Path $PSScriptRoot) 'compilar.ps1')
$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'falta o Inno Setup 6 (veja o começo deste arquivo)' }
& $iscc /Q "/DVersao=$Versao" (Join-Path $PSScriptRoot 'WinRust-Delphos.iss'); if ($LASTEXITCODE) { throw 'o Inno Setup não montou o assistente' }
$exe = Join-Path (Split-Path (Split-Path $PSScriptRoot)) 'dist\WinRust-Delphos-Setup.exe'
"pronto: $exe"
(Get-FileHash $exe).Hash.ToLower()
