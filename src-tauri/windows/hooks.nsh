; gachamod's additions to the installer (tauri.conf.json: bundle > windows > nsis > installerHooks).

; gachamod setup (src-setup) does repair and uninstall in the app's theme. scripts/build-installer.mjs puts it here
; while the installer builds; a plain `tauri build` leaves it out and keeps NSIS's own uninstall entry. Defined at the
; top: inside a macro, __FILEDIR__ is the folder of the generated installer.nsi.
!define GACHAMOD_SETUP_EXE "${__FILEDIR__}\..\..\target\gachamod-setup\setup.exe"
!include "${__FILEDIR__}\files.nsh"
; Set while the data goes too ("Delete the application data"). Tauri's template would take the whole folder, the mods in it
; included, so the hooks do its part and the template finds the box unticked.
Var GachamodDeleteData
; The quickstart shortcut's icon (gacha-core shortcuts.rs writes the same file when it's missing).
!define GACHAMOD_QUICKSTART_ICO "${__FILEDIR__}\..\icons\quickstart.ico"

; Quickstarts open gachamod through Explorer and their own link scheme (quickstart.gachamod://play), not gachamod.exe
; itself: Windows draws its administrator shield over a shortcut to an exe that runs as administrator, right on the
; quickstart badge. See gacha-core shortcuts.rs.
!macro SetQuickstartScheme
  WriteRegStr HKCU "Software\Classes\quickstart.gachamod" "" "URL:gachamod quickstart"
  WriteRegStr HKCU "Software\Classes\quickstart.gachamod" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\quickstart.gachamod\DefaultIcon" "" '"$INSTDIR\${MAINBINARYNAME}.exe",0'
  WriteRegStr HKCU "Software\Classes\quickstart.gachamod\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
!macroend

; Pushes 1 when the desktop quickstart `lnk` opens this copy: gachamod.exe itself (made before the scheme), or a
; quickstart.gachamod://play link while that scheme opens this copy. Uses $0 to $3, like IsShortcutTarget.
!macro QuickstartOpensHere lnk
  !insertmacro IsShortcutTarget "${lnk}" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $3
  ${If} $3 <> 1
    ReadRegStr $2 HKCU "Software\Classes\quickstart.gachamod\shell\open\command" ""
    ${If} $2 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
      ${If} $0 P<> 0
        ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}", .r1)'
        ${If} $1 P<> 0
          ${IPersistFile::Load} $1 '("${lnk}", ${STGM_READ})'
          ${IShellLink::GetArguments} $0 '(.r2, ${NSIS_MAX_STRLEN})'
          ; "quickstart.gachamod://play" is 26 characters
          StrCpy $2 $2 26
          ${If} $2 == "quickstart.gachamod://play"
            StrCpy $3 1
          ${EndIf}
          ${IUnknown::Release} $1 ""
        ${EndIf}
        ${IUnknown::Release} $0 ""
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Push $3
!macroend

; gachamod-cli.exe, the command line, is a second program of the app, so Tauri packs it in and takes it out by itself. One
; that still waits for an answer (a chatbot's download) would keep the file from being replaced or deleted, so it closes.
; Nothing is lost: gachamod does the work.
!macro CloseCommandLine
  Push $R0
  Push $0
  !insertmacro RestartManager_StartSession $R0
  ${If} $R0 != ""
    !insertmacro RestartManager_RegisterFile $R0 "$INSTDIR\gachamod-cli.exe"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmShutdown(p R0, i ${RmForceShutdown}, p 0) i .r0'
    ${EndIf}
    !insertmacro RestartManager_EndSession $R0
  ${EndIf}
  Pop $0
  Pop $R0
!macroend

; A picked folder with other things in it gets a gachamod folder in it. The copy that's there stays where it is, also in a
; folder it shares with a game: an uninstall.exe the game put back in there since is kept under another name.
!macro NSIS_HOOK_PREINSTALL
  Push $R0
  ReadRegStr $R0 SHCTX "${UNINSTKEY}" "InstallLocation"
  ${If} $R0 != '"$INSTDIR"'
    !insertmacro OwnFolder
    SetOutPath $INSTDIR
  ${ElseIf} ${FileExists} "$INSTDIR\uninstall.exe"
    !insertmacro IsOurs "$INSTDIR\uninstall.exe"
    Pop $R0
    ${If} $R0 = 0
      Rename "$INSTDIR\uninstall.exe" "$INSTDIR\uninstall (not gachamod).exe"
    ${EndIf}
  ${EndIf}
  Pop $R0
  ${If} ${FileExists} "$INSTDIR\gachamod-cli.exe"
    !insertmacro CloseCommandLine
  ${EndIf}
!macroend

; Settings, AI helper can put this folder on the player's PATH. gachamod-cli takes it off again, and only that: NSIS would cut
; a long PATH short. An update leaves it there.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    StrCpy $GachamodDeleteData 1
    StrCpy $DeleteAppDataCheckboxState 0
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\gachamod-cli.exe"
    !insertmacro CloseCommandLine
    ${If} $UpdateMode <> 1
      Push $R0
      nsExec::Exec /TIMEOUT=10000 '"$INSTDIR\gachamod-cli.exe" path off'
      Pop $R0
      Pop $R0
    ${EndIf}
  ${EndIf}
!macroend

; Zenless Zone Zero and some other games run as administrator, and Windows keeps keys from a program that doesn't
; away from them. The player chooses whether gachamod starts as administrator: asked once, on a fresh install with the
; full installer, Yes by default. HKCU\Software\gachamod keeps the answer (`admin`, which Settings also writes), so an
; upgrade that uninstalls the old version first puts it back without asking. Updates and quiet installs don't ask.
!macro NSIS_HOOK_POSTINSTALL
  Push $R0
  ReadRegStr $R0 HKCU "Software\gachamod" "adminAsked"
  ${If} $R0 != "1"
  ${AndIfNot} ${Silent}
  ${AndIf} $PassiveMode != 1
  ${AndIf} $UpdateMode != 1
    WriteRegStr HKCU "Software\gachamod" "adminAsked" "1"
    WriteRegStr HKCU "Software\gachamod" "admin" "0"
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON1 "Run gachamod as administrator?$\r$\n$\r$\nNeeded for the in-game menu, profile hotkeys, and reloads in games that run as administrator, like Zenless Zone Zero. Windows asks for permission each time gachamod starts.$\r$\n$\r$\nYou can change this later in Settings." /SD IDNO IDNO gachamod_admin_no
      WriteRegStr HKCU "Software\gachamod" "admin" "1"
    gachamod_admin_no:
  ${EndIf}
  ; Windows' "Run this program as an administrator" for gachamod.exe, unless the exe already has its own flags
  ReadRegStr $R0 HKCU "Software\gachamod" "admin"
  ${If} $R0 == "1"
    ReadRegStr $R0 HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe"
    ${If} $R0 == ""
      WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe" "~ RUNASADMIN"
    ${EndIf}
  ${EndIf}

  ; gachamod setup next to gachamod, and Windows' uninstall entry pointed at it
  ; (in a folder shared with a game, a setup.exe can be the game's: that one stays, and NSIS's own uninstaller is used)
  !insertmacro IsOurs "$INSTDIR\setup.exe"
  Pop $R0
  !if /FileExists "${GACHAMOD_SETUP_EXE}"
    ${If} $R0 = 1
    ${OrIfNot} ${FileExists} "$INSTDIR\setup.exe"
      SetOverwrite try
      File "/oname=setup.exe" "${GACHAMOD_SETUP_EXE}"
      SetOverwrite on
      !insertmacro IsOurs "$INSTDIR\setup.exe"
      Pop $R0
    ${EndIf}
  !endif
  ${If} $R0 = 1
    WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" '"$INSTDIR\setup.exe" --uninstall'
    WriteRegStr SHCTX "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
    WriteRegStr SHCTX "${UNINSTKEY}" "ModifyPath" '"$INSTDIR\setup.exe"'
    WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" 0
  ${EndIf}

  ; A quiet install makes a desktop shortcut. gachamod setup has a box for it and keeps the answer in
  ; `desktopShortcut`, so a repair leaves the desktop as the player set it.
  ${If} ${Silent}
  ${AndIf} $UpdateMode <> 1
    ReadRegStr $R0 HKCU "Software\gachamod" "desktopShortcut"
    ${If} $R0 == "0"
      !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      Pop $R0
      ${If} $R0 = 1
        Delete "$DESKTOP\${PRODUCTNAME}.lnk"
      ${EndIf}
    ${EndIf}
  ${EndIf}

  ; The quickstart shortcut starts the game gachamod last had open, with mods (gachamod://play). gachamod setup asks
  ; for it and keeps the answer in `quickstartShortcut`, which Settings also writes. Updates leave the desktop alone.
  SetOverwrite try
  File "/oname=quickstart.ico" "${GACHAMOD_QUICKSTART_ICO}"
  SetOverwrite on
  ${If} $UpdateMode <> 1
    ReadRegStr $R0 HKCU "Software\gachamod" "quickstartShortcut"
    ${If} $R0 == "1"
      !insertmacro SetQuickstartScheme
      CreateShortCut "$DESKTOP\${PRODUCTNAME} quickstart.lnk" "$WINDIR\explorer.exe" "quickstart.gachamod://play" "$INSTDIR\quickstart.ico" 0 SW_SHOWNORMAL "" "Starts the game gachamod last had open, with mods"
    ${ElseIf} $R0 == "0"
      !insertmacro QuickstartOpensHere "$DESKTOP\${PRODUCTNAME} quickstart.lnk"
      Pop $R0
      ${If} $R0 = 1
        Delete "$DESKTOP\${PRODUCTNAME} quickstart.lnk"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  Pop $R0
!macroend

; The exe is gone, so its flag goes too (a reinstall puts it back from `admin`). The answer itself stays unless the
; player ticked "Delete the application data", which takes gachamod's data but never the mods in it. Otherwise a note in the
; data says that gachamod was uninstalled since (gacha-core paks.rs `library`; src-setup leave.rs leaves the same).
!macro NSIS_HOOK_POSTUNINSTALL
  Push $R0
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers" "$INSTDIR\${MAINBINARYNAME}.exe"
  ${If} $GachamodDeleteData = 1
    DeleteRegKey HKCU "Software\gachamod"
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"
    SetShellVarContext current
    RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    !insertmacro DeleteData "$APPDATA\${BUNDLEID}"
    Pop $R0
    ${If} $R0 != ""
      DetailPrint "Your mods stay in:$R0"
      ${If} $PassiveMode <> 1
        MessageBox MB_OK|MB_ICONINFORMATION "Your mods stay in:$R0" /SD IDOK
      ${EndIf}
    ${EndIf}
  ${ElseIf} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$APPDATA\${BUNDLEID}\*.*"
    FileOpen $R0 "$APPDATA\${BUNDLEID}\uninstalled" w
    FileClose $R0
  ${EndIf}
  ; The gachamod: link handler and .gmod files gachamod registers itself at start (platform.rs), while they still
  ; open this copy. Another copy's, or another program's, stay. An upgrade's next start registers them again.
  ${If} $UpdateMode <> 1
    ReadRegStr $R0 HKCU "Software\Classes\gachamod\shell\open\command" ""
    ${If} $R0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      DeleteRegKey HKCU "Software\Classes\gachamod"
    ${EndIf}
    ReadRegStr $R0 HKCU "Software\Classes\gachamod.pack\shell\open\command" ""
    ${If} $R0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      DeleteRegKey HKCU "Software\Classes\gachamod.pack"
      ReadRegStr $R0 HKCU "Software\Classes\.gmod" ""
      ${If} $R0 == "gachamod.pack"
        DeleteRegKey HKCU "Software\Classes\.gmod"
      ${EndIf}
      ; .gachamod, the name packs had before
      ReadRegStr $R0 HKCU "Software\Classes\.gachamod" ""
      ${If} $R0 == "gachamod.pack"
        DeleteRegKey HKCU "Software\Classes\.gachamod"
      ${EndIf}
    ${EndIf}
    ; SHCNE_ASSOCCHANGED: Explorer drops the old file icon
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
    ; the quickstart shortcut, when it opens this copy, and its icon
    !insertmacro QuickstartOpensHere "$DESKTOP\${PRODUCTNAME} quickstart.lnk"
    Pop $R0
    ${If} $R0 = 1
      Delete "$DESKTOP\${PRODUCTNAME} quickstart.lnk"
    ${EndIf}
    ; quickstarts for one game ("Zenless Zone Zero quickstart.lnk", gacha-core shortcuts.rs), when they open this copy
    Push $R1
    Push $R2
    FindFirst $R1 $R2 "$DESKTOP\* quickstart.lnk"
    ${DoWhile} $R2 != ""
      !insertmacro QuickstartOpensHere "$DESKTOP\$R2"
      Pop $R0
      ${If} $R0 = 1
        Delete "$DESKTOP\$R2"
      ${EndIf}
      FindNext $R1 $R2
    ${Loop}
    FindClose $R1
    Pop $R2
    Pop $R1
    ; the quickstarts' link scheme, once they're gone, when it opens this copy
    ReadRegStr $R0 HKCU "Software\Classes\quickstart.gachamod\shell\open\command" ""
    ${If} $R0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      DeleteRegKey HKCU "Software\Classes\quickstart.gachamod"
    ${EndIf}
    InitPluginsDir
    File "/oname=$PLUGINSDIR\quickstart.ico" "${GACHAMOD_QUICKSTART_ICO}"
    nsExec::Exec '"$SYSDIR\fc.exe" /b "$PLUGINSDIR\quickstart.ico" "$INSTDIR\quickstart.ico"'
    Pop $R0
    ${If} $R0 == "0"
      Delete "$INSTDIR\quickstart.ico"
    ${EndIf}
    ; gachamod setup, when this uninstaller ran on its own (setup runs from a copy in %TEMP%)
    !insertmacro IsOurs "$INSTDIR\setup.exe"
    Pop $R0
    ${If} $R0 = 1
      Delete "$INSTDIR\setup.exe"
    ${EndIf}
    RMDir "$INSTDIR"
  ${EndIf}
  Pop $R0
!macroend
