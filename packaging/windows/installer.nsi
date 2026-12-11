; Instalador de Hive Agents (Rune) para Windows. Se compila con: makensis /DVERSION=x.y.z /DSTAGE=<carpeta> /DOUT=<archivo.exe> installer.nsi
; Instala por usuario (sin administrador) en %LOCALAPPDATA%\Programs\Hive Agents.
!include "MUI2.nsh"
Name "Hive Agents"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Hive Agents"
RequestExecutionLevel user
!define MUI_ICON "${STAGE}\hive-agents.ico"
; Pregunta el idioma al empezar (español o inglés) y deja el mismo idioma elegido para la app.
!define MUI_LANGDLL_ALLLANGUAGES
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HiveAgentsRune"
!define MUI_LANGDLL_REGISTRY_VALUENAME "InstallerLanguage"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "English"

LangString SecInstall ${LANG_SPANISH} "Instalar"
LangString SecInstall ${LANG_ENGLISH} "Install"

Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd

Section "$(SecInstall)"
  SetOutPath "$INSTDIR"
  File "${STAGE}\hive-desktop-rune.exe"
  File "${STAGE}\hive-gateway-rust.exe"
  File "${STAGE}\hive-agents.ico"
  ; La app arranca en el idioma del instalador, salvo que la persona ya haya elegido uno en Ajustes.
  IfFileExists "$APPDATA\hive-desktop-rune\language" lang_done
  CreateDirectory "$APPDATA\hive-desktop-rune"
  FileOpen $0 "$APPDATA\hive-desktop-rune\language" w
  StrCmp $LANGUAGE ${LANG_ENGLISH} lang_en lang_es
lang_en:
  FileWrite $0 "en"
  Goto lang_close
lang_es:
  FileWrite $0 "es"
lang_close:
  FileClose $0
lang_done:
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Hive Agents.lnk" "$INSTDIR\hive-desktop-rune.exe" "" "$INSTDIR\hive-agents.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HiveAgentsRune" "DisplayName" "Hive Agents"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HiveAgentsRune" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HiveAgentsRune" "UninstallString" "$INSTDIR\desinstalar.exe"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Hive Agents.lnk"
  Delete "$INSTDIR\hive-desktop-rune.exe"
  Delete "$INSTDIR\hive-gateway-rust.exe"
  Delete "$INSTDIR\hive-agents.ico"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\HiveAgentsRune"
  ; No se toca %USERPROFILE%\.hiverust: ahí están los datos del usuario.
SectionEnd
