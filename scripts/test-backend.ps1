# 后端测试辅助脚本
# 背景：windows-gnu 工具链的 `cargo test` 测试壳没有内嵌 Common-Controls v6 清单，
# 而 wry/tauri 静态导入 comctl32!TaskDialogIndirect（v5 无此导出），
# 导致 STATUS_ENTRYPOINT_NOT_FOUND (0xc0000139)。这里给测试壳补一份清单资源。
# 注意：仅用于本机 GNU 工具链；MSVC 工具链通常可直接 cargo test。

param(
  [string]$W64 = 'C:\pulse-work\w64\w64devkit\bin',
  [string]$Toolchain = 'C:\Users\user\.rustup\toolchains\stable-x86_64-pc-windows-gnu',
  [string]$TargetDir = 'C:\pulse-build4'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ($root -match '[^\x00-\x7F]') {
  Write-Warning '源码路径包含非 ASCII 字符：windres 无法读取 icon.ico，GNU 构建会失败。'
  Write-Warning '请把 Source 复制到纯英文路径（例如 C:\pulse-work\Source）后运行本脚本。'
  exit 1
}
$src = Join-Path $root 'src-tauri'
$res = Join-Path $env:TEMP 'ashare-pulse-test-res.o'
$rc = Join-Path $PSScriptRoot 'app.rc'

if (Test-Path $W64) {
  $env:PATH = "$W64;$Toolchain\bin;$env:PATH"
  $env:CC_x86_64_pc_windows_gnu = Join-Path $W64 'gcc.exe'
  $env:AR_x86_64_pc_windows_gnu = Join-Path $W64 'ar.exe'
  $sc = Join-Path $Toolchain 'lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained'
  $env:RUSTFLAGS = "-C linker=$sc\x86_64-w64-mingw32-gcc.exe -C link-self-contained=yes"
}

$windres = Get-Command windres.exe -ErrorAction SilentlyContinue
if ($windres) {
  Push-Location $PSScriptRoot
  try {
    & $windres.Source -i 'app.rc' -o $res -O coff
  } finally {
    Pop-Location
  }
  if (Test-Path $res) {
    $env:RUSTFLAGS = "$env:RUSTFLAGS -C link-arg=$res"
  } else {
    Write-Warning '清单资源编译失败，跳过注入；可能出现 0xc0000139。'
  }
} else {
  Write-Warning '未找到 windres，跳过清单注入；若出现 0xc0000139 请安装 w64devkit。'
}

# 测试壳静态依赖 WebView2Loader.dll，把构建输出目录加入 DLL 搜索路径
foreach ($candidate in @(
    (Join-Path $TargetDir 'release'),
    (Join-Path $TargetDir 'debug'),
    (Join-Path $src 'target\release')
  )) {
  if (Test-Path (Join-Path $candidate 'WebView2Loader.dll')) {
    $env:PATH = "$candidate;$env:PATH"
    break
  }
}

$cargo = Join-Path $Toolchain 'bin\cargo.exe'
if (!(Test-Path $cargo)) { $cargo = 'cargo' }
$env:CARGO_TARGET_DIR = $TargetDir

Push-Location $src
try {
  & $cargo test --lib -- --test-threads=1
  exit $LASTEXITCODE
} finally {
  Pop-Location
}
