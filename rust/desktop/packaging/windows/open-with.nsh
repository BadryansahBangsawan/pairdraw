; Puts the app under "Open with" of draw.io diagrams, which it reads and never writes. Only
; `OpenWithProgids`: the default app of the two endings stays what it was. A hook of the NSIS
; installer (`tools/release/release-packages/src/native/bundle.ts`, which does the same for the MSI).

!macro PAIRDRAW_OFFER EXT
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${PRODUCTNAME}.drawio" ""
!macroend

!macro PAIRDRAW_WITHDRAW EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${PRODUCTNAME}.drawio"
  DeleteRegKey /ifempty SHCTX "Software\Classes\.${EXT}\OpenWithProgids"
  DeleteRegKey /ifempty SHCTX "Software\Classes\.${EXT}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.drawio" "" "draw.io diagram"
  WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.drawio\DefaultIcon" "" "$INSTDIR\${MAINBINARYNAME}.exe,0"
  WriteRegStr SHCTX "Software\Classes\${PRODUCTNAME}.drawio\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  !insertmacro PAIRDRAW_OFFER drawio
  !insertmacro PAIRDRAW_OFFER dio
  ; SHCNE_ASSOCCHANGED: Explorer reads the entries again.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro PAIRDRAW_WITHDRAW drawio
  !insertmacro PAIRDRAW_WITHDRAW dio
  DeleteRegKey SHCTX "Software\Classes\${PRODUCTNAME}.drawio"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
