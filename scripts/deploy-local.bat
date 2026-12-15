@echo off
setlocal
title Joshua Launcher - deploy local build
set "SCRIPT=%~dp0deploy-local.ps1"
if not exist "%SCRIPT%" (
  echo ERROR: scripts\deploy-local.ps1 was not found.
  echo.
  pause
  endlocal & exit /b 1
)
echo Deploying the local build to the installed Joshua Launcher...
echo.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT%" %*
set "RC=%ERRORLEVEL%"
echo.
if not "%RC%"=="0" (
  echo ERROR: deploy failed ^(exit %RC%^).
  echo Close Joshua Launcher and the game first, or run: %~nx0 -Stop
) else (
  echo Done. Open Joshua Launcher from its shortcut; the bundle refreshes on start.
)
echo.
pause
endlocal & exit /b %RC%
