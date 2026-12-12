@echo off
rem Stands in for pkg-config when scripts/check-linux.mjs type-checks the Linux build on Windows: every library is
rem "found", with a version newer than any crate asks for and no flags. Never used for a real build.
echo %* | findstr /C:"--modversion" >nul && (echo 999.0.0) || (echo.)
exit /b 0
