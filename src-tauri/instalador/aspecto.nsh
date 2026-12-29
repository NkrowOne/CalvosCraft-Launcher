; Aspecto del instalador de Windows. Se incluye antes de crear las páginas.

; El editor, en Propiedades > Detalles. El aviso de Windows al abrirlo solo lee la firma digital.
VIAddVersionKey "CompanyName" "Calvos Inc."

; El azul de las imágenes, para que la cabecera y el lateral no tengan corte
!define MUI_BGCOLOR "0D1628"
!define MUI_TEXTCOLOR "F1F5FD"
!define MUI_INSTFILESPAGE_COLORS "F1F5FD 0D1628"

!define MUI_FINISHPAGE_LINK "discord.gg/calvos"
!define MUI_FINISHPAGE_LINK_LOCATION "https://discord.gg/calvos"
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
