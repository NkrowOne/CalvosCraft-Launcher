{ La ventana propia del instalador. Tapa la de Inno Setup, que sigue haciendo el trabajo por debajo:
  un fondo animado (la isla, que se construye con el progreso) y, encima, piezas con transparencia.
  Las medidas de imagenes\medidas.txt están en puntos de una ventana de 960 × 600. }

type
  TPunto = record X, Y: Integer; end;
  TMedida = record X, Y, Ancho, Alto, DeX, DeY: Integer; end;

const
  Inicio = 0;
  Obra = 1;
  Final = 2;
  Cuadros = 60;      { Los de la construcción }
  Vuelta = 36;       { Los de cada animación en bucle }
  Pausa = 85;        { Milisegundos entre cuadros del bucle }
  Duracion = 4200;   { Lo mínimo que tarda la construcción, en milisegundos }

function SetTimer(H: HWND; Id, Cada: UINT; Proc: LongWord): UINT; external 'SetTimer@user32.dll stdcall';
function KillTimer(H: HWND; Id: UINT): BOOL; external 'KillTimer@user32.dll stdcall';
function GetTickCount: DWORD; external 'GetTickCount@kernel32.dll stdcall';
function GetCursorPos(var P: TPunto): BOOL; external 'GetCursorPos@user32.dll stdcall';
function ScreenToClient(H: HWND; var P: TPunto): BOOL; external 'ScreenToClient@user32.dll stdcall';
function GetKeyState(Tecla: Integer): SmallInt; external 'GetKeyState@user32.dll stdcall';
function GetForegroundWindow: HWND; external 'GetForegroundWindow@user32.dll stdcall';
function ReleaseCapture: BOOL; external 'ReleaseCapture@user32.dll stdcall';
function IsIconic(H: HWND): Integer; external 'IsIconic@user32.dll stdcall';
function ShowWindow(H: HWND; Modo: Integer): BOOL; external 'ShowWindow@user32.dll stdcall';
function GetSystemMetrics(Cual: Integer): Integer; external 'GetSystemMetrics@user32.dll stdcall';
function GetDC(H: HWND): LongWord; external 'GetDC@user32.dll stdcall';
function ReleaseDC(H: HWND; DC: LongWord): Integer; external 'ReleaseDC@user32.dll stdcall';
function GetDeviceCaps(DC: LongWord; Cual: Integer): Integer; external 'GetDeviceCaps@gdi32.dll stdcall';
function BitBlt(A: LongWord; X, Y, Ancho, Alto: Integer; De: LongWord; X2, Y2: Integer; Modo: DWORD): BOOL; external 'BitBlt@gdi32.dll stdcall';
function TransparentBlt(A: LongWord; X, Y, Ancho, Alto: Integer; De: LongWord; X2, Y2, Ancho2, Alto2: Integer; Vacio: DWORD): BOOL; external 'TransparentBlt@msimg32.dll stdcall';
function GetWindowLong(H: HWND; Cual: Integer): Integer; external 'GetWindowLongW@user32.dll stdcall';
function SetWindowLong(H: HWND; Cual, Valor: Integer): Integer; external 'SetWindowLongW@user32.dll stdcall';
function DwmSetWindowAttribute(H: HWND; Cual: DWORD; var Valor: Integer; Largo: DWORD): Integer; external 'DwmSetWindowAttribute@dwmapi.dll stdcall delayload';

var
  Medidas: TArrayOfString;
  Escala, Juego: Integer;      { Tamaño de la ventana y juego de cuadros, en tanto por ciento }
  Fondo: TBitmapImage;
  Quieta, Limpia: TBitmapImage;
  Tiras, Cielos: array[0..2] of TBitmapImage;
  Zonas: array[0..2] of TMedida;
  Hojas: array[0..5] of TBitmapImage;
  Trozos: array[1..60] of TMedida;
  Pistas, Cubos: array[0..18] of TBitmapImage;
  Cifras: array[0..2] of TBitmapImage;
  Numeros: array[0..9] of TPngImage;
  Porcentaje, Titulo, Minimizar, Cerrar, TextoInicio, TextoObra, TextoFinal: TBitmapImage;
  Instalar, Abrir, Cambiar, Salir, AccesoSi, AccesoNo, RotuloCarpeta: TBitmapImage;
  Encima: array[0..5] of TBitmapImage;
  Caras: array[0..5] of TPngImage;      { De los dos botones grandes: en reposo, con el ratón encima y hundido }
  Hundido: array[0..1] of Boolean;
  RutaCarpeta: TLabel;
  Estado, Cuadro, Paso, Puesto, Fallos: Integer;
  Reloj, Llamada: LongWord;
  Avance, Meta: Extended;
  Ultimo, UltimoBucle: DWORD;
  Acceso, Acabado, Pulsado, Avisado, Ocupado, SinDibujo: Boolean;

function QuiereAcceso: Boolean;
begin
  Result := Acceso;
end;

function P(N: Integer): Integer;
begin
  Result := N * Escala div 100;
end;

function Medida(Nombre: String): TMedida;
var
  I, J, N: Integer;
  V: array[0..5] of Integer;
  S: String;
begin
  for I := 0 to GetArrayLength(Medidas) - 1 do
    if Copy(Medidas[I], 1, Length(Nombre) + 1) = Nombre + '=' then
    begin
      S := Copy(Medidas[I], Length(Nombre) + 2, 99) + ',';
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

function Png(Grupo, Nombre: String): TPngImage;
begin
  ExtractTemporaryFile(Grupo + '-' + Nombre + '.png');
  Result := TPngImage.Create;
  Result.LoadFromFile(ExpandConstant('{tmp}\') + Grupo + '-' + Nombre + '.png');
end;

{ Un PNG en un control que aún no se ve }
function Imagen(Grupo, Nombre: String): TBitmapImage;
var
  G: TPngImage;
begin
  G := Png(Grupo, Nombre);
  Result := TBitmapImage.Create(WizardForm);
  Result.BackColor := clNone;
  Result.PngImage := G;
  Result.Visible := False;
  G.Free;
end;

function PiezaEn(Nombre, Archivo: String): TBitmapImage;
var
  M: TMedida;
begin
  M := Medida(Nombre);
  Result := Imagen('piezas-' + IntToStr(Escala), Archivo);
  Result.Parent := WizardForm;
  Result.SetBounds(P(M.X), P(M.Y), P(M.Ancho), P(M.Alto));
end;

function Pieza(Nombre: String): TBitmapImage;
begin
  Result := PiezaEn(Nombre, Nombre);
end;

procedure Boton(Pieza: TBitmapImage; Accion: TNotifyEvent);
begin
  Pieza.Cursor := crHand;
  Pieza.OnClick := Accion;
end;

{ ---- El fondo ---- }

{ Primero el cielo y encima los bloques: así el cielo conserva sus colores }
procedure PonCelda(Tira, Celda: Integer);
var
  De, A, Cielo: LongWord;
begin
  De := Tiras[Tira].Bitmap.Canvas.Handle;
  Cielo := Cielos[Tira].Bitmap.Canvas.Handle;
  A := Fondo.Bitmap.Canvas.Handle;
  with Zonas[Tira] do
  begin
    BitBlt(A, X, Y, Ancho, Alto, Cielo, 0, 0, $CC0020);
    TransparentBlt(A, X, Y, Ancho, Alto, De, Celda * Ancho, 0, Ancho, Alto, 0);
  end;
end;

{ La isla del principio, tal como la espera el primer cuadro de la construcción }
procedure IslaQuieta;
var
  De, A: LongWord;
begin
  De := Quieta.Bitmap.Canvas.Handle;
  A := Fondo.Bitmap.Canvas.Handle;
  BitBlt(A, 0, 0, Quieta.Bitmap.Width, Quieta.Bitmap.Height, De, 0, 0, $CC0020);
  Fondo.Invalidate;
end;

procedure LimpiaCielo;
var
  De, A: LongWord;
begin
  De := Limpia.Bitmap.Canvas.Handle;
  A := Fondo.Bitmap.Canvas.Handle;
  TransparentBlt(A, 0, 0, Limpia.Bitmap.Width, Limpia.Bitmap.Height, De, 0, 0, Limpia.Bitmap.Width, Limpia.Bitmap.Height, 0);
end;

{ El negro absoluto marca lo que no cambia respecto al cuadro anterior }
procedure PonCuadro(N: Integer);
var
  De, A: LongWord;
begin
  De := Hojas[(N - 1) div 10].Bitmap.Canvas.Handle;
  A := Fondo.Bitmap.Canvas.Handle;
  with Trozos[N] do
    TransparentBlt(A, X, Y, Ancho, Alto, De, DeX, DeY, Ancho, Alto, 0);
end;

procedure CargaTira(N: Integer; Nombre: String);
begin
  Zonas[N] := Medida(IntToStr(Juego) + '-' + Nombre);
  Tiras[N] := Imagen(IntToStr(Juego), Nombre);
  Cielos[N] := Imagen(IntToStr(Juego), 'cielo-' + Nombre);
end;

{ ---- Las pantallas ---- }

procedure PonCifras(N: Integer);
var
  I, D, Total: Integer;
begin
  if N = Puesto then
    Exit;
  Puesto := N;
  if N >= 100 then Total := 3 else if N >= 10 then Total := 2 else Total := 1;
  for I := 0 to 2 do
  begin
    Cifras[I].Visible := (Estado = Obra) and (I < Total);
    if I < Total then
    begin
      if Total - I = 3 then D := N div 100 else if Total - I = 2 then D := N div 10 mod 10 else D := N mod 10;
      Cifras[I].PngImage := Numeros[D];
    end;
  end;
  Porcentaje.Left := Cifras[0].Left + Total * P(36) + P(4);
  for I := 0 to 18 do
    Cubos[I].Visible := (Estado = Obra) and (N * 19 >= (I + 1) * 100 - 50);
end;

procedure PonRuta;
begin
  RutaCarpeta.Caption := MinimizePathName(WizardForm.DirEdit.Text, RutaCarpeta.Font, P(206));
end;

procedure PonEstado(Nuevo: Integer);
var
  I: Integer;
begin
  Estado := Nuevo;
  for I := 0 to 5 do
    Encima[I].Visible := False;
  Cerrar.Visible := Estado <> Obra;
  TextoInicio.Visible := Estado = Inicio;
  Instalar.Visible := Estado = Inicio;
  Cambiar.Visible := Estado = Inicio;
  RotuloCarpeta.Visible := Estado = Inicio;
  RutaCarpeta.Visible := Estado = Inicio;
  AccesoSi.Visible := (Estado = Inicio) and Acceso;
  AccesoNo.Visible := (Estado = Inicio) and not Acceso;
  TextoObra.Visible := Estado = Obra;
  Porcentaje.Visible := Estado = Obra;
  for I := 0 to 18 do
    Pistas[I].Visible := Estado = Obra;
  Puesto := -1;
  PonCifras(Round(Avance));
  TextoFinal.Visible := Estado = Final;
  Abrir.Visible := Estado = Final;
  Salir.Visible := Estado = Final;
end;

procedure AlReloj(H: HWND; Mensaje: UINT; Id: UINT; Hora: DWORD); forward;

{ Pulsa un botón de Inno Setup desde la cola de mensajes, como haría el ratón. Llamar a su OnClick desde aquí
  dejaría toda la instalación corriendo dentro de esta función, y el reloj fallaría a veces. }
procedure Pulsa(Boton: TNewButton);
begin
  PostMessage(WizardForm.Handle, $111, 0, Boton.Handle);
end;

procedure ArrancaReloj;
begin
  Ultimo := GetTickCount;
  if Llamada = 0 then
    Llamada := CreateCallback(@AlReloj);
  Reloj := SetTimer(0, 0, 20, Llamada);
end;

procedure AlInstalar(Sender: TObject);
begin
  if Estado <> Inicio then
    Exit;
  { La construcción parte de la isla quieta }
  IslaQuieta;
  Avance := 0;
  Cuadro := 0;
  PonEstado(Obra);
  Pulsa(WizardForm.NextButton);
end;

procedure Termina(Abre: Boolean);
begin
  if WizardForm.RunList.Items.Count > 0 then
    WizardForm.RunList.Checked[0] := Abre;
  Pulsa(WizardForm.NextButton);
end;

procedure AlAbrir(Sender: TObject);
begin
  Termina(True);
end;

procedure AlCerrar(Sender: TObject);
begin
  if Estado = Final then
    Termina(False)
  else
    Pulsa(WizardForm.CancelButton);
end;

procedure AlMinimizar(Sender: TObject);
begin
  ShowWindow(WizardForm.Handle, 6);
end;

procedure AlAcceso(Sender: TObject);
begin
  Acceso := not Acceso;
  AccesoSi.Visible := Acceso;
  AccesoNo.Visible := not Acceso;
end;

procedure AlCambiar(Sender: TObject);
var
  Ruta: String;
begin
  Ruta := WizardForm.DirEdit.Text;
  KillTimer(0, Reloj);
  if BrowseForFolder(CustomMessage('Carpeta'), Ruta, True) then
  begin
    { En una carpeta con otras cosas, el launcher va en la suya }
    if CompareText(ExtractFileName(RemoveBackslashUnlessRoot(Ruta)), '{#Nombre}') <> 0 then
      Ruta := AddBackslash(Ruta) + '{#Nombre}';
    WizardForm.DirEdit.Text := Ruta;
    PonRuta;
  end;
  ArrancaReloj;
end;

{ ---- El reloj: ratón, animación y progreso ---- }

function Dentro(C: TBitmapImage; X, Y: Integer): Boolean;
begin
  Result := C.Visible and (X >= C.Left) and (X < C.Left + C.Width) and (Y >= C.Top) and (Y < C.Top + C.Height);
end;

procedure Resalta(Encendida, De: TBitmapImage; Si: Boolean);
begin
  Si := Si and De.Visible;
  if Encendida.Visible <> Si then
    Encendida.Visible := Si;
end;

{ Al pulsar un botón grande, baja }
procedure Hunde(N: Integer; Boton: TBitmapImage; Si: Boolean);
begin
  Si := Si and Encima[N].Visible;
  if Hundido[N] = Si then
    Exit;
  Hundido[N] := Si;
  if Si then
  begin
    Boton.PngImage := Caras[N * 3 + 2];
    Encima[N].PngImage := Caras[N * 3 + 2];
  end
  else
  begin
    Boton.PngImage := Caras[N * 3];
    Encima[N].PngImage := Caras[N * 3 + 1];
  end;
end;

procedure MiraRaton;
var
  R: TPunto;
  Activa, Abajo, Titular: Boolean;
begin
  GetCursorPos(R);
  ScreenToClient(WizardForm.Handle, R);
  Activa := GetForegroundWindow = WizardForm.Handle;
  Abajo := GetKeyState(1) < 0;
  Resalta(Encima[0], Instalar, Activa and Dentro(Instalar, R.X, R.Y));
  Resalta(Encima[1], Abrir, Activa and Dentro(Abrir, R.X, R.Y));
  Resalta(Encima[2], Cambiar, Activa and Dentro(Cambiar, R.X, R.Y));
  Resalta(Encima[3], Salir, Activa and Dentro(Salir, R.X, R.Y));
  Resalta(Encima[4], Minimizar, Activa and Dentro(Minimizar, R.X, R.Y));
  Resalta(Encima[5], Cerrar, Activa and Dentro(Cerrar, R.X, R.Y));
  Hunde(0, Instalar, Abajo);
  Hunde(1, Abrir, Abajo);
  { La ventana se mueve desde la franja de arriba }
  Titular := Activa and (R.X >= 0) and (R.X < WizardForm.ClientWidth) and (R.Y >= 0) and (R.Y < P(40))
    and not Dentro(Minimizar, R.X, R.Y) and not Dentro(Cerrar, R.X, R.Y);
  if Abajo and not Pulsado and Titular then
  begin
    Pulsado := True;
    ReleaseCapture;
    SendMessage(WizardForm.Handle, $A1, 2, 0);
  end;
  Pulsado := Abajo;
end;

procedure Anima(Ahora: DWORD);
var
  Tope: Extended;
  Hasta: Integer;
begin
  if Estado = Obra then
  begin
    if Acabado then Tope := 100 else Tope := Meta * 0.94;
    Avance := Avance + (Ahora - Ultimo) * 100.0 / Duracion;
    if Avance > Tope then
      Avance := Tope;
    Hasta := Trunc(Avance * Cuadros / 100);
    if Hasta > Cuadro then
    begin
      while Cuadro < Hasta do
      begin
        Cuadro := Cuadro + 1;
        PonCuadro(Cuadro);
      end;
      Fondo.Invalidate;
    end;
    PonCifras(Trunc(Avance));
    if Acabado and (Avance >= 100) then
    begin
      Paso := 0;
      LimpiaCielo;
      Fondo.Invalidate;
      UltimoBucle := Ahora;
      PonEstado(Final);
    end;
  end
  else if Ahora - UltimoBucle >= Pausa then
  begin
    UltimoBucle := Ahora;
    Paso := (Paso + 1) mod Vuelta;
    if Estado = Inicio then PonCelda(0, Paso) else PonCelda(2, Paso);
    PonCelda(1, Paso);
    Fondo.Invalidate;
  end;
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

procedure AlReloj(H: HWND; Mensaje: UINT; Id: UINT; Hora: DWORD);
var
  Ahora: DWORD;
begin
  if Ocupado or (IsIconic(WizardForm.Handle) <> 0) then
    Exit;
  Ocupado := True;
  try
    Ahora := GetTickCount;
    MiraRaton;
    if not SinDibujo then
      try
        Anima(Ahora);
      except
        { Si falla el dibujo, la instalación termina igual }
        Fallos := Fallos + 1;
        SinDibujo := Fallos > 20;
        Log(Format('Falla el dibujo en el estado %d, cuadro %d: %s', [Estado, Cuadro, GetExceptionMessage]));
      end
    else if (Estado = Obra) and Acabado then
      PonEstado(Final);
    Ultimo := Ahora;
    SigueSiEspera;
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
  while (Result < 200) and (Result + 25 <= Puntos) and (960 * (Result + 25) div 100 <= GetSystemMetrics(0))
    and (600 * (Result + 25) div 100 <= GetSystemMetrics(1) * 94 div 100) do
    Result := Result + 25;
end;

procedure Aparta(C: TControl);
begin
  C.Left := -9000;
end;

procedure InitializeWizard;
var
  I: Integer;
  Cara: String;
begin
  { Si alguien quitó el acceso directo, al reinstalar no vuelve a aparecer }
  Acceso := (CarpetaAnterior = '') and not FileExists(AddBackslash(WizardForm.DirEdit.Text) + '{#Archivo}')
    or FileExists(ExpandConstant('{autodesktop}\{#Nombre}.lnk'));
  if WizardSilent then
    Exit;

  ExtractTemporaryFile('medidas.txt');
  LoadStringsFromFile(ExpandConstant('{tmp}\medidas.txt'), Medidas);
  Escala := EligeEscala;
  if Escala = 100 then Juego := 100 else Juego := 150;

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

  Fondo := Imagen(IntToStr(Juego), 'fondo');
  Fondo.Parent := WizardForm;
  Fondo.SetBounds(0, 0, P(960), P(600));
  Fondo.Stretch := Escala <> Juego;
  Fondo.Visible := True;
  CargaTira(0, 'c');
  CargaTira(1, 'g');
  CargaTira(2, 'n');
  Quieta := Imagen(IntToStr(Juego), 'fondo');
  Limpia := Imagen(IntToStr(Juego), 'limpia');
  for I := 1 to Cuadros do
    Trozos[I] := Medida(Format('%d-o%.2d', [Juego, I]));
  for I := 0 to 5 do
    Hojas[I] := Imagen(IntToStr(Juego), 'h' + IntToStr(I));

  Titulo := Pieza('titulo');
  Titulo.Visible := True;
  Pieza('logo').Visible := True;
  Minimizar := Pieza('min');
  Minimizar.Visible := True;
  Cerrar := Pieza('cerrar');
  TextoInicio := Pieza('t-inicio');
  TextoObra := Pieza('t-progreso');
  TextoFinal := Pieza('t-final');
  Instalar := Pieza('instalar');
  Abrir := Pieza('abrir');
  AccesoSi := Pieza('acceso-1');
  AccesoNo := Pieza('acceso-0');
  RotuloCarpeta := Pieza('carpeta');
  Cambiar := Pieza('cambiar');
  Salir := Pieza('salir');
  Porcentaje := Pieza('dp');
  for I := 0 to 18 do
    Pistas[I] := PiezaEn('pista' + IntToStr(I), 'pista0');
  for I := 0 to 18 do
    Cubos[I] := PiezaEn('cubo' + IntToStr(I), 'cubo0');
  for I := 0 to 9 do
    Numeros[I] := Png('piezas-' + IntToStr(Escala), 'd' + IntToStr(I));
  for I := 0 to 2 do
  begin
    Cifras[I] := Pieza('d0');
    Cifras[I].Left := Cifras[I].Left + I * P(36);
  end;

  Encima[0] := Pieza('instalar-h');
  Encima[1] := Pieza('abrir-h');
  Encima[2] := Pieza('cambiar-h');
  Encima[3] := Pieza('salir-h');
  Encima[4] := Pieza('min-h');
  Encima[5] := Pieza('cerrar-h');
  for I := 0 to 1 do
  begin
    if I = 0 then Cara := 'instalar' else Cara := 'abrir';
    Caras[I * 3] := Png('piezas-' + IntToStr(Escala), Cara);
    Caras[I * 3 + 1] := Png('piezas-' + IntToStr(Escala), Cara + '-h');
    Caras[I * 3 + 2] := Png('piezas-' + IntToStr(Escala), Cara + '-x');
  end;
  Boton(Instalar, @AlInstalar);
  Boton(Encima[0], @AlInstalar);
  Boton(Abrir, @AlAbrir);
  Boton(Encima[1], @AlAbrir);
  Boton(Cambiar, @AlCambiar);
  Boton(Encima[2], @AlCambiar);
  Boton(Salir, @AlCerrar);
  Boton(Encima[3], @AlCerrar);
  Boton(Encima[4], @AlMinimizar);
  Boton(Encima[5], @AlCerrar);
  Boton(AccesoSi, @AlAcceso);
  Boton(AccesoNo, @AlAcceso);

  RutaCarpeta := TLabel.Create(WizardForm);
  RutaCarpeta.Parent := WizardForm;
  RutaCarpeta.Color := $3B1B0C;
  RutaCarpeta.Font.Name := 'Segoe UI';
  RutaCarpeta.Font.Color := $F3E3D3;
  RutaCarpeta.Font.Height := -P(13);
  RutaCarpeta.Left := P(78);
  RutaCarpeta.Top := P(508);
  PonRuta;
  PonEstado(Inicio);
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Esquinas: Integer;
begin
  if WizardSilent then
    Exit;
  if (CurPageID = wpWelcome) and (Reloj = 0) then
  begin
    { Botón en la barra de tareas que se puede minimizar, y dibujo sin parpadeos }
    SetWindowLong(WizardForm.Handle, -16, GetWindowLong(WizardForm.Handle, -16) or $A0000);
    SetWindowLong(WizardForm.Handle, -20, GetWindowLong(WizardForm.Handle, -20) or $2000000);
    try
      Esquinas := 2;
      DwmSetWindowAttribute(WizardForm.Handle, 33, Esquinas, 4);
    except
    end;
    ArrancaReloj;
  end;
  { Al pulsar Intro }
  if (Estado = Inicio) and (CurPageID <> wpWelcome) then
  begin
    IslaQuieta;
    PonEstado(Obra);
  end;
  if CurPageID = wpFinished then
    Acabado := True;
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
  Result := WizardSilent or (CurPageID <> wpFinished) or (Estado = Final);
end;

procedure DeinitializeSetup;
begin
  if Reloj <> 0 then
    KillTimer(0, Reloj);
end;
