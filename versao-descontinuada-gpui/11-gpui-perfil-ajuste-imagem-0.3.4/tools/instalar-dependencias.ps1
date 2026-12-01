$ErrorActionPreference = 'Stop'
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }

function Write-Step([string]$Message) {
    Write-Host "`n$Message" -ForegroundColor Cyan
}

# Caminho temporário com nome único: evita conflito com um arquivo ainda travado por
# uma execução anterior (o erro "sendo usado por outro processo").
function New-TempDownloadPath([string]$Prefix, [string]$Extension) {
    $suffix = [guid]::NewGuid().ToString('N').Substring(0, 8)
    return Join-Path $env:TEMP ("{0}-{1}{2}" -f $Prefix, $suffix, $Extension)
}

# Pasta temporaria unica para um instalador cujo nome precisa ser fixo (ex.: rustup-init.exe).
function New-TempDownloadFolder {
    $folder = Join-Path $env:TEMP ("Botcord-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $folder -Force | Out-Null
    return $folder
}

# Baixa com algumas novas tentativas (antivírus ou rede podem interromper o download).
function Invoke-DownloadWithRetry([string]$Uri, [string]$OutFile) {
    $lastError = $null
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $Uri -OutFile $OutFile
            return
        } catch {
            $lastError = $_
            Write-Host "Falha no download (tentativa $attempt de 3). Aguardando e tentando de novo..." -ForegroundColor Yellow
            Start-Sleep -Seconds 3
        }
    }
    throw "Nao foi possivel baixar $Uri. Verifique a conexao e tente novamente. Detalhe: $($lastError.Exception.Message)"
}

# Instaladores do Visual Studio em execucao mantem o arquivo travado e podem conflitar com
# uma nova instalacao. Nao encerramos o processo: pedimos ao usuario para concluir ou fechar.
function Test-VsInstallerRunning {
    $names = @('vs_BuildTools', 'vs_bootstrapper', 'vs_installer', 'vs_installershell', 'vs_setup')
    return @(Get-Process -Name $names -ErrorAction SilentlyContinue).Count -gt 0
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

    if (Test-VsInstallerRunning) {
        throw 'Ja existe um instalador do Visual Studio em execucao. Conclua ou feche essa instalacao (no Gerenciador de Tarefas, procure vs_BuildTools, vs_installer ou setup) e execute o BAT novamente.'
    }

    $bootstrapper = New-TempDownloadPath 'Botcord-vs_BuildTools' '.exe'
    Invoke-DownloadWithRetry 'https://aka.ms/vs/stable/vs_buildtools.exe' $bootstrapper

    $arguments = @(
        '--quiet',
        '--wait',
        '--norestart',
        '--add', 'Microsoft.VisualStudio.Workload.VCTools',
        '--includeRecommended'
    )

    $process = Start-Process -FilePath $bootstrapper -ArgumentList $arguments -Wait -PassThru
    Remove-Item -LiteralPath $bootstrapper -Force -ErrorAction SilentlyContinue
    if ($process.ExitCode -notin @(0, 3010, 1641)) {
        throw "O instalador do Visual Studio terminou com codigo $($process.ExitCode)."
    }
    if ($process.ExitCode -in @(3010, 1641)) {
        Write-Host 'O instalador indicou que uma reinicializacao pode ser necessaria. Vou tentar continuar a compilacao.' -ForegroundColor Yellow
    }
}

function Invoke-RustupInit([string]$RustupExe) {
    $rustupArgs = @(
        '-y',
        '--default-host', 'x86_64-pc-windows-msvc',
        '--default-toolchain', 'stable',
        '--profile', 'minimal',
        '--no-modify-path'
    )
    # Chamada direta (nao Start-Process) para a mensagem de erro do rustup aparecer no console.
    # Out-Host manda a saida direto ao console: assim a funcao devolve so o codigo de saida.
    & $RustupExe @rustupArgs | Out-Host
    return [int]$LASTEXITCODE
}

# Move (nao apaga) uma instalacao incompleta do rustup de uma tentativa anterior.
function Move-StaleRustupHome {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    foreach ($dir in @((Join-Path $env:USERPROFILE '.rustup'), $cargoHome)) {
        if (Test-Path $dir) {
            $target = "$dir.antigo-$stamp"
            try {
                Rename-Item -LiteralPath $dir -NewName (Split-Path $target -Leaf) -ErrorAction Stop
                Write-Host "Instalacao anterior incompleta movida para: $target" -ForegroundColor Yellow
            } catch {
                Write-Host "Nao foi possivel mover $dir (talvez um programa esteja usando a pasta). Feche terminais e o VS Code e tente de novo." -ForegroundColor Yellow
            }
        }
    }
}

function Install-Rust {
    Write-Step 'Instalando Rust stable e Cargo para Windows x64 (MSVC)...'
    $cargoBin = Join-Path $cargoHome 'bin'
    if (-not (Test-Path (Join-Path $cargoBin 'rustup.exe'))) {
        # O rustup decide o que fazer pelo NOME do arquivo: precisa ser rustup-init.exe.
        # Por isso o nome unico fica na pasta temporaria, nunca no nome do arquivo.
        $rustupDir = New-TempDownloadFolder
        $rustupExe = Join-Path $rustupDir 'rustup-init.exe'
        Invoke-DownloadWithRetry 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe' $rustupExe

        $code = Invoke-RustupInit $rustupExe
        if ($code -ne 0) {
            Write-Host "O rustup terminou com codigo $code. Limpando uma instalacao incompleta e tentando novamente..." -ForegroundColor Yellow
            Move-StaleRustupHome
            Start-Sleep -Seconds 2
            $code = Invoke-RustupInit $rustupExe
        }
        Remove-Item -LiteralPath $rustupDir -Recurse -Force -ErrorAction SilentlyContinue
        if ($code -ne 0) {
            throw "O instalador do Rust terminou com codigo $code (duas tentativas). Veja a mensagem do rustup acima. Se ela citar 'Access is denied' ou 'being used by another process', feche o antivirus de tempo real temporariamente ou exclua a pasta $env:USERPROFILE\.rustup, e execute o BAT de novo."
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
