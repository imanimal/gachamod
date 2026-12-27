@echo off
rem /d1trimfile keeps the folder's path out of the file.
rem Builds mod-manager-3.2.1-gachamod2.dll here. Needs the C++ build tools of Visual Studio 2022.
call "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cd /d %~dp0
if not exist out mkdir out
cl /nologo /std:c++20 /O2 /MD /EHsc /W3 /utf-8 /permissive- /DNDEBUG /DUNICODE /D_UNICODE /DWIN32_LEAN_AND_MEAN /DNOMINMAX "/d1trimfile:%CD%" /Iinclude /Iinc /Foout\ /LD plugins\ModManager\plugin.cpp /link /OUT:out\plugin.dll /Brepro kernel32.lib user32.lib advapi32.lib
if not errorlevel 1 copy /y out\plugin.dll mod-manager-3.2.1-gachamod2.dll >nul
