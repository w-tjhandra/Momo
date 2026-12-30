Unicode true
Icon "momo.ico"
UninstallIcon "momo.ico"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "x64.nsh"
!include "LogicLib.nsh"
!define UninstallKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\MomoLivingNotch"
Name "Momo Living Notch ${VERSION}"
OutFile "momo-setup-x86_64.exe"
InstallDir "$LOCALAPPDATA\Programs\Momo"
VIProductVersion "${NUMERIC_VERSION}"
VIAddVersionKey "CompanyName" "daemonode"
VIAddVersionKey "ProductName" "Momo Living Notch"
VIAddVersionKey "FileDescription" "Momo per-user installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Momo contributors (GPL-3.0-or-later)"
Page license
LicenseData "LICENSE"
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_ICONSTOP "Momo requires 64-bit Windows." /SD IDOK
        Abort
    ${EndIf}
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Momo"
    SetShellVarContext current
    SetRegView 64
    IfFileExists "$INSTDIR\*.*" +2
    IfFileExists "$INSTDIR" conflict
    IfFileExists "$INSTDIR\licenses\*.*" +2
    IfFileExists "$INSTDIR\licenses" conflict
    ; Existing releases register the quoted, per-user uninstaller path.
    ReadRegStr $0 HKCU "${UninstallKey}" "UninstallString"
    ${If} $0 == '"$INSTDIR\Uninstall.exe"'
        IfFileExists "$INSTDIR\Uninstall.exe" done
    ${EndIf}
    IfFileExists "$INSTDIR\momo.exe" conflict
    IfFileExists "$INSTDIR\momo-app.exe" conflict
    IfFileExists "$INSTDIR\momo.ico" conflict
    IfFileExists "$INSTDIR\Uninstall.exe" conflict
    IfFileExists "$INSTDIR\LICENSE" conflict
    IfFileExists "$INSTDIR\licenses\Manrope-OFL.txt" conflict
    IfFileExists "$INSTDIR\licenses\Nunito-OFL.txt" conflict
    IfFileExists "$SMPROGRAMS\Momo System Monitor.lnk" conflict done
    conflict:
    MessageBox MB_ICONSTOP "Move existing unmanaged Momo files or shortcuts before installing." /SD IDOK
    Abort
    done:
FunctionEnd

Section "Momo"
    SetShellVarContext current
    SetRegView 64
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File "momo-app.exe"
    File "momo.ico"
    File "momo.exe"
    File "LICENSE"
    SetOutPath "$INSTDIR\licenses"
    File "licenses\Manrope-OFL.txt"
    File "licenses\Nunito-OFL.txt"
    SetOutPath "$INSTDIR"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\Momo System Monitor.lnk" "$INSTDIR\momo-app.exe" "" "$INSTDIR\momo.ico"
    WriteRegStr HKCU "${UninstallKey}" "DisplayName" "Momo Living Notch"
    WriteRegStr HKCU "${UninstallKey}" "Publisher" "daemonode"
    WriteRegStr HKCU "${UninstallKey}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UninstallKey}" "DisplayIcon" "$INSTDIR\momo.ico"
    WriteRegStr HKCU "${UninstallKey}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UninstallKey}" "NoModify" 1
    WriteRegDWORD HKCU "${UninstallKey}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    ClearErrors
    Delete "$INSTDIR\momo-app.exe"
    Delete "$INSTDIR\momo.ico"
    Delete "$INSTDIR\momo.exe"
    ${If} ${Errors}
        MessageBox MB_ICONSTOP "Quit Momo and the CLI before uninstalling." /SD IDOK
        Abort
    ${EndIf}
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Momo Living Notch"
    ${If} $0 == '"$INSTDIR\momo-app.exe"'
        DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Momo Living Notch"
    ${EndIf}
    Delete "$SMPROGRAMS\Momo System Monitor.lnk"
    Delete "$INSTDIR\licenses\Nunito-OFL.txt"
    Delete "$INSTDIR\licenses\Manrope-OFL.txt"
    RMDir "$INSTDIR\licenses"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "${UninstallKey}"
SectionEnd
