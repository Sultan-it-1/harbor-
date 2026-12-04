!include LogicLib.nsh

; The installer's file details (Properties, Details tab). Tauri fills in the product name, version
; and copyright from tauri.conf.json but leaves the company out.
VIAddVersionKey "CompanyName" "Harbor"

; Stops Harbor's own helper programs that are still running from the install folder, so their
; files can be replaced (update) or removed (uninstall). The app is closed first (the same check
; the installer runs right after this hook, so it then finds nothing to close): closed that way,
; on Windows its children live on — the mpv.exe that makes the seek-bar thumbnails, a
; recording's mpv.exe, a download's ffmpeg or yt-dlp — and a running one locks its .exe
; ("Error opening file for writing: ...\mpv.exe"). Stopping them while the app still ran would
; let it start a new one (a trailer's yt-dlp) before it is closed.
; Only copies inside this install folder are stopped: an mpv or ffmpeg the user has elsewhere
; is left alone. This is done with Windows' own process list from inside the installer
; (Toolhelp snapshot, then each match's full path), not by starting PowerShell or another
; command line: an installer that runs PowerShell with its script policy switched off is what
; antivirus heuristics look for. QueryFullProcessImageNameW reads a 64-bit process's path from
; this 32-bit installer too.
!macro HARBOR_STOP_HELPERS
  System::Store "s"
  StrCpy $R9 "$INSTDIR\"
  StrLen $R8 $R9
  ; TH32CS_SNAPPROCESS
  System::Call 'kernel32::CreateToolhelp32Snapshot(i 2, i 0) p .r0'
  ${If} $0 <> -1
  ${AndIf} $0 <> 0
    ; PROCESSENTRY32W, its size filled in by &l4
    System::Call '*(&l4, i, i, p, i, i, i, i, i, &w260) p .r1'
    System::Call 'kernel32::Process32FirstW(p r0, p r1) i .r2'
    ${While} $2 <> 0
      System::Call '*$1(i, i, i .r3, p, i, i, i, i, i, &w260 .r4)'
      ${If} $4 == "mpv.exe"
      ${OrIf} $4 == "ffmpeg.exe"
      ${OrIf} $4 == "ffprobe.exe"
      ${OrIf} $4 == "yt-dlp.exe"
        ; SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE
        System::Call 'kernel32::OpenProcess(i 0x00101001, i 0, i r3) p .r5'
        ${If} $5 <> 0
          System::Call 'kernel32::QueryFullProcessImageNameW(p r5, i 0, w .r6, *i ${NSIS_MAX_STRLEN}) i .r7'
          StrCpy $8 $6 $R8
          ${If} $7 <> 0
          ${AndIf} $8 == $R9
            System::Call 'kernel32::TerminateProcess(p r5, i 1)'
            ; Until it has exited and its .exe is free (at most 5 s).
            System::Call 'kernel32::WaitForSingleObject(p r5, i 5000)'
          ${EndIf}
          System::Call 'kernel32::CloseHandle(p r5)'
        ${EndIf}
      ${EndIf}
      System::Call 'kernel32::Process32NextW(p r0, p r1) i .r2'
    ${EndWhile}
    System::Free $1
    System::Call 'kernel32::CloseHandle(p r0)'
  ${EndIf}
  System::Store "l"
!macroend

!macro HARBOR_CLOSE_APP_THEN_HELPERS
  !ifmacrodef CheckIfAppIsRunning
    !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !endif
  !insertmacro HARBOR_STOP_HELPERS
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro HARBOR_CLOSE_APP_THEN_HELPERS
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro HARBOR_CLOSE_APP_THEN_HELPERS
!macroend
