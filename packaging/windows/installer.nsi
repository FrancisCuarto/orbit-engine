; Orbit Engine installer for Windows: for the current user only, no administrator needed.
; makensis -DVERSION=x.y.z -DBIN=<dir with .exe> -DFILES=<staged files> -DOUT=<setup.exe> installer.nsi
Unicode true
!include MUI2.nsh
!include FileFunc.nsh

!define NAME "Orbit Engine"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\OrbitEngine"
!define PROGID "OrbitEngine.Scene"

Name "${NAME}"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Orbit Engine"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "${NAME}"
VIAddVersionKey /LANG=0 "CompanyName" "IV Orbit"
VIAddVersionKey /LANG=0 "FileDescription" "${NAME} Setup"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "IV Orbit"

!define MUI_ICON "..\assets\orbit-engine.ico"
!define MUI_UNICON "..\assets\orbit-engine.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "..\assets\windows-setup.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "..\assets\windows-setup.bmp"
!define MUI_FINISHPAGE_RUN "$INSTDIR\motor-studio.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(Open)"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English" ; the first one is used for any other language
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "SpanishInternational"
LangString Open ${LANG_ENGLISH} "Open Orbit Engine Studio"
LangString Open ${LANG_SPANISH} "Abrir Orbit Engine Studio"
LangString Open ${LANG_SPANISHINTERNATIONAL} "Abrir Orbit Engine Studio"
LangString Scene ${LANG_ENGLISH} "Orbit Engine scene"
LangString Scene ${LANG_SPANISH} "Escena de Orbit Engine"
LangString Scene ${LANG_SPANISHINTERNATIONAL} "Escena de Orbit Engine"

; Only what this installer creates: never the whole folder blindly, never the person's games.
!macro RemoveFiles
  Delete "$INSTDIR\motor-studio.exe"
  Delete "$INSTDIR\motor-cli.exe"
  Delete "$INSTDIR\Guia.md"
  Delete "$INSTDIR\Guide.md"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  RMDir /r "$INSTDIR\examples"
  RMDir /r "$INSTDIR\players"
!macroend

Section
  !insertmacro RemoveFiles ; files of an older version
  SetOutPath "$INSTDIR"
  File "${BIN}\motor-studio.exe"
  File "${BIN}\motor-cli.exe"
  File /r "${FILES}\*"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\Orbit Engine Studio.lnk" "$INSTDIR\motor-studio.exe"
  CreateShortcut "$DESKTOP\Orbit Engine Studio.lnk" "$INSTDIR\motor-studio.exe"

  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "$(Scene)"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" "$INSTDIR\motor-studio.exe,0"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\motor-studio.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.dsl\OpenWithProgids" "${PROGID}" ""

  WriteRegStr HKCU "${UNINST}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "IV Orbit"
  WriteRegStr HKCU "${UNINST}" "URLInfoAbout" "https://ivorbitgames.online/herramientas/orbit-engine"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\motor-studio.exe"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" $0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  !insertmacro RemoveFiles
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Orbit Engine Studio.lnk"
  Delete "$DESKTOP\Orbit Engine Studio.lnk"
  DeleteRegValue HKCU "Software\Classes\.dsl\OpenWithProgids" "${PROGID}"
  DeleteRegKey HKCU "Software\Classes\${PROGID}"
  DeleteRegKey HKCU "${UNINST}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
