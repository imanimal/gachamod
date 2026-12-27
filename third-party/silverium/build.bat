@echo off
rem /d1trimfile keeps the folder's path out of the file, /Brepro makes the same file each time.
rem Builds SilveriumRuntime-2.1.0-gachamod2.asi here. Needs the C++ build tools of Visual Studio 2022.
call "%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cd /d %~dp0
if not exist out mkdir out
set FLAGS=/nologo /c /O2 /Ob2 /MT /W3 /DNDEBUG /DWIN32 /D_WINDOWS /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE "/d1trimfile:%CD%" /Iminhook\include /I..\anomaly\inc /Foout\
cl %FLAGS% minhook\src\buffer.c minhook\src\hook.c minhook\src\trampoline.c minhook\src\hde\hde64.c || exit /b 1
cl %FLAGS% /std:c++20 /EHsc SilveriumRuntime.cpp || exit /b 1
link /nologo /DLL /INCREMENTAL:NO /Brepro /OUT:out\SilveriumRuntime.asi /IMPLIB:out\SilveriumRuntime.lib out\buffer.obj out\hook.obj out\trampoline.obj out\hde64.obj out\SilveriumRuntime.obj kernel32.lib user32.lib advapi32.lib bcrypt.lib || exit /b 1
copy /y out\SilveriumRuntime.asi SilveriumRuntime-2.1.0-gachamod2.asi >nul
