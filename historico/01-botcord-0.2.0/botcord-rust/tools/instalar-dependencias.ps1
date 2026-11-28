$ErrorActionPreference = 'Stop'
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }

function Write-Step([string]$Message) {
    Write-Host "`n$Message" -ForegroundColor Cyan
}

function Test-IsAdministrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = New-Object Security.Principal.WindowsPrincipal($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Get-VsWherePath {
    return Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
}

function Test-MsvcTools {
    $vswhere = Get-VsWherePath
    if (-not (Test-Path $vswhere)) { return $false }

    $installPath = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
    if ($LASTEXITCODE -ne 0 -or -not $installPath) { return $false }

    $vcvars = Join-Path $installPath 'VC\Auxiliary\Build\vcvars64.bat'
    return (Test-Path $vcvars)
}

function Test-WindowsSdk {
    $sdkLib = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\Lib'
    if (-not (Test-Path $sdkLib)) { return $false }
    return [bool](Get-ChildItem -Path $sdkLib -Directory -ErrorAction SilentlyContinue | Select-Object -First 1)
}

function Install-MsvcBuildTools {
    Write-Step 'Baixando os Microsoft Visual Studio Build Tools e o workload C++ (MSVC + Windows SDK)...'
    Write-Host 'O instalador pode baixar varios gigabytes. O download e a instalacao sao feitos diretamente dos servidores oficiais da Microsoft.' -ForegroundColor Yellow

    $bootstrapper = Join-Path $env:TEMP 'Botcord-vs_BuildTools.exe'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://aka.ms/vs/stable/vs_buildtools.exe' -OutFile $bootstrapper

    $arguments = @(
        '--quiet',
        '--wait',
        '--norestart',
        '--add', 'Microsoft.VisualStudio.Workload.VCTools',
        '--includeRecommended'
    )

    $process = Start-Process -FilePath $bootstrapper -ArgumentList $arguments -Wait -PassThru
    if ($process.ExitCode -notin @(0, 3010, 1641)) {
        throw "O instalador do Visual Studio terminou com codigo $($process.ExitCode)."
    }
    if ($process.ExitCode -in @(3010, 1641)) {
        Write-Host 'O instalador indicou que uma reinicializacao pode ser necessaria. Vou tentar continuar a compilacao.' -ForegroundColor Yellow
    }
}

function Install-Rust {
    Write-Step 'Instalando Rust stable e Cargo para Windows x64 (MSVC)...'
    $cargoBin = Join-Path $cargoHome 'bin'
    $rustupExe = Join-Path $env:TEMP 'Botcord-rustup-init.exe'

    if (-not (Test-Path (Join-Path $cargoBin 'rustup.exe'))) {
        Invoke-WebRequest -UseBasicParsing -Uri 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe' -OutFile $rustupExe
        $arguments = @(
            '-y',
            '--default-host', 'x86_64-pc-windows-msvc',
            '--default-toolchain', 'stable',
            '--profile', 'minimal',
            '--no-modify-path'
        )
        $process = Start-Process -FilePath $rustupExe -ArgumentList $arguments -Wait -PassThru
        if ($process.ExitCode -ne 0) {
            throw "O instalador do Rust terminou com codigo $($process.ExitCode)."
        }
    }

    $env:PATH = "$cargoBin;$env:PATH"
    $rustup = Join-Path $cargoBin 'rustup.exe'
    if (-not (Test-Path $rustup)) {
        throw 'O instalador terminou, mas rustup.exe nao foi encontrado em %USERPROFILE%\.cargo\bin.'
    }

    & $rustup toolchain install stable --profile minimal
    if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel instalar o toolchain stable do Rust.' }

    & $rustup default stable
    if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel definir o toolchain stable como padrao.' }

    & $rustup target add x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel instalar o alvo x86_64-pc-windows-msvc.' }
}

try {
    $needMsvc = -not (Test-MsvcTools) -or -not (Test-WindowsSdk)
    $cargoBin = Join-Path $cargoHome 'bin'
    $hasRustup = Test-Path (Join-Path $cargoBin 'rustup.exe')

    if ($needMsvc -and -not (Test-IsAdministrator)) {
        throw 'A instalacao do MSVC/Windows SDK precisa de permissao de administrador. Execute o BAT novamente e aceite a solicitacao do Windows.'
    }

    if ($needMsvc) {
        Install-MsvcBuildTools
    } else {
        Write-Step 'MSVC e Windows SDK ja estao instalados. Nenhuma reinstalacao sera feita.'
    }

    if (-not $hasRustup) {
        Install-Rust
    } else {
        Write-Step 'Rustup ja esta instalado. Verificando o toolchain stable...'
        $env:PATH = "$cargoBin;$env:PATH"
        $rustup = Join-Path $cargoBin 'rustup.exe'
        & $rustup toolchain install stable --profile minimal
        if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel instalar/atualizar o toolchain stable do Rust.' }
        & $rustup default stable
        if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel definir o toolchain stable como padrao.' }
        & $rustup target add x86_64-pc-windows-msvc
        if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel instalar o alvo x86_64-pc-windows-msvc.' }
    }

    if (-not (Test-MsvcTools)) {
        throw 'O instalador terminou, mas os componentes MSVC ainda nao foram detectados. Reinicie o Windows e execute o BAT novamente.'
    }
    if (-not (Test-WindowsSdk)) {
        throw 'O Windows SDK ainda nao foi detectado. Reinicie o Windows e execute o BAT novamente.'
    }

    Write-Step 'Dependencias verificadas com sucesso.'
    exit 0
}
catch {
    Write-Host "`n[ERRO] $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
