; MinImage v2.0.0 — Aero Prism Native DX12 Installer (Zero WebView2 / Zero Node.js)
; Installs pure Rust + Iced 0.14 + wgpu DX12 binary with full Windows 11 42-format / 21-RAW Capabilities.

Unicode True
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APP_NAME "MinImage"
!ifndef APP_VERSION
  !define APP_VERSION "2.1.0"
!endif
!define APP_PUBLISHER "MinImage Studio"
!define APP_DESC "Aero Prism Native DX12 Image Viewer (RAW, HEIC, AVIF, WebP, PSD), Batch Compressor & Offline AI Studio"
!define APP_EXE "minimage.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\MinImage"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\dist-installer\MinImage_${APP_VERSION}_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\MinImage"
InstallDirRegKey HKCU "Software\MinImage" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_ICON "..\assets\icons\icon.ico"
!define MUI_UNICON "..\assets\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch MinImage now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"

; ── File Association Macros (All 42 Formats / 21 Camera RAWs) ───────────────

!macro REG_MINIMAGE_EXT EXT PROGID
  WriteRegStr HKCU "Software\MinImage\Capabilities\FileAssociations" "${EXT}" "${PROGID}"
  WriteRegStr HKCU "Software\Classes\${EXT}" "PerceivedType" "image"
  WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithProgids" "${PROGID}" ""
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\SupportedTypes" "${EXT}" ""
!macroend

!macro UNREG_MINIMAGE_EXT EXT PROGID
  DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "${PROGID}"
  ReadRegStr $0 HKCU "Software\Classes\${EXT}" ""
  StrCmp $0 "${PROGID}" 0 +2
    DeleteRegValue HKCU "Software\Classes\${EXT}" ""
!macroend

!macro GRACEFUL_CLOSE_APP
  ; Request graceful shutdown via single-instance named pipe (--quit flushes SQLite & tray cleanly)
  IfFileExists "$INSTDIR\${APP_EXE}" 0 +4
    nsExec::ExecToStack '"$INSTDIR\${APP_EXE}" --quit'
    Pop $0
    Pop $1
    Sleep 900
  ; Fallback only if an older/frozen instance is still alive
  nsExec::ExecToStack 'taskkill /IM "${APP_EXE}"'
  Pop $0
  Pop $1
  Sleep 400
  nsExec::ExecToStack 'taskkill /F /IM "${APP_EXE}"'
  Pop $0
  Pop $1
!macroend

!macro REG_MINIMAGE_PROGID PROGID DESC
  WriteRegStr HKCU "Software\Classes\${PROGID}" "" "${DESC}"
  WriteRegStr HKCU "Software\Classes\${PROGID}" "FriendlyTypeName" "${DESC}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\DefaultIcon" "" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\${PROGID}\Application" "ApplicationName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\Application" "ApplicationCompany" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\Application" "ApplicationDescription" "${APP_DESC}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\Application" "ApplicationIcon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell" "" "open"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open" "" "Open with MinImage"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open" "FriendlyAppName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open" "Icon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\${PROGID}\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'
!macroend

Section "MinImage Native DX12" SecMain
  SetOutPath "$INSTDIR"

  ; Close any running instance gracefully (--quit) before replacing binary
  !insertmacro GRACEFUL_CLOSE_APP

  ; Pure native executable (+ any sibling ONNX/DirectML runtime DLLs if built dynamically)
  File "..\target\release\${APP_EXE}"
  File /nonfatal "..\target\release\*.dll"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Shortcuts (during silent auto-update, preserve user's Desktop choice if they removed the shortcut)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  IfSilent check_desktop_silent create_desktop_lnk
  check_desktop_silent:
    IfFileExists "$DESKTOP\${APP_NAME}.lnk" create_desktop_lnk skip_desktop_lnk
  create_desktop_lnk:
    CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  skip_desktop_lnk:

  ; Add/Remove Programs Metadata
  WriteRegStr HKCU "Software\MinImage" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"

  ; 1. Canonical ProgIDs
  !insertmacro REG_MINIMAGE_PROGID "MinImage.Image" "MinImage Image"
  !insertmacro REG_MINIMAGE_PROGID "MinImage.PSD" "MinImage Photoshop Document"
  !insertmacro REG_MINIMAGE_PROGID "MinImage.RAW" "MinImage Camera RAW"

  ; 2. Applications\minimage.exe registration
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}" "FriendlyAppName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\DefaultIcon" "" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\shell\open" "" "Open with MinImage"
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\shell\open" "FriendlyAppName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\shell\open" "Icon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\Applications\${APP_EXE}\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; 3. Official Windows 11 Default Programs Capabilities
  WriteRegStr HKCU "Software\MinImage\Capabilities" "ApplicationName" "${APP_NAME}"
  WriteRegStr HKCU "Software\MinImage\Capabilities" "ApplicationDescription" "${APP_DESC}"
  WriteRegStr HKCU "Software\MinImage\Capabilities" "ApplicationIcon" '"$INSTDIR\${APP_EXE}",0'

  ; Standard & Next-Gen Images (19 formats)
  !insertmacro REG_MINIMAGE_EXT ".jpg" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".jpeg" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".jpe" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".jfif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".png" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".webp" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".avif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".heic" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".heif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".hif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".jxl" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".tif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".tiff" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".bmp" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".gif" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".svg" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".ico" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".tga" "MinImage.Image"
  !insertmacro REG_MINIMAGE_EXT ".qoi" "MinImage.Image"

  ; Photoshop Documents (2 formats)
  !insertmacro REG_MINIMAGE_EXT ".psd" "MinImage.PSD"
  !insertmacro REG_MINIMAGE_EXT ".psb" "MinImage.PSD"

  ; All 21 Camera RAW Formats
  !insertmacro REG_MINIMAGE_EXT ".arw" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".cr2" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".cr3" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".nef" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".nrw" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".dng" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".raf" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".orf" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".rw2" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".pef" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".srw" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".srf" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".sr2" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".erf" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".kdc" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".dcr" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".mrw" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".mos" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".3fr" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".iiq" "MinImage.RAW"
  !insertmacro REG_MINIMAGE_EXT ".x3f" "MinImage.RAW"

  WriteRegStr HKCU "Software\RegisteredApplications" "${APP_NAME}" "Software\MinImage\Capabilities"

  ; 4. Windows Explorer Context Menu
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\image\shell\MinImageOpen" "" "Open with MinImage"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\image\shell\MinImageOpen" "Icon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\image\shell\MinImageOpen\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  WriteRegStr HKCU "Software\Classes\Directory\shell\MinImageBrowse" "" "Browse Folder in MinImage"
  WriteRegStr HKCU "Software\Classes\Directory\shell\MinImageBrowse" "Icon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "Software\Classes\Directory\shell\MinImageBrowse\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; Notify Windows Shell immediately (SHCNE_ASSOCCHANGED)
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; Seamless relaunch after silent auto-update (`/S /RELAUNCH /D=<dir>`)
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/RELAUNCH" $R1
  IfErrors skip_relaunch
    Exec '"$INSTDIR\${APP_EXE}" --post-update'
  skip_relaunch:
SectionEnd

Section "Uninstall"
  !insertmacro GRACEFUL_CLOSE_APP

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegValue HKCU "Software\RegisteredApplications" "${APP_NAME}"
  DeleteRegKey HKCU "Software\MinImage"
  DeleteRegKey HKCU "Software\Classes\MinImage.Image"
  DeleteRegKey HKCU "Software\Classes\MinImage.PSD"
  DeleteRegKey HKCU "Software\Classes\MinImage.RAW"
  DeleteRegKey HKCU "Software\Classes\Applications\${APP_EXE}"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\image\shell\MinImageOpen"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\MinImageBrowse"

  ; Standard & Next-Gen Images (all 19 formats)
  !insertmacro UNREG_MINIMAGE_EXT ".jpg" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".jpeg" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".jpe" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".jfif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".png" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".webp" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".avif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".heic" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".heif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".hif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".jxl" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".tif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".tiff" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".bmp" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".gif" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".svg" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".ico" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".tga" "MinImage.Image"
  !insertmacro UNREG_MINIMAGE_EXT ".qoi" "MinImage.Image"

  ; Photoshop Documents (2 formats)
  !insertmacro UNREG_MINIMAGE_EXT ".psd" "MinImage.PSD"
  !insertmacro UNREG_MINIMAGE_EXT ".psb" "MinImage.PSD"

  ; All 21 Camera RAW Formats
  !insertmacro UNREG_MINIMAGE_EXT ".arw" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".cr2" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".cr3" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".nef" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".nrw" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".dng" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".raf" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".orf" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".rw2" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".pef" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".srw" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".srf" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".sr2" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".erf" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".kdc" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".dcr" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".mrw" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".mos" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".3fr" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".iiq" "MinImage.RAW"
  !insertmacro UNREG_MINIMAGE_EXT ".x3f" "MinImage.RAW"

  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
