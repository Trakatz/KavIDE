@echo off
rem Downloads Java and the language tools next to KavIDE.exe. No admin rights needed.
rem Only some: "Install Tools.cmd" jdk python node
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0get-tools.ps1" -Root "%~dp0." %*
pause
