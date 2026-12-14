@echo off
setlocal enableextensions
rem Compila CRIPTA en Windows. Colocalo en la carpeta del juego (donde esta Cargo.toml) y haz doble clic.
cd /d "%~dp0"
title Compilar CRIPTA

if not exist Cargo.toml goto :nocargo_toml

rem ---------- 1. Rust ----------
if exist "%USERPROFILE%\.cargo\bin" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if %errorlevel%==0 goto :have_rust

echo.
echo ==^> Instalando Rust ^(rustup^) en tu carpeta de usuario
curl -L --fail -o "%TEMP%\rustup-init.exe" https://win.rustup.rs/x86_64
if errorlevel 1 goto :err_download
"%TEMP%\rustup-init.exe" -y
if errorlevel 1 goto :err_rustup
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>nul
if errorlevel 1 goto :err_rustup

:have_rust

rem ---------- 2. Herramientas de C++ de Visual Studio (enlazador MSVC) ----------
where link >nul 2>nul
if %errorlevel%==0 goto :have_msvc

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
set "VSPATH="
if not exist "%VSWHERE%" goto :no_msvc
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSPATH=%%i"
if defined VSPATH goto :have_msvc

:no_msvc
echo.
echo ==^> Faltan las "Build Tools" de Visual Studio ^(C++^). Intentando instalarlas con winget...
echo     Windows pedira permisos de administrador.
where winget >nul 2>nul
if errorlevel 1 goto :err_msvc
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
if errorlevel 1 goto :err_msvc

:have_msvc

rem ---------- 3. Compilar ----------
echo.
echo ==^> Compilando en modo release ^(la primera vez tarda unos minutos^)
cargo build --release
if errorlevel 1 goto :err_build

rem ---------- 4. Dejar el ejecutable a mano ----------
if not exist dist mkdir dist
if not exist "target\release\cripta.exe" goto :err_noexe
copy /Y "target\release\cripta.exe" "dist\cripta.exe" >nul

echo.
echo ==^> Listo
echo Ejecutable: %CD%\dist\cripta.exe
echo.
pause
exit /b 0

:nocargo_toml
echo ERROR: No encuentro Cargo.toml. Pon este script dentro de la carpeta del juego.
pause
exit /b 1

:err_download
echo ERROR: No pude descargar rustup. Comprueba tu conexion o instala Rust desde https://rustup.rs
pause
exit /b 1

:err_rustup
echo ERROR: La instalacion de Rust fallo. Instalalo a mano desde https://rustup.rs y vuelve a ejecutar este script.
pause
exit /b 1

:err_msvc
echo ERROR: No se pudieron instalar las Build Tools de C++.
echo Instalalas desde https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo ^(marca "Desarrollo para el escritorio con C++"^) y vuelve a ejecutar este script.
pause
exit /b 1

:err_build
echo ERROR: La compilacion fallo. Revisa los mensajes de arriba.
pause
exit /b 1

:err_noexe
echo ERROR: La compilacion termino pero no encuentro target\release\cripta.exe
pause
exit /b 1
