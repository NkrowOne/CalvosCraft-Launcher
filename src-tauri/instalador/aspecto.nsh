; Aspecto del instalador de Windows. Se incluye antes de crear las páginas.

; El editor, en Propiedades > Detalles. El aviso de Windows al abrirlo solo lee la firma digital.
VIAddVersionKey "CompanyName" "Calvos Inc."

; El azul de las imágenes, para que la cabecera y el lateral no tengan corte
!define MUI_BGCOLOR "0D1628"
!define MUI_TEXTCOLOR "F1F5FD"
!define MUI_INSTFILESPAGE_COLORS "F1F5FD 0D1628"

!define MUI_FINISHPAGE_LINK "Entra en nuestro Discord"
!define MUI_FINISHPAGE_LINK_LOCATION "https://calvos.gg/invite/p2eg-x"
!define MUI_FINISHPAGE_LINK_COLOR "FFC933"

; Windows pinta siempre en negro el texto de las casillas y sobre el azul no se lee. Por eso, en la
; última página, la casilla queda solo con el recuadro (9u) y su texto va al lado, en una etiqueta
; clara que también la marca. Todas las casillas de esa página están en 120u.
Var Casilla
Var TextoCasilla

!macro CasillaLegible X Y ANCHO ALTO TEXTO
  nsDialogs::CreateControl ${__NSD_CheckBox_CLASS} ${__NSD_CheckBox_STYLE} ${__NSD_CheckBox_EXSTYLE} ${X} ${Y} 9u ${ALTO} "${TEXTO}"
  Pop $Casilla
  nsDialogs::CreateControl ${__NSD_Label_CLASS} ${__NSD_Label_STYLE}|${SS_CENTERIMAGE} ${__NSD_Label_EXSTYLE} 132u ${Y} 183u ${ALTO} "${TEXTO}"
  Pop $TextoCasilla
  SetCtlColors $TextoCasilla "${MUI_TEXTCOLOR}" "${MUI_BGCOLOR}"
  nsDialogs::SetUserData $TextoCasilla $Casilla
  ${NSD_OnClick} $TextoCasilla MarcarCasilla
  Push $Casilla
!macroend
!undef NSD_CreateCheckbox
!define NSD_CreateCheckbox `!insertmacro CasillaLegible `

Function MarcarCasilla
  Pop $TextoCasilla
  nsDialogs::GetUserData $TextoCasilla
  Pop $Casilla
  SendMessage $Casilla ${BM_CLICK} 0 0
FunctionEnd

; Cabecera: el subtítulo empieza donde el título (de serie va unos píxeles más a la derecha) y la línea
; dorada del logotipo sigue hasta el borde de la ventana. Todo se mide al abrir, así que vale para
; cualquier escala de pantalla. La línea son las 2 últimas filas de las 57 de la imagen, cada una de un tono.
!define MUI_CUSTOMFUNCTION_GUIINIT AjustarCabecera
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.AjustarCabecera

; Deja en cuatro registros los bordes de un control: izquierdo, superior, derecho e inferior
!macro Medir ID IZQ ARR DER ABA
  GetDlgItem $0 $HWNDPARENT ${ID}
  System::Call '*(i, i, i, i) p .r9'
  System::Call 'user32::GetWindowRect(p r0, p r9)'
  System::Call 'user32::MapWindowPoints(p 0, p $HWNDPARENT, p r9, i 2)'
  System::Call '*$9(i .${IZQ}, i .${ARR}, i .${DER}, i .${ABA})'
  System::Free $9
!macroend

; Un tramo desde la imagen ($3) hasta el borde ($7), justo detrás del fondo de la cabecera ($0) para
; que las páginas a ventana completa lo tapen igual que a él
!macro TramoDorado ARRIBA ABAJO COLOR
  IntOp $8 ${ABAJO} - ${ARRIBA}
  System::Call 'user32::CreateWindowEx(i 0, t "STATIC", t "", i ${WS_CHILD}|${WS_VISIBLE}, i r3, i ${ARRIBA}, i r5, i r8, p $HWNDPARENT, p 0, p 0, p 0) p .r9'
  SetCtlColors $9 "" "${COLOR}"
  System::Call 'user32::SetWindowPos(p r9, p r0, i 0, i 0, i 0, i 0, i 0x13)'
!macroend

!macro AjustarCabecera UN
  Function ${UN}AjustarCabecera
    !insertmacro Medir 1037 r1 r2 r3 r4
    !insertmacro Medir 1038 r5 r6 r7 r8
    IntOp $7 $7 - $1
    IntOp $8 $8 - $6
    System::Call 'user32::MoveWindow(p r0, i r1, i r6, i r7, i r8, i 1)'

    !insertmacro Medir 1046 r1 r2 r3 r4
    !insertmacro Medir 1034 r5 r6 r7 r8
    IntOp $1 $4 - $2 ; alto de la imagen
    IntOp $R1 $1 * 55
    IntOp $R1 $R1 / 57
    IntOp $R1 $R1 + $2 ; donde empieza la línea
    IntOp $R2 $1 * 56
    IntOp $R2 $R2 / 57
    IntOp $R2 $R2 + $2 ; donde cambia de tono
    ; El fondo azul termina donde empieza la línea, para que no se pisen
    IntOp $8 $R1 - $6
    IntOp $9 $7 - $5
    System::Call 'user32::MoveWindow(p r0, i r5, i r6, i r9, i r8, i 1)'
    IntOp $5 $7 - $3
    !insertmacro TramoDorado $R1 $R2 "E8BB41"
    !insertmacro TramoDorado $R2 $4 "F9C842"
  FunctionEnd
!macroend
!insertmacro AjustarCabecera ""
!insertmacro AjustarCabecera "un."
