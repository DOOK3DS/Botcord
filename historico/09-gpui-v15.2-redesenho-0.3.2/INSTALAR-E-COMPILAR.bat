@echo off
setlocal EnableExtensions
chcp 65001 >nul
title Botcord - Preparar dependencias e compilar

cd /d "%~dp0"
set "BOTCORD_ROOT=%~dp0"
set "BOTCORD_BATCH=%~f0"
set "BOTCORD_DIR=%~dp0"
if not defined CARGO_HOME set "CARGO_HOME=%USERPROFILE%\.cargo"
set "PATH=%CARGO_HOME%\bin;%PATH%"

if not exist "%~dp0Cargo.toml" (
    echo [ERRO] Nao encontrei Cargo.toml.
    echo Extraia o ZIP inteiro e execute este BAT dentro da pasta botcord-rust.
    goto :FAIL
)

rem Este pacote gera um executavel Windows x64 usando o alvo MSVC.
if /i not "%PROCESSOR_ARCHITECTURE%"=="AMD64" if /i not "%PROCESSOR_ARCHITEW6432%"=="AMD64" (
    echo [ERRO] Este instalador foi preparado para Windows 10/11 de 64 bits x64.
    goto :FAIL
)

call :FIND_MSVC
set "NEED_ADMIN=0"
if not defined VCVARS set "NEED_ADMIN=1"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$p=Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Lib'; if ((Test-Path $p) -and (Get-ChildItem -Path $p -Directory -ErrorAction SilentlyContinue | Select-Object -First 1)) { exit 0 } else { exit 1 }"
if errorlevel 1 set "NEED_ADMIN=1"

if "%NEED_ADMIN%"=="1" (
    powershell -NoProfile -ExecutionPolicy Bypass -Command "$id=[Security.Principal.WindowsIdentity]::GetCurrent(); $p=New-Object Security.Principal.WindowsPrincipal($id); if($p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){exit 0}else{exit 1}"
    if errorlevel 1 goto :ELEVATE
)

echo.
echo ============================================================
echo  BOTCORD - VERIFICANDO E INSTALANDO AS DEPENDENCIAS
echo ============================================================
echo.

if not exist "%~dp0tools\instalar-dependencias.ps1" (
    echo [ERRO] Arquivo tools\instalar-dependencias.ps1 nao encontrado.
    goto :FAIL
)

powershell -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\instalar-dependencias.ps1"
if errorlevel 1 (
    echo.
    echo [ERRO] Nao foi possivel preparar todas as dependencias.
    goto :FAIL
)

set "PATH=%CARGO_HOME%\bin;%PATH%"
call :FIND_MSVC
if not defined VCVARS (
    echo [ERRO] Nao encontrei vcvars64.bat depois da instalacao do MSVC.
    echo Verifique se o Visual Studio Build Tools terminou a instalacao corretamente.
    goto :FAIL
)

echo.
echo [2/3] Carregando o ambiente de compilacao MSVC...
call "%VCVARS%" >nul
if errorlevel 1 (
    echo [ERRO] Nao foi possivel carregar o ambiente do compilador MSVC.
    goto :FAIL
)

where link.exe >nul 2>&1
if errorlevel 1 (
    echo [ERRO] O linker link.exe continua indisponivel.
    echo Reinicie o Windows e execute este arquivo novamente.
    goto :FAIL
)
where cl.exe >nul 2>&1
if errorlevel 1 (
    echo [ERRO] O compilador C++ cl.exe nao foi encontrado.
    goto :FAIL
)
where cargo >nul 2>&1
if errorlevel 1 (
    echo [ERRO] Cargo nao foi encontrado. Verifique a instalacao do Rust.
    goto :FAIL
)

echo.
echo Versao do Rust:
rustc --version
echo Versao do Cargo:
cargo --version

echo.
echo ============================================================
echo  [3/3] COMPILANDO O BOTCORD EM MODO RELEASE
echo ============================================================
echo.
echo A primeira compilacao pode demorar e baixar as bibliotecas do projeto.
echo Nao feche esta janela enquanto a compilacao estiver em andamento.
echo.

cargo build --release
if errorlevel 1 (
    echo.
    echo [ERRO] A compilacao falhou. A mensagem acima indica o motivo.
    echo O codigo-fonte permanece nesta pasta; veja as mensagens do Cargo acima.
    goto :FAIL
)

if not exist "%~dp0target\release\botcord.exe" (
    echo [ERRO] Cargo terminou, mas target\release\botcord.exe nao foi encontrado.
    goto :FAIL
)

copy /Y "%~dp0target\release\botcord.exe" "%~dp0Botcord.exe" >nul
if errorlevel 1 (
    echo [ERRO] O executavel foi compilado, mas nao consegui copia-lo para a pasta principal.
    echo Ele esta em target\release\botcord.exe.
    goto :FAIL
)

echo.
echo ============================================================
echo  COMPILACAO CONCLUIDA!
echo ============================================================
echo.
echo Executavel criado em:
echo %~dp0Botcord.exe
echo.
echo Voce ja pode fechar esta janela e abrir Botcord.exe.
echo O token do bot nao e necessario para compilar; ele sera pedido no aplicativo.
goto :SUCCESS

:ELEVATE
echo.
echo Algumas dependencias precisam ser instaladas e exigem administrador.
echo O Windows vai mostrar a solicitacao de Controle de Conta de Usuario (UAC).
echo.
powershell -NoProfile -ExecutionPolicy Bypass -Command "Start-Process -FilePath $env:BOTCORD_BATCH -WorkingDirectory $env:BOTCORD_DIR -Verb RunAs -Wait"
if errorlevel 1 (
    echo.
    echo [ERRO] A elevacao foi cancelada ou nao pode ser iniciada.
    goto :FAIL
)
exit /b 0

:FIND_MSVC
set "VCVARS="
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" exit /b 0
set "VSINSTALL="
for /f "usebackq delims=" %%V in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSINSTALL=%%V"
if defined VSINSTALL if exist "%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat" set "VCVARS=%VSINSTALL%\VC\Auxiliary\Build\vcvars64.bat"
exit /b 0

:SUCCESS
echo.
pause
exit /b 0

:FAIL
echo.
echo Consulte a mensagem de erro acima. Nenhuma configuracao do seu codigo-fonte foi apagada.
echo.
pause
exit /b 1
