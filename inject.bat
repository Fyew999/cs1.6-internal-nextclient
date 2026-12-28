@echo off
"%~dp0lancet32.exe" -p hl.exe -d "%~dp0dist\simona_cs16.dll"
exit /b %errorlevel%
