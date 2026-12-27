; What gachamod's installer may write over and its uninstaller may delete. hooks.nsh uses it, and src-setup's test runs it on
; folders of its own (jobs/tests.rs `the_installers_own_rules`), so nothing in here touches the registry or $APPDATA.
; The same rules for setup's own window: src-setup files.rs and leave.rs.

; Leaves only what lies on top of the stack there, and puts $4 to $0 back.
!macro _PushAndRestore result
  StrCpy $4 ${result}
  Exch $4
  Exch
  Pop $3
  Exch
  Pop $2
  Exch
  Pop $1
  Exch
  Pop $0
!macroend
!macro _Save
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
!macroend

; Pushes 1 when `file` is one of gachamod's programs: its version info (Properties, Details) names gachamod as the product.
!macro IsOurs file
  !insertmacro _Save
  StrCpy $3 "${file}"
  StrCpy $4 0
  System::Call 'version::GetFileVersionInfoSizeW(w r3, p 0) i .r0'
  ${If} $0 <> 0
    System::Alloc $0
    Pop $1
    System::Call 'version::GetFileVersionInfoW(w r3, i 0, i r0, p r1) i .r2'
    ${If} $2 <> 0
      System::Call 'version::VerQueryValueW(p r1, w "\VarFileInfo\Translation", *p .r2, *i) i .r3'
      ${If} $3 <> 0
        System::Call '*$2(&i2 .r2, &i2 .r3)'
        IntFmt $2 "%04X" $2
        IntFmt $3 "%04X" $3
        System::Call 'version::VerQueryValueW(p r1, w "\StringFileInfo\$2$3\ProductName", *p .r2, *i) i .r3'
        ${If} $3 <> 0
          ; the first 8 letters: setup.exe is "gachamod setup"
          System::Call 'kernel32::lstrcpynW(w .r3, p r2, i 9)'
          ${If} $3 == "gachamod"
            StrCpy $4 1
          ${EndIf}
        ${EndIf}
      ${EndIf}
    ${EndIf}
    System::Free $1
  ${EndIf}
  !insertmacro _PushAndRestore $4
!macroend

; Pushes 1 when `dir` has something in it, or when nobody can say.
!macro HoldsSomething dir
  !insertmacro _Save
  StrCpy $3 "${dir}"
  StrCpy $4 0
  FindFirst $0 $1 "$3\*"
  ${If} $0 == ""
    ${If} ${FileExists} "$3"
      StrCpy $4 1
    ${EndIf}
  ${Else}
    ${DoWhile} $1 != ""
      ${If} $1 != "."
      ${AndIf} $1 != ".."
        StrCpy $4 1
        ${ExitDo}
      ${EndIf}
      FindNext $0 $1
    ${Loop}
    FindClose $0
  ${EndIf}
  !insertmacro _PushAndRestore $4
!macroend

; Makes $INSTDIR a folder of gachamod's own, so that nothing of the player's is in its way: gachamod inside the picked one, unless
; that is empty, is called gachamod, or has a gachamod.exe. A drive itself never counts, nor does a folder with another program's
; uninstall.exe or setup.exe.
!macro OwnFolder
  !insertmacro _Save
  ${Do}
    StrLen $0 $INSTDIR
    ${If} $0 > 3
      !insertmacro HoldsSomething "$INSTDIR"
      Pop $0
      ${If} $0 = 0
        ${ExitDo}
      ${EndIf}
      StrCpy $1 1
      ${If} ${FileExists} "$INSTDIR\uninstall.exe"
        !insertmacro IsOurs "$INSTDIR\uninstall.exe"
        Pop $1
      ${EndIf}
      ${If} $1 = 1
      ${AndIf} ${FileExists} "$INSTDIR\setup.exe"
        !insertmacro IsOurs "$INSTDIR\setup.exe"
        Pop $1
      ${EndIf}
      StrCpy $2 $INSTDIR "" -9
      ${If} $1 = 1
        ${If} $2 == "\gachamod"
        ${OrIf} ${FileExists} "$INSTDIR\gachamod.exe"
          ${ExitDo}
        ${EndIf}
      ${EndIf}
    ${EndIf}
    StrCpy $2 $INSTDIR "" -1
    ${If} $2 == "\"
      StrCpy $2 "gachamod"
      StrCpy $INSTDIR "$INSTDIR$2"
    ${Else}
      StrCpy $INSTDIR "$INSTDIR\gachamod"
    ${EndIf}
  ${Loop}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

; Deletes gachamod's data folder `dir`, all but the mods in it: Silver Palace's and Neverness to Everness' lie in
; <dir>\<game>\Mods, and a folder with something in there stays. Pushes the ones that stay, each on a new line, or "".
; ReShade stays as well when it was made for XXMI, which starts no game while a file on its list is missing (src-setup
; leave.rs asks XXMI's settings first).
!macro DeleteData dir
  !insertmacro _Save
  StrCpy $3 "${dir}"
  StrCpy $4 ""
  FindFirst $0 $1 "$3\*"
  ${If} $0 != ""
    ${DoWhile} $1 != ""
      ${If} $1 != "."
      ${AndIf} $1 != ".."
        !insertmacro HoldsSomething "$3\$1\Mods"
        Pop $2
        ${If} $2 = 1
          StrCpy $4 "$4$\r$\n$3\$1\Mods"
        ${ElseIf} ${FileExists} "$3\$1\gi\d3d11_reshade.dll"
        ${OrIf} ${FileExists} "$3\$1\hsr\d3d11_reshade.dll"
        ${OrIf} ${FileExists} "$3\$1\zzz\d3d11_reshade.dll"
        ${OrIf} ${FileExists} "$3\$1\ww\d3d11_reshade.dll"
        ${OrIf} ${FileExists} "$3\$1\hi3\d3d11_reshade.dll"
        ${OrIf} ${FileExists} "$3\$1\ef\d3d11_reshade.dll"
          DetailPrint "ReShade stays in $3\$1, because XXMI loads it from there"
        ${ElseIf} ${FileExists} "$3\$1\*.*"
          RMDir /r "$3\$1"
        ${Else}
          Delete "$3\$1"
        ${EndIf}
      ${EndIf}
      FindNext $0 $1
    ${Loop}
    FindClose $0
  ${EndIf}
  RMDir "$3"
  !insertmacro _PushAndRestore $4
!macroend
