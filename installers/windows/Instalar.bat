@echo off
chcp 65001 >nul
title Instalador de Sustancias Peligrosas
echo.
echo  Instalador de Sustancias Peligrosas
echo  Este instalador compila la aplicacion en tu equipo.
echo.
echo  Revise el contenido de install.ps1 antes de continuar.
set /p CONFIRM=" Continuar (S/N)? "
if /I not "%CONFIRM%"=="S" exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1"
echo.
pause
