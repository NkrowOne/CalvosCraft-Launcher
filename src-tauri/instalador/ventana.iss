{ La ventana propia del instalador. Tapa la de Inno Setup, que sigue haciendo el trabajo por debajo.
  La ciudad son piezas sueltas con transparencia que se mueven sobre un fondo fijo: se dibuja una imagen por cada
  refresco de la pantalla, y lo que ya ha caído se queda pintado en el fondo.
  Hay un juego de dibujos para cada tamaño de ventana (100, 125 y 150 %). Las medidas de ventana-*.txt están en
  puntos de una ventana de 960 × 600; las de *-medidas.txt, en los de su tamaño. }

type
  TPunto = record X, Y: Integer; end;
  TMedida = record X, Y, Ancho, Alto, DeX, DeY: Integer; end;
  TArranque = record Version, Aviso: LongWord; SinHilo, SinCodecs: Integer; end;

const
  Inicio = 0;
  Obra = 1;
  Final = 2;
  Piezas = 32;          { Las de la ciudad, contando la noria }
  Tapas = 4;            { Lo que hay desde el principio y pasa por delante de alguna pieza }
  Vuelo = 54;           { Imágenes de la corona camino de la torre }
  Duracion = 4600;      { Lo mínimo que tarda la construcción, en milisegundos }
  Caida = 540;          { Lo que tarda en caer cada pieza }
  DuraVuelo = 900;
  VueltaCorona = 3400;  { Un cuarto de vuelta }
  VueltaNoria = 3400;   { Una décima de vuelta }
  Encendibles = 9;

function SetTimer(H: HWND; Id, Cada: UINT; Proc: LongWord): UINT; external 'SetTimer@user32.dll stdcall';
function KillTimer(H: HWND; Id: UINT): BOOL; external 'KillTimer@user32.dll stdcall';
function Milisegundos: DWORD; external 'timeGetTime@winmm.dll stdcall';
function AfinaReloj(Cada: UINT): UINT; external 'timeBeginPeriod@winmm.dll stdcall';
function SueltaReloj(Cada: UINT): UINT; external 'timeEndPeriod@winmm.dll stdcall';
function EsperaPantalla: Integer; external 'DwmFlush@dwmapi.dll stdcall delayload';
function GetCursorPos(var P: TPunto): BOOL; external 'GetCursorPos@user32.dll stdcall';
function ScreenToClient(H: HWND; var P: TPunto): BOOL; external 'ScreenToClient@user32.dll stdcall';
function GetKeyState(Tecla: Integer): SmallInt; external 'GetKeyState@user32.dll stdcall';
function GetForegroundWindow: HWND; external 'GetForegroundWindow@user32.dll stdcall';
function ReleaseCapture: BOOL; external 'ReleaseCapture@user32.dll stdcall';
function GetQueueStatus(Cuales: UINT): DWORD; external 'GetQueueStatus@user32.dll stdcall';
function IsIconic(H: HWND): Integer; external 'IsIconic@user32.dll stdcall';
function ShowWindow(H: HWND; Modo: Integer): BOOL; external 'ShowWindow@user32.dll stdcall';
function GetSystemMetrics(Cual: Integer): Integer; external 'GetSystemMetrics@user32.dll stdcall';
function GetDC(H: HWND): LongWord; external 'GetDC@user32.dll stdcall';
function ReleaseDC(H: HWND; DC: LongWord): Integer; external 'ReleaseDC@user32.dll stdcall';
function GetDeviceCaps(DC: LongWord; Cual: Integer): Integer; external 'GetDeviceCaps@gdi32.dll stdcall';
function GetWindowLong(H: HWND; Cual: Integer): Integer; external 'GetWindowLongW@user32.dll stdcall';
function SetWindowLong(H: HWND; Cual, Valor: Integer): Integer; external 'SetWindowLongW@user32.dll stdcall';
function DwmSetWindowAttribute(H: HWND; Cual: DWORD; var Valor: Integer; Largo: DWORD): Integer; external 'DwmSetWindowAttribute@dwmapi.dll stdcall delayload';
function CreateCompatibleDC(DC: LongWord): LongWord; external 'CreateCompatibleDC@gdi32.dll stdcall';
function CreateCompatibleBitmap(DC: LongWord; Ancho, Alto: Integer): LongWord; external 'CreateCompatibleBitmap@gdi32.dll stdcall';
function SelectObject(DC, Cosa: LongWord): LongWord; external 'SelectObject@gdi32.dll stdcall';
function BitBlt(A: LongWord; X, Y, Ancho, Alto: Integer; De: LongWord; X2, Y2: Integer; Modo: DWORD): BOOL; external 'BitBlt@gdi32.dll stdcall';
function AlphaBlend(A: LongWord; X, Y, Ancho, Alto: Integer; De: LongWord; X2, Y2, Ancho2, Alto2: Integer; Mezcla: DWORD): BOOL; external 'AlphaBlend@msimg32.dll stdcall';
function CreateFont(Alto, Ancho, Giro, Giro2, Peso: Integer; Cursiva, Raya, Tachado, Juego, Salida, Corte, Calidad, Familia: DWORD; Nombre: String): LongWord; external 'CreateFontW@gdi32.dll stdcall';
function SetBkMode(DC: LongWord; Modo: Integer): Integer; external 'SetBkMode@gdi32.dll stdcall';
function SetTextColor(DC: LongWord; Color: DWORD): DWORD; external 'SetTextColor@gdi32.dll stdcall';
function TextOut(DC: LongWord; X, Y: Integer; Texto: String; Largo: Integer): BOOL; external 'TextOutW@gdi32.dll stdcall';
function GdiplusStartup(var Ficha: LongWord; var Entrada: TArranque; Salida: LongWord): Integer; external 'GdiplusStartup@gdiplus.dll stdcall';
function GdipCreateBitmapFromFile(Ruta: String; var B: LongWord): Integer; external 'GdipCreateBitmapFromFile@gdiplus.dll stdcall';
function GdipCreateHBITMAPFromBitmap(B: LongWord; var H: LongWord; Detras: DWORD): Integer; external 'GdipCreateHBITMAPFromBitmap@gdiplus.dll stdcall';
function GdipDisposeImage(B: LongWord): Integer; external 'GdipDisposeImage@gdiplus.dll stdcall';

var
  Escala: Integer;                        { Tamaño de la ventana y de los dibujos, en tanto por ciento }
  Notas, NotasVentana: TArrayOfString;
  Fondo: TBitmapImage;                    { Lo que se ve; Inno Setup lo repinta si algo tapa la ventana }
  Base, Taller, Taller2, Fijo, Antes: LongWord;
  HojaPiezas, HojaSombras, HojaCorona, HojaNoria, HojaVuelo, HojaVentana: LongWord;
  MPieza, MSombra: array[0..31] of TMedida;
  Grupo: array[0..31] of Integer;
  Tapada: array[0..127] of Integer;
  MTapa: array[0..3] of TMedida;
  MVuelo: array[0..53] of TMedida;
  MGlobo: array[0..3] of TMedida;
  MNube: array[0..7] of TMedida;
  Luz, Corona, Noria, ZonaObra, ZonaGlobo, Panel, Esquina: TMedida;
  ZonaNube: array[0..1] of TMedida;
  Sale: array[0..31] of Extended;         { En qué punto del progreso cae cada pieza }
  Cae: array[0..31] of Integer;           { Milisegundos que lleva cayendo; -1, sin salir; -2, en su sitio }
  LaNoria: Integer;
  Nombres: array[0..8] of String;
  MEnciende: array[0..8] of TMedida;
  Brillo: array[0..8] of Integer;
  Letra: LongWord;
  Regla: TLabel;
  Ruta: String;
  Estado, Cambio, Bajado, Volando, Fallos, Tarda, Espera, Copiado, Lento: Integer;
  Reloj, Llamada: LongWord;
  Avance, Meta, FaseCorona, FaseNoria, Giros, Marcha, Reposo: Extended;
  Ultimo: DWORD;
  Copiando, Yendose: Boolean;             { Inno Setup está trabajando y necesita el tiempo }
  Acceso, Acabado, Pulsado, Avisado, Ocupado, SinDibujo, Clasico, Repinta: Boolean;
  Medir: Boolean;
  Tics, Lentos, MuyLentos: array[0..2] of Integer;
  Suma, SumaDibujo, Peor: array[0..2] of Integer;

function QuiereAcceso: Boolean;
begin
  Result := Acceso;
end;

function P(N: Integer): Integer;
begin
  Result := N * Escala div 100;
end;

{ ---- Hojas de dibujos y medidas ---- }

function Lee(var De: TArrayOfString; Nombre: String): TMedida;
var
  I, J, N: Integer;
  V: array[0..5] of Integer;
  S: String;
begin
  for I := 0 to GetArrayLength(De) - 1 do
    if Copy(De[I], 1, Length(Nombre) + 1) = Nombre + '=' then
    begin
      S := Copy(De[I], Length(Nombre) + 2, 99) + ',';
      for N := 0 to 5 do
      begin
        J := Pos(',', S);
        V[N] := StrToIntDef(Copy(S, 1, J - 1), 0);
        S := Copy(S, J + 1, 99);
      end;
      Result.X := V[0];
      Result.Y := V[1];
      Result.Ancho := V[2];
      Result.Alto := V[3];
      Result.DeX := V[4];
      Result.DeY := V[5];
      Exit;
    end;
  RaiseException('Falta la medida ' + Nombre);
end;

function Medida(Nombre: String): TMedida;
begin
  Result := Lee(Notas, Nombre);
end;

{ Una pieza de la ventana, ya en puntos de la pantalla }
function DeVentana(Nombre: String): TMedida;
begin
  Result := Lee(NotasVentana, Nombre);
  Result.X := P(Result.X);
  Result.Y := P(Result.Y);
end;

procedure Apunta(Nombre: String; var Donde: TArrayOfString);
begin
  ExtractTemporaryFile(Nombre);
  if not LoadStringsFromFile(ExpandConstant('{tmp}\') + Nombre, Donde) then
    RaiseException('No se puede leer ' + Nombre);
end;

{ Abre un PNG y lo deja listo para dibujarlo con transparencia }
function Hoja(Nombre: String): LongWord;
var
  B, H: LongWord;
begin
  ExtractTemporaryFile(Nombre);
  B := 0;
  H := 0;
  if (GdipCreateBitmapFromFile(ExpandConstant('{tmp}\') + Nombre, B) <> 0) or (GdipCreateHBITMAPFromBitmap(B, H, 0) <> 0) or (H = 0) then
    RaiseException('No se puede abrir ' + Nombre);
  GdipDisposeImage(B);
  Result := CreateCompatibleDC(0);
  SelectObject(Result, H);
end;

function Lienzo(Ancho, Alto: Integer): LongWord;
var
  DC: LongWord;
begin
  DC := GetDC(0);
  Result := CreateCompatibleDC(DC);
  SelectObject(Result, CreateCompatibleBitmap(DC, Ancho, Alto));
  ReleaseDC(0, DC);
end;

{ ---- Dibujo ---- }

procedure Copia(De, A: LongWord; Z: TMedida);
begin
  BitBlt(A, Z.X, Z.Y, Z.Ancho, Z.Alto, De, Z.X, Z.Y, $CC0020);
end;

procedure Funde(De: LongWord; M: TMedida; A: LongWord; Baja, Fuerza: Integer);
begin
  if Fuerza >= 255 then
    AlphaBlend(A, M.X, M.Y + Baja, M.Ancho, M.Alto, De, M.DeX, M.DeY, M.Ancho, M.Alto, $1FF0000)
  else if Fuerza > 0 then
    AlphaBlend(A, M.X, M.Y + Baja, M.Ancho, M.Alto, De, M.DeX, M.DeY, M.Ancho, M.Alto, $1000000 or (Fuerza shl 16));
end;

function Celda(T: TMedida; N: Integer): TMedida;
begin
  Result := T;
  Result.DeX := (N mod T.DeX) * T.Ancho;
  Result.DeY := (N div T.DeX) * T.Alto;
end;

{ Lo que gira: entre una imagen y la siguiente se ve la mezcla de las dos }
procedure Gira(De: LongWord; T: TMedida; Fase: Extended; Baja, Fuerza: Integer);
var
  F: Extended;
  N, Parte: Integer;
  Z: TMedida;
begin
  F := (Fase - Int(Fase)) * T.DeY;
  N := Trunc(F);
  Parte := Trunc((F - N) * 256);
  if N >= T.DeY then
    N := 0;
  if (Baja <> 0) or (Fuerza < 255) then
  begin
    Funde(De, Celda(T, N), Taller, Baja, Fuerza);
    Exit;
  end;
  Z := T;
  Copia(Taller, Taller2, Z);
  Funde(De, Celda(T, N), Taller, 0, 255);
  Funde(De, Celda(T, (N + 1) mod T.DeY), Taller2, 0, 255);
  if Parte > 0 then
    AlphaBlend(Taller, Z.X, Z.Y, Z.Ancho, Z.Alto, Taller2, Z.X, Z.Y, Z.Ancho, Z.Alto, Parte shl 16);
end;

procedure Muestra(Pantalla: LongWord; Z: TMedida);
var
  A: LongWord;
begin
  A := Fondo.Bitmap.Canvas.Handle;
  Copia(Taller, A, Z);
  Copia(A, Pantalla, Z);
end;

function Zona(X, Y, Hasta, Fin: Integer): TMedida;
begin
  Result.X := X;
  Result.Y := Y;
  Result.Ancho := Hasta - X;
  Result.Alto := Fin - Y;
end;

{ ---- La ciudad ---- }

{ Acelera al caer y rebota un poco }
function Altura(Ms: Integer): Extended;
var
  X: Extended;
begin
  X := Ms * 1.0 / Caida;
  if X >= 1 then
    Result := 0
  else if X < 0.64 then
    Result := 1 - (X / 0.64) * (X / 0.64)
  else
  begin
    X := (X - 0.82) / 0.18;
    Result := 0.075 * (1 - X * X);
  end;
end;

function Parte(X, De, A: Extended): Integer;
begin
  X := (X - De) / (A - De);
  if X <= 0 then Result := 0 else if X >= 1 then Result := 255 else Result := Round(255 * X * X * (3 - 2 * X));
end;

procedure PonTapa(N: Integer; A: LongWord);
begin
  Funde(HojaPiezas, MTapa[N], A, 0, 255);
end;

{ La pieza ya está en su sitio: pasa a formar parte del fondo }
procedure Asienta(I: Integer);
var
  J: Integer;
begin
  Cae[I] := -2;
  Funde(HojaSombras, MSombra[I], Base, 0, 255);
  if I = LaNoria then
    Exit;
  Funde(HojaPiezas, MPieza[I], Base, 0, 255);
  for J := 0 to 3 do
    if Tapada[I * 4 + J] > 0 then
      PonTapa(Tapada[I * 4 + J] - 1, Base);
end;

procedure PonNoria;
var
  I, Ms: Integer;
begin
  Ms := Cae[LaNoria];
  if Ms = -1 then
    Exit;
  if Ms = -2 then
    Gira(HojaNoria, Noria, FaseNoria, 0, 255)
  else
    Gira(HojaNoria, Noria, FaseNoria, -Round(Altura(Ms) * 1.2 * Escala), Parte(Ms, 0, 160));
  { El cerezo y los puestos están delante }
  PonTapa(0, Taller);
  for I := LaNoria + 1 to Piezas - 1 do
    if (Cae[I] = -2) and (MPieza[I].X < Noria.X + Noria.Ancho) and (MPieza[I].Y < Noria.Y + Noria.Alto) then
      Funde(HojaPiezas, MPieza[I], Taller, 0, 255);
end;

procedure PonGrupo(Cual: Integer);
var
  I, J: Integer;
  Hay: Boolean;
begin
  Hay := False;
  for I := 0 to Piezas - 1 do
    if (Grupo[I] = Cual) and (Cae[I] >= 0) and (I <> LaNoria) then
    begin
      Hay := True;
      Funde(HojaPiezas, MPieza[I], Taller, -Round(Altura(Cae[I]) * 1.1 * Escala), Parte(Cae[I], 0, 160));
    end;
  if Hay then
    if Cual = 1 then
      PonTapa(3, Taller)
    else
      for J := 0 to 2 do
        PonTapa(J, Taller);
end;

procedure DibujaObra(Pantalla: LongWord);
var
  I, N: Integer;
begin
  Copia(Base, Taller, ZonaObra);
  for I := 0 to Piezas - 1 do
    if Cae[I] >= 0 then
      Funde(HojaSombras, MSombra[I], Taller, 0, Parte(Cae[I], 0.25 * Caida, 0.66 * Caida));
  PonGrupo(0);
  PonNoria;
  if Volando < 0 then
    Gira(HojaCorona, Corona, FaseCorona, 0, 255)
  else
  begin
    Funde(HojaSombras, Luz, Taller, 0, Parte(Volando, 0, DuraVuelo));
    N := Volando * (Vuelo - 1) div DuraVuelo;
    if N > Vuelo - 1 then
      N := Vuelo - 1;
    Funde(HojaVuelo, MVuelo[N], Taller, 0, 255);
  end;
  PonGrupo(1);
  Muestra(Pantalla, ZonaObra);
end;

{ Lo que flota se mueve de cuarto en cuarto de punto: hay una imagen para cada posición }
procedure Flota(Pantalla: LongWord);
var
  I, N: Integer;
  M: TMedida;
begin
  Copia(Base, Taller, ZonaGlobo);
  N := Round(Sin(Reposo / 2600 * 6.2831853) * 7 * 4 * Escala / 100) + 4000;
  Funde(HojaPiezas, MGlobo[N mod 4], Taller, N div 4 - 1000, 255);
  Muestra(Pantalla, ZonaGlobo);
  for I := 0 to 1 do
  begin
    Copia(Base, Taller, ZonaNube[I]);
    N := Round(Sin(Reposo / (9000 + I * 2500) * 6.2831853 + I) * 9 * 4 * Escala / 100) + 4000;
    M := MNube[I * 4 + N mod 4];
    M.X := M.X + N div 4 - 1000 + P(13) * I;   { La de la derecha no llega a tocar el edificio }
    Funde(HojaPiezas, M, Taller, 0, 255);
    Muestra(Pantalla, ZonaNube[I]);
  end;
end;

{ ---- El panel de la izquierda ---- }

function EnSitio(I: Integer): Boolean;
begin
  case I of
    0, 2, 8: Result := Estado = Inicio;
    1, 3: Result := Estado = Final;
    5: Result := Estado <> Obra;
  else
    Result := True;
  end;
end;

procedure Pon(Nombre: String; A: LongWord; Fuerza: Integer);
begin
  Funde(HojaVentana, DeVentana(Nombre), A, 0, Fuerza);
end;

procedure PonBoton(I: Integer; A: LongWord);
begin
  if (I < 2) and (Bajado = I) and (Brillo[I] > 0) then
    Pon(Nombres[I] + '-x', A, 255)
  else
  begin
    if Brillo[I] < 255 then
      Pon(Nombres[I], A, 255);
    Pon(Nombres[I] + '-h', A, Brillo[I]);
  end;
end;

procedure DibujaPanel(Pantalla: LongWord);
var
  A: LongWord;
  I, N, Total, D: Integer;
  M, C: TMedida;
begin
  A := Fondo.Bitmap.Canvas.Handle;
  Copia(Fijo, A, Panel);
  case Estado of
    Inicio:
      begin
        Pon('t-inicio', A, 255);
        PonBoton(0, A);
        if Acceso then Pon('acceso-1', A, 255) else Pon('acceso-0', A, 255);
        Pon('carpeta', A, 255);
        SelectObject(A, Letra);
        SetBkMode(A, 1);
        SetTextColor(A, $F3E3D3);
        TextOut(A, P(78), P(492), Ruta, Length(Ruta));
        PonBoton(2, A);
      end;
    Obra:
      begin
        Pon('t-progreso', A, 255);
        N := Trunc(Avance);
        if N >= 100 then Total := 3 else if N >= 10 then Total := 2 else Total := 1;
        for I := 0 to Total - 1 do
        begin
          if Total - I = 3 then D := N div 100 else if Total - I = 2 then D := N div 10 mod 10 else D := N mod 10;
          M := DeVentana('d' + IntToStr(D));
          M.X := M.X + I * P(36);
          Funde(HojaVentana, M, A, 0, 255);
        end;
        M := DeVentana('dp');
        M.X := P(40) + Total * P(36) + P(4);
        Funde(HojaVentana, M, A, 0, 255);
        M := DeVentana('pista0');
        C := DeVentana('cubo0');
        for I := 0 to 18 do
        begin
          M.X := P(32 + 18 * I);
          Funde(HojaVentana, M, A, 0, 255);
        end;
        for I := 0 to 18 do
        begin
          C.X := P(32 + 18 * I);
          Funde(HojaVentana, C, A, 0, Trunc((Avance * 0.19 - I) * 255));
        end;
      end;
    Final:
      begin
        Pon('t-final', A, 255);
        PonBoton(1, A);
        PonBoton(3, A);
      end;
  end;
  PonBoton(6, A);
  PonBoton(7, A);
  { De una pantalla a otra, la anterior se desvanece }
  if Cambio > 0 then
    AlphaBlend(A, Panel.X, Panel.Y, Panel.Ancho, Panel.Alto, Antes, Panel.X, Panel.Y, Panel.Ancho, Panel.Alto, Parte(Cambio, 0, 260) shl 16);
  Copia(A, Pantalla, Panel);
  Copia(Fijo, A, Esquina);
  PonBoton(4, A);
  if EnSitio(5) then
    PonBoton(5, A);
  Copia(A, Pantalla, Esquina);
end;

procedure PonEstado(Nuevo: Integer);
begin
  Copia(Fondo.Bitmap.Canvas.Handle, Antes, Panel);
  Cambio := 260;
  Estado := Nuevo;
  Repinta := True;
end;

procedure PonRuta;
begin
  Ruta := MinimizePathName(WizardForm.DirEdit.Text, Regla.Font, P(206));
  Repinta := True;
end;

{ ---- Los botones ---- }

procedure AlReloj(H: HWND; Mensaje: UINT; Id: UINT; Hora: DWORD); forward;

{ Pulsa un botón de Inno Setup desde la cola de mensajes, como haría el ratón. Llamar a su OnClick desde aquí
  dejaría toda la instalación corriendo dentro de esta función, y el reloj fallaría a veces. }
procedure Pulsa(Boton: TNewButton);
begin
  PostMessage(WizardForm.Handle, $111, 0, Boton.Handle);
end;

procedure ArrancaReloj;
begin
  Ultimo := Milisegundos div Lento;
  if Llamada = 0 then
    Llamada := CreateCallback(@AlReloj);
  Reloj := SetTimer(0, 0, 10, Llamada);
end;

procedure EmpiezaObra;
begin
  Avance := 0;
  PonEstado(Obra);
end;

procedure Instala;
begin
  if Estado <> Inicio then
    Exit;
  EmpiezaObra;
  Espera := 280;   { Primero cambia la pantalla; después, Inno Setup empieza a trabajar }
end;

procedure Termina(Abre: Boolean);
begin
  Yendose := True;
  if WizardForm.RunList.Items.Count > 0 then
    WizardForm.RunList.Checked[0] := Abre;
  Pulsa(WizardForm.NextButton);
end;

procedure CambiaCarpeta;
var
  Nueva: String;
begin
  Nueva := WizardForm.DirEdit.Text;
  KillTimer(0, Reloj);
  if BrowseForFolder(CustomMessage('Carpeta'), Nueva, True) then
  begin
    { En una carpeta con otras cosas, el launcher va en la suya }
    if CompareText(ExtractFileName(RemoveBackslashUnlessRoot(Nueva)), '{#Nombre}') <> 0 then
      Nueva := AddBackslash(Nueva) + '{#Nombre}';
    WizardForm.DirEdit.Text := Nueva;
    PonRuta;
  end;
  ArrancaReloj;
end;

procedure Visita(Web: String);
var
  Codigo: Integer;
begin
  ShellExec('open', Web, '', '', SW_SHOWNORMAL, ewNoWait, Codigo);
end;

function Dentro(M: TMedida; R: TPunto): Boolean;
begin
  Result := (R.X >= M.X) and (R.X < M.X + M.Ancho) and (R.Y >= M.Y) and (R.Y < M.Y + M.Alto);
end;

{ Qué hay bajo el ratón, o -1 }
function Bajo(var R: TPunto): Integer;
var
  I: Integer;
begin
  GetCursorPos(R);
  ScreenToClient(WizardForm.Handle, R);
  Result := -1;
  for I := 0 to Encendibles - 1 do
    if EnSitio(I) and Dentro(MEnciende[I], R) then
      Result := I;
end;

procedure AlPulsar(Sender: TObject);
var
  R: TPunto;
  I: Integer;
begin
  I := Bajo(R);
  if (Bajado >= 0) and (Bajado <> I) then
    Exit;
  case I of
    0: Instala;
    1: Termina(True);
    2: CambiaCarpeta;
    3: Termina(False);
    4: ShowWindow(WizardForm.Handle, 6);
    5: if Estado = Final then Termina(False) else Pulsa(WizardForm.CancelButton);
    6: Visita('{#Comunidad}');
    7: Visita('{#Servidor}');
    8:
      begin
        Acceso := not Acceso;
        Repinta := True;
      end;
  end;
end;

procedure MiraRaton(Ms: Integer);
var
  R: TPunto;
  I, Sobre, Va: Integer;
  Activa, Abajo: Boolean;
begin
  Sobre := Bajo(R);
  Activa := GetForegroundWindow = WizardForm.Handle;
  Abajo := GetKeyState(1) < 0;
  if not Activa then
    Sobre := -1;
  if Sobre >= 0 then
    Fondo.Cursor := crHand
  else
    Fondo.Cursor := crDefault;
  for I := 0 to Encendibles - 1 do
  begin
    if I = Sobre then Va := Brillo[I] + Ms * 255 div 90 else Va := Brillo[I] - Ms * 255 div 140;
    if Va > 255 then Va := 255;
    if (Va < 0) or not EnSitio(I) then Va := 0;
    if Va <> Brillo[I] then
    begin
      Brillo[I] := Va;
      Repinta := True;
    end;
  end;
  if Abajo and not Pulsado and Activa then
  begin
    Pulsado := True;
    Bajado := Sobre;
    Repinta := True;
    { La ventana se mueve desde la franja de arriba }
    if (Sobre < 0) and (R.X >= 0) and (R.X < WizardForm.ClientWidth) and (R.Y >= 0) and (R.Y < P(40)) then
    begin
      ReleaseCapture;
      SendMessage(WizardForm.Handle, $A1, 2, 0);
    end;
  end
  else if not Abajo and Pulsado then
  begin
    Pulsado := False;
    Bajado := -1;
    Repinta := True;
  end;
end;

{ ---- El reloj ---- }

{ Mientras Inno Setup trabaja, Windows detiene la ventana hasta medio segundo seguido (al crear los accesos directos,
  por ejemplo). Por eso, hasta que termina, la escena va despacio y la barra llega solo al 8 %: la ciudad se construye
  después, sin nada que la frene. Si la copia se alarga, la construcción empieza igualmente. }
procedure AvanzaObra(Ms: Integer);
var
  I: Integer;
  Tope, Falta: Extended;
  Quedan: Boolean;
begin
  if Copiando then
    Copiado := Copiado + Ms;
  if Acabado then
    Tope := 80
  else if Copiado < 2500 then
    Tope := Meta * 0.08
  else
    Tope := 8 + Meta * 0.7;
  if Volando < 0 then
  begin
    if Avance < Tope then
      Avance := Avance + Ms * 100.0 / Duracion;
    if Avance > Tope then
      Avance := Tope;
  end;
  Quedan := False;
  for I := 0 to Piezas - 1 do
  begin
    if Cae[I] >= 0 then
    begin
      Cae[I] := Cae[I] + Ms;
      if Cae[I] >= Caida then
        Asienta(I);
    end
    else if (Cae[I] = -1) and (Avance >= Sale[I]) then
      Cae[I] := 0;
    Quedan := Quedan or (Cae[I] <> -2);
  end;
  if Volando >= 0 then
  begin
    Volando := Volando + Ms;
    Avance := 80 + 20.0 * Volando / DuraVuelo;
    if Avance > 100 then
      Avance := 100;
  end
  else if not Acabado then
    FaseCorona := FaseCorona + Ms * Marcha / VueltaCorona
  else
  begin
    { La corona acelera y completa vueltas justas, para salir volando desde su primera imagen }
    Falta := (80 - Avance) * Duracion / 100;
    if Giros = 0 then
      Giros := Round(FaseCorona + Falta * 0.00065);
    if Falta > Ms then
      FaseCorona := FaseCorona + (Giros - FaseCorona) * Ms / Falta * Marcha
    else
      FaseCorona := Giros;
    if not Quedan and (FaseCorona = Giros) then
      Volando := 0;
  end;
end;

procedure Anima(Ms: Integer; Pantalla: LongWord);
begin
  { Los cambios de velocidad son suaves }
  if Copiando and (Copiado < 2500) then
    Marcha := Marcha + (0.2 - Marcha) * Ms / 90
  else
    Marcha := Marcha + (1 - Marcha) * Ms / 180;
  Reposo := Reposo + Ms * Marcha;
  FaseNoria := FaseNoria + Ms * 1.0 / VueltaNoria;
  case Estado of
    Inicio:
      begin
        FaseCorona := FaseCorona + Ms * 1.0 / VueltaCorona;
        Copia(Base, Taller, Corona);
        Gira(HojaCorona, Corona, FaseCorona, 0, 255);
        Muestra(Pantalla, Corona);
      end;
    Obra:
      begin
        AvanzaObra(Ms);
        DibujaObra(Pantalla);
        Repinta := True;
        if Volando >= DuraVuelo then
        begin
          Funde(HojaSombras, Luz, Base, 0, 255);
          Funde(HojaVuelo, MVuelo[Vuelo - 1], Base, 0, 255);
          PonEstado(Final);
        end;
      end;
    Final:
      begin
        Copia(Base, Taller, Noria);
        PonNoria;
        Muestra(Pantalla, Noria);
      end;
  end;
  Flota(Pantalla);
end;

{ Con el launcher abierto, Inno Setup pregunta si puede cerrarlo en una página que aquí no se ve }
procedure SigueSiEspera;
begin
  if (Estado <> Obra) or Avisado or (WizardForm.CurPageID <> wpPreparing) then
    Exit;
  if WizardForm.NextButton.Enabled then
  begin
    if WizardForm.PreparingYesRadio.Visible then
      WizardForm.PreparingYesRadio.Checked := True;
    Pulsa(WizardForm.NextButton);
  end
  else if WizardForm.PreparingErrorBitmapImage.Visible then
  begin
    Avisado := True;
    MsgBox(WizardForm.PreparingLabel.Caption, mbError, MB_OK);
    Pulsa(WizardForm.CancelButton);
  end;
end;

procedure Fotograma;
var
  Ahora, Pantalla: DWORD;
  Ms: Integer;
begin
  Ahora := Milisegundos div Lento;
  Ms := Ahora - Ultimo;
  Ultimo := Ahora;
  if Medir then
  begin
    Tics[Estado] := Tics[Estado] + 1;
    Suma[Estado] := Suma[Estado] + Ms;
    if Ms > 25 then Lentos[Estado] := Lentos[Estado] + 1;
    if Ms > 50 then
    begin
      MuyLentos[Estado] := MuyLentos[Estado] + 1;
      Log(Format('Medida: %d ms sin dibujar, estado %d, avance %d, pagina %d', [Ms, Estado, Trunc(Avance), WizardForm.CurPageID]));
    end;
    if Ms > Peor[Estado] then Peor[Estado] := Ms;
  end;
  { Si Windows se entretiene, el movimiento continúa donde estaba, sin saltos }
  if Ms > 34 then
    Ms := 34;
  MiraRaton(Ms);
  if not SinDibujo then
  begin
    Pantalla := GetDC(WizardForm.Handle);
    try
      Anima(Ms, Pantalla);
      if Repinta or (Cambio > 0) then
      begin
        Repinta := False;
        DibujaPanel(Pantalla);
        if Cambio > 0 then
        begin
          Cambio := Cambio - Ms;
          Repinta := True;
        end;
      end;
    except
      { Si falla el dibujo, la instalación termina igual }
      Fallos := Fallos + 1;
      SinDibujo := Fallos > 20;
      Log(Format('Falla el dibujo en el estado %d, avance %d: %s', [Estado, Trunc(Avance), GetExceptionMessage]));
    end;
    ReleaseDC(WizardForm.Handle, Pantalla);
  end
  else if (Estado = Obra) and Acabado then
    PonEstado(Final);
  Tarda := Milisegundos div Lento - Ahora;
  if Medir then
    SumaDibujo[Estado] := SumaDibujo[Estado] + Tarda;
  if Espera > 0 then
  begin
    Espera := Espera - Ms;
    if Espera <= 0 then
    begin
      Copiando := True;
      Pulsa(WizardForm.NextButton);
    end;
  end;
  SigueSiEspera;
end;

procedure AlReloj(H: HWND; Mensaje: UINT; Id: UINT; Hora: DWORD);
var
  N: Integer;
begin
  if Ocupado or (IsIconic(WizardForm.Handle) <> 0) then
    Exit;
  { Mientras se copian archivos, el dibujo ocupa como mucho la mitad del tiempo }
  if Copiando and (Integer(Milisegundos div Lento - Ultimo) < 2 * Tarda) then
    Exit;
  Ocupado := True;
  try
    N := 0;
    repeat
      Fotograma;
      N := N + 1;
      if Copiando or Yendose then
        Break;
      { Una imagen por cada refresco de la pantalla, hasta que haya algo que atender }
      try
        EsperaPantalla;
      except
        Break;
      end;
    until (N >= 30) or (GetQueueStatus($EF) shr 16 <> 0);
    { La cuenta empieza ahora: si ya hubiera vencido, Inno Setup nunca vería vacía su cola de mensajes }
    Reloj := SetTimer(0, Reloj, 10, Llamada);
  finally
    Ocupado := False;
  end;
end;

{ ---- Montaje ---- }

{ El mayor tamaño que pide la pantalla y cabe en ella }
function EligeEscala: Integer;
var
  DC: LongWord;
  Puntos: Integer;
begin
  Puntos := StrToIntDef(ExpandConstant('{param:ESCALA|0}'), 0);
  if Puntos = 0 then
  begin
    DC := GetDC(0);
    Puntos := GetDeviceCaps(DC, 88) * 100 div 96;
    ReleaseDC(0, DC);
  end;
  Result := 100;
  while (Result < 150) and (Result + 25 <= Puntos) and (960 * (Result + 25) div 100 <= GetSystemMetrics(0))
    and (600 * (Result + 25) div 100 <= GetSystemMetrics(1) * 94 div 100) do
    Result := Result + 25;
end;

procedure Reparte(De, A: Integer; Primera, Cada: Extended);
var
  I: Integer;
begin
  for I := De to A do
    Sale[I] := 8 + 0.87 * (Primera + (I - De) * Cada);
end;

procedure CargaDibujos;
var
  I, J: Integer;
  M: TMedida;
  Ficha: LongWord;
  Entrada: TArranque;
  S: String;
begin
  Entrada.Version := 1;
  if GdiplusStartup(Ficha, Entrada, 0) <> 0 then
    RaiseException('No se puede iniciar GDI+');
  S := IntToStr(Escala) + '-';
  Apunta(S + 'medidas.txt', Notas);
  Apunta('ventana-' + IntToStr(Escala) + '.txt', NotasVentana);
  HojaVentana := Hoja('ventana-' + IntToStr(Escala) + '.png');
  Base := Hoja(S + 'fondo.png');
  HojaPiezas := Hoja(S + 'piezas.png');
  HojaSombras := Hoja(S + 'sombras.png');
  HojaCorona := Hoja(S + 'corona.png');
  HojaNoria := Hoja(S + 'noria.png');
  HojaVuelo := Hoja(S + 'vuelo.png');

  M := Medida('noria');
  LaNoria := M.X;
  for I := 0 to Piezas - 1 do
  begin
    Cae[I] := -1;
    MSombra[I] := Medida('sombra' + IntToStr(I));
    if I <> LaNoria then
    begin
      MPieza[I] := Medida('pieza' + IntToStr(I));
      M := Medida('tapas' + IntToStr(I));
      Grupo[I] := M.X;
      Tapada[I * 4] := M.Y;
      Tapada[I * 4 + 1] := M.Ancho;
      Tapada[I * 4 + 2] := M.Alto;
      Tapada[I * 4 + 3] := M.DeX;
    end;
  end;
  MTapa[0] := Medida('tapa-ti');
  MTapa[1] := Medida('tapa-td');
  MTapa[2] := Medida('tapa-fa');
  MTapa[3] := Medida('tapa-tf');
  Luz := Medida('luz');
  Corona := Medida('celda-corona');
  Noria := Medida('celda-noria');
  for I := 0 to Vuelo - 1 do
    MVuelo[I] := Medida('vuelo' + IntToStr(I));
  for I := 0 to 3 do
  begin
    MGlobo[I] := Medida('globo' + IntToStr(I));
    for J := 0 to 1 do
      MNube[J * 4 + I] := Medida('nube' + IntToStr(J) + IntToStr(I));
  end;
  { Dónde se mueve cada cosa, con su margen }
  ZonaObra := Zona(P(431), 0, P(855), P(490));
  I := P(9);
  M := MGlobo[0];
  ZonaGlobo := Zona(M.X, M.Y - I, M.X + M.Ancho + 1, M.Y + M.Alto + I);
  I := P(14);
  for J := 0 to 1 do
  begin
    M := MNube[J * 4];
    ZonaNube[J] := Zona(M.X - I * (1 - J) + P(3) * J, M.Y, M.X + M.Ancho + I * (1 + J), M.Y + M.Alto);
  end;

  { El orden de la obra: árboles del fondo, torre y edificio a la vez, noria, casas, puestos y cerezo }
  Reparte(0, 1, 3, 4);
  Reparte(2, 15, 1, 3);
  Reparte(16, 22, 17, 4);
  Reparte(23, 23, 44, 0);
  Reparte(24, 25, 47, 5);
  Reparte(26, 27, 56, 4);
  Reparte(28, 29, 59, 5);
  Reparte(30, 31, 63, 4);

  Nombres[0] := 'instalar';
  Nombres[1] := 'abrir';
  Nombres[2] := 'cambiar';
  Nombres[3] := 'salir';
  Nombres[4] := 'min';
  Nombres[5] := 'cerrar';
  Nombres[6] := 'web-calvos';
  Nombres[7] := 'web-craft';
  Nombres[8] := 'acceso-1';
  for I := 0 to Encendibles - 1 do
    MEnciende[I] := DeVentana(Nombres[I]);
  { Los botones grandes llevan sombra alrededor }
  for I := 0 to 1 do
  begin
    MEnciende[I].X := MEnciende[I].X + P(8);
    MEnciende[I].Ancho := MEnciende[I].Ancho - P(16);
    MEnciende[I].Alto := P(90);
  end;
end;

procedure Aparta(C: TControl);
begin
  C.Left := -9000;
end;

procedure InitializeWizard;
var
  I: Integer;
  A: LongWord;
begin
  { Si alguien quitó el acceso directo, al reinstalar no vuelve a aparecer }
  Acceso := (CarpetaAnterior = '') and not FileExists(AddBackslash(WizardForm.DirEdit.Text) + '{#Archivo}')
    or FileExists(ExpandConstant('{autodesktop}\{#Nombre}.lnk'));
  Clasico := WizardSilent;
  if Clasico then
    Exit;
  { Para las pruebas: anotar los tiempos en el registro y grabar a cámara lenta }
  Medir := ExpandConstant('{param:MEDIR|0}') = '1';
  Lento := StrToIntDef(ExpandConstant('{param:LENTO|1}'), 1);
  if Lento < 1 then
    Lento := 1;
  Marcha := 1;
  Bajado := -1;
  Volando := -1;
  Escala := EligeEscala;
  try
    CargaDibujos;
  except
    { Sin los dibujos queda la ventana normal de Inno Setup, que instala lo mismo }
    Log('No se puede montar la ventana: ' + GetExceptionMessage);
    Clasico := True;
    Exit;
  end;

  WizardForm.BorderStyle := bsNone;
  WizardForm.Color := $1F0D06;
  WizardForm.ClientWidth := P(960);
  WizardForm.ClientHeight := P(600);
  WizardForm.Left := (GetSystemMetrics(0) - WizardForm.Width) div 2;
  WizardForm.Top := (GetSystemMetrics(1) - WizardForm.Height) div 2;
  { Fuera de la vista, los botones de Inno Setup siguen atendiendo a Intro y Escape }
  Aparta(WizardForm.OuterNotebook);
  Aparta(WizardForm.Bevel);
  Aparta(WizardForm.BeveledLabel);
  Aparta(WizardForm.BackButton);
  Aparta(WizardForm.NextButton);
  Aparta(WizardForm.CancelButton);

  Fondo := TBitmapImage.Create(WizardForm);
  Fondo.Parent := WizardForm;
  Fondo.SetBounds(0, 0, P(960), P(600));
  Fondo.Bitmap.Width := P(960);
  Fondo.Bitmap.Height := P(600);
  Fondo.OnClick := @AlPulsar;
  Regla := TLabel.Create(WizardForm);
  Regla.Parent := WizardForm;
  Regla.Visible := False;
  Regla.Font.Name := 'Segoe UI';
  Regla.Font.Height := -P(13);
  Letra := CreateFont(-P(13), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, 'Segoe UI');

  Taller := Lienzo(P(960), P(600));
  Taller2 := Lienzo(P(960), P(600));
  Fijo := Lienzo(P(960), P(600));
  Antes := Lienzo(P(430), P(600));
  { Lo que no cambia nunca }
  BitBlt(Fijo, 0, 0, P(960), P(600), Base, 0, 0, $CC0020);
  Pon('titulo', Fijo, 255);
  Pon('logo', Fijo, 255);
  Pon('calvos', Fijo, 255);
  A := Fondo.Bitmap.Canvas.Handle;
  BitBlt(A, 0, 0, P(960), P(600), Fijo, 0, 0, $CC0020);
  Panel.X := 0;
  Panel.Y := P(184);
  Panel.Ancho := P(428);
  Panel.Alto := P(600) - Panel.Y;
  Esquina.X := P(866);
  Esquina.Ancho := P(960) - Esquina.X;
  Esquina.Alto := P(36);
  Estado := Inicio;
  PonRuta;
  { La primera imagen, completa antes de que se vea la ventana }
  A := Lienzo(P(960), P(600));
  Anima(0, A);
  DibujaPanel(A);
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Esquinas: Integer;
begin
  if Clasico then
    Exit;
  if (CurPageID = wpWelcome) and (Reloj = 0) then
  begin
    { Botón en la barra de tareas que se puede minimizar }
    SetWindowLong(WizardForm.Handle, -16, GetWindowLong(WizardForm.Handle, -16) or $A0000);
    try
      Esquinas := 2;
      DwmSetWindowAttribute(WizardForm.Handle, 33, Esquinas, 4);
    except
    end;
    AfinaReloj(1);
    ArrancaReloj;
  end;
  { Al pulsar Intro }
  if (Estado = Inicio) and (CurPageID <> wpWelcome) then
  begin
    EmpiezaObra;
    Copiando := True;
  end;
  if CurPageID = wpFinished then
  begin
    Acabado := True;
    Copiando := False;
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
  if MaxProgress > 0 then
    Meta := CurProgress * 100.0 / MaxProgress;
end;

{ Antes de empezar, salir no necesita confirmación }
procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  if CurPageID = wpWelcome then
    Confirm := False;
end;

{ Intro no salta la construcción }
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := Clasico or (CurPageID <> wpFinished) or (Estado = Final);
end;

procedure DeinitializeSetup;
var
  I: Integer;
begin
  if Reloj = 0 then
    Exit;
  KillTimer(0, Reloj);
  SueltaReloj(1);
  if Medir then
    for I := 0 to 2 do
      if Suma[I] > 0 then
        Log(Format('Medida: estado %d, %d imagenes en %d ms, dibujo %d ms, mas de 25 ms: %d, mas de 50 ms: %d, peor %d ms', [I, Tics[I], Suma[I], SumaDibujo[I], Lentos[I], MuyLentos[I], Peor[I]]));
end;
