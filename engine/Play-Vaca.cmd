@echo off
setlocal EnableExtensions DisableDelayedExpansion
if not "%~1"=="" if /i not "%~1"=="pareto-residency" (
  echo Usage: Play-Vaca.cmd pareto-residency 1>&2
  exit /b 2
)
if not defined VACA_GAME_DIR set "VACA_GAME_DIR=%~dp0..\GTA6.Xbox.v1.0.2.1"
if not exist "%VACA_GAME_DIR%\game_scarlett_master.exe" (
  echo Set VACA_GAME_DIR to your own dump folder containing game_scarlett_master.exe. 1>&2
  exit /b 2
)
set "runner=%~dp0vaca-3d-rtx-pareto-residency.exe"
if not exist "%runner%" set "runner=%~dp0target\release\vaca.exe"
if not exist "%runner%" (
  echo Extract the Windows release or run cargo build --release --locked -p vaca. 1>&2
  exit /b 2
)
if not defined VACA_AMBIENT_AIR set "VACA_AMBIENT_AIR=1.5"
if not defined VACA_CACHE_DIR if defined VACA_HOME set "VACA_CACHE_DIR=%VACA_HOME%\cache-pareto"
if not defined VACA_CACHE_DIR set "VACA_CACHE_DIR=%LOCALAPPDATA%\Vaca\cache-pareto"
if not defined VACA_TEXTURE_NO_WAIT set "VACA_TEXTURE_NO_WAIT=1"
if not defined VACA_RELAY set "VACA_RELAY=2"
if not defined VACA_WIDE_BACK set "VACA_WIDE_BACK=1"
if not defined VACA_CARD_REHASH_RUNS set "VACA_CARD_REHASH_RUNS=1"
if not defined VACA_JOIN_COPIES set "VACA_JOIN_COPIES=1"
if not defined VACA_INDIRECT_WINDOW set "VACA_INDIRECT_WINDOW=1"
if not defined VACA_RELAY_COPY set "VACA_RELAY_COPY=1"
if not defined VACA_CARD_STEPS set "VACA_CARD_STEPS=2"
if not defined VACA_INDIRECT_BATCH set "VACA_INDIRECT_BATCH=2"
if not defined VACA_MAP_THREADS set "VACA_MAP_THREADS=1"
if not defined VACA_CARD_AWAKE set "VACA_CARD_AWAKE=0"
if not defined VACA_SHOW_AFTER set "VACA_SHOW_AFTER=1"
if not defined VACA_AMBIENT set "VACA_AMBIENT=0.8"
if not defined VACA_THIN set "VACA_THIN=1"
if not defined VACA_JOIN_PARTS set "VACA_JOIN_PARTS=8"
if not defined VACA_UPLOAD_AHEAD set "VACA_UPLOAD_AHEAD=1"
if not defined VACA_LEVELS_ON_DEMAND set "VACA_LEVELS_ON_DEMAND=1"
if not defined VACA_CARD_BUFFERS_MIN_KB set "VACA_CARD_BUFFERS_MIN_KB=64"
if not defined VACA_LOG if not defined RUST_LOG set "VACA_LOG=warn"
"%runner%" run "%VACA_GAME_DIR%\game_scarlett_master.exe" --console series-s --execute
exit /b %errorlevel%
